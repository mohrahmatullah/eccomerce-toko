//! order-lifecycle-handover: use case transaksional pesanan (T2–T13, T15). Semua fungsi berjalan di
//! transaksi pemanggil dan mengunci baris pesanan (`FOR UPDATE`). Status hanya berubah lewat `change`,
//! yang memvalidasi `OrderStateMachine`, menulis `order_status_history` dan menjaga stok serta timer.
//! Setiap kueri milik pemanggil disaring lewat `Scope` (IDOR: bukan pemilik = `NotFound`).

use chrono::{DateTime, Duration, Utc};
use domain::clock::is_due;
use domain::order_state::{releases_stock, Actor, OrderStateMachine, Status};
use serde_json::{json, Value};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

#[derive(Debug)]
pub enum FlowError {
    NotFound,
    /// `INVALID_STATE_TRANSITION`.
    Invalid,
    VersionConflict,
    InsufficientStock,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for FlowError {
    fn from(e: sqlx::Error) -> Self {
        FlowError::Db(e)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Scope {
    Buyer(Uuid),
    /// `owner_id` toko (pengguna penjual).
    Seller(Uuid),
    Any,
}

#[derive(Debug, Clone)]
pub struct Locked {
    pub id: Uuid,
    pub code: String,
    pub status: Status,
    pub version: i32,
    pub buyer_id: Uuid,
    pub store_id: Uuid,
    pub seller_id: Uuid,
    pub expires_at: Option<DateTime<Utc>>,
    pub dispatch_deadline_at: Option<DateTime<Utc>>,
    pub accepted_at: Option<DateTime<Utc>>,
    pub dispatched_at: Option<DateTime<Utc>>,
    pub seller_arrived_at: Option<DateTime<Utc>>,
    pub delivery: (f64, f64),
    pub store: (f64, f64),
    pub store_radius_m: i32,
    pub total_amount: i64,
    pub seller_last: Option<(f64, f64)>,
}

/// Kunci pesanan; `NotFound` bila bukan milik `scope`.
pub async fn lock(conn: &mut PgConnection, id: Uuid, scope: Scope) -> Result<Locked, FlowError> {
    let (buyer, seller) = match scope {
        Scope::Buyer(b) => (Some(b), None),
        Scope::Seller(s) => (None, Some(s)),
        Scope::Any => (None, None),
    };
    let r = sqlx::query(
        "SELECT o.id, o.order_code, o.status::text AS status, o.version, o.buyer_id, o.store_id, s.owner_id, \
                o.expires_at, o.dispatch_deadline_at, o.accepted_at, o.dispatched_at, o.seller_arrived_at, \
                ST_Y(o.delivery_point::geometry) AS dlat, ST_X(o.delivery_point::geometry) AS dlng, \
                ST_Y(o.store_point_snapshot::geometry) AS slat, ST_X(o.store_point_snapshot::geometry) AS slng, \
                o.store_radius_snapshot_m, o.total_amount, \
                ST_Y(o.seller_last_gps::geometry) AS glat, ST_X(o.seller_last_gps::geometry) AS glng \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE o.id = $1 AND ($2::uuid IS NULL OR o.buyer_id = $2) AND ($3::uuid IS NULL OR s.owner_id = $3) \
         FOR UPDATE OF o",
    )
    .bind(id)
    .bind(buyer)
    .bind(seller)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(FlowError::NotFound)?;
    let status: String = r.get("status");
    let glat: Option<f64> = r.get("glat");
    let glng: Option<f64> = r.get("glng");
    Ok(Locked {
        id: r.get("id"),
        code: r.get("order_code"),
        status: Status::parse(&status).ok_or(FlowError::Invalid)?,
        version: r.get("version"),
        buyer_id: r.get("buyer_id"),
        store_id: r.get("store_id"),
        seller_id: r.get("owner_id"),
        expires_at: r.get("expires_at"),
        dispatch_deadline_at: r.get("dispatch_deadline_at"),
        accepted_at: r.get("accepted_at"),
        dispatched_at: r.get("dispatched_at"),
        seller_arrived_at: r.get("seller_arrived_at"),
        delivery: (r.get("dlat"), r.get("dlng")),
        store: (r.get("slat"), r.get("slng")),
        store_radius_m: r.get("store_radius_snapshot_m"),
        total_amount: r.get("total_amount"),
        seller_last: glat.zip(glng),
    })
}

/// Hasil transisi untuk dipublikasikan setelah commit (`ch:orders:*`).
#[derive(Debug, Clone)]
pub struct Published {
    pub order_id: Uuid,
    pub store_id: Uuid,
    pub status: Status,
    pub version: i32,
}

impl Published {
    pub fn payload(&self) -> String {
        json!({"order_id": self.order_id.to_string(), "status": self.status.as_str(), "version": self.version})
            .to_string()
    }
}

pub struct Change<'a> {
    pub to: Status,
    pub actor: Actor,
    pub actor_id: Option<Uuid>,
    /// Kode alasan (disimpan di `cancel_reason` untuk status batal) dan teks di riwayat.
    pub reason: Option<&'a str>,
    pub meta: Value,
}

fn stamp_column(to: Status) -> &'static str {
    match to {
        Status::Accepted => "accepted_at",
        Status::Preparing => "preparing_at",
        Status::OutForDelivery => "dispatched_at",
        Status::DeliveredPaid => "delivered_at",
        Status::Completed => "completed_at",
        Status::DeliveryFailed => "delivery_failed_at",
        _ => "",
    }
}

fn is_cancel(to: Status) -> bool {
    matches!(
        to,
        Status::CancelledByBuyer
            | Status::CancelledBySeller
            | Status::AutoCancelled
            | Status::RejectedBySeller
    )
}

/// Jenis job yang masih berlaku setelah pesanan berstatus `to`; sisanya `SKIPPED`.
fn obsolete_jobs(to: Status) -> Vec<&'static str> {
    let mut v = vec![];
    if to != Status::PendingSeller {
        v.extend([
            "AUTO_CANCEL_SELLER_TIMEOUT",
            "SELLER_REMINDER_1",
            "SELLER_REMINDER_2",
        ]);
    }
    if !matches!(to, Status::Accepted | Status::Preparing) {
        v.push("AUTO_CANCEL_NOT_DISPATCHED");
    }
    if to != Status::OutForDelivery {
        v.push("OUT_FOR_DELIVERY_OVERDUE");
    }
    if to != Status::DeliveredPaid {
        v.push("COMPLETE_ORDER");
    }
    v
}

/// Ubah status satu langkah. Mengembalikan versi baru (naik oleh trigger DB).
pub async fn change(
    conn: &mut PgConnection,
    o: &Locked,
    c: &Change<'_>,
    now: DateTime<Utc>,
) -> Result<Published, FlowError> {
    OrderStateMachine::apply(o.status, c.to, c.actor).map_err(|_| FlowError::Invalid)?;
    let cancel = is_cancel(c.to);
    let version: i32 = sqlx::query_scalar(
        "UPDATE orders SET status = $2::order_status, \
                accepted_at = CASE WHEN $4 = 'accepted_at' THEN $3 ELSE accepted_at END, \
                preparing_at = CASE WHEN $4 = 'preparing_at' THEN $3 ELSE preparing_at END, \
                dispatched_at = CASE WHEN $4 = 'dispatched_at' THEN $3 ELSE dispatched_at END, \
                delivered_at = CASE WHEN $4 = 'delivered_at' THEN $3 ELSE delivered_at END, \
                completed_at = CASE WHEN $4 = 'completed_at' THEN $3 ELSE completed_at END, \
                delivery_failed_at = CASE WHEN $4 = 'delivery_failed_at' THEN $3 ELSE delivery_failed_at END, \
                cancelled_at = CASE WHEN $5 THEN $3 ELSE cancelled_at END, \
                cancel_reason = CASE WHEN $5 THEN $6 ELSE cancel_reason END, \
                cancelled_by = CASE WHEN $5 THEN $7::actor_type ELSE cancelled_by END \
         WHERE id = $1 AND status = $8::order_status RETURNING version",
    )
    .bind(o.id)
    .bind(c.to.as_str())
    .bind(now)
    .bind(stamp_column(c.to))
    .bind(cancel)
    .bind(c.reason)
    .bind(c.actor.as_str())
    .bind(o.status.as_str())
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(FlowError::Invalid)?;
    sqlx::query(
        "INSERT INTO order_status_history (order_id, from_status, to_status, actor, actor_id, reason, meta) \
         VALUES ($1, $2::order_status, $3::order_status, $4::actor_type, $5, $6, $7)",
    )
    .bind(o.id)
    .bind(o.status.as_str())
    .bind(c.to.as_str())
    .bind(c.actor.as_str())
    .bind(c.actor_id)
    .bind(c.reason)
    .bind(&c.meta)
    .execute(&mut *conn)
    .await?;
    if releases_stock(c.to) {
        adjust_stock(conn, o.id, false).await?;
    }
    let kinds: Vec<String> = obsolete_jobs(c.to).into_iter().map(str::to_owned).collect();
    sqlx::query(
        "UPDATE jobs SET status = 'SKIPPED' \
         WHERE status = 'PENDING' AND payload->>'order_id' = $1 AND job_type = ANY($2)",
    )
    .bind(o.id.to_string())
    .bind(&kinds)
    .execute(&mut *conn)
    .await?;
    Ok(Published {
        order_id: o.id,
        store_id: o.store_id,
        status: c.to,
        version,
    })
}

/// `deduct=true`: kurangi stok produk terlacak (atomik, tidak boleh negatif); `false`: kembalikan hanya
/// baris dengan `stock_deducted=true`. Baris diproses berurutan `product_id` agar tidak deadlock.
pub async fn adjust_stock(
    conn: &mut PgConnection,
    order_id: Uuid,
    deduct: bool,
) -> Result<(), FlowError> {
    let items: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT i.id, p.track_stock FROM order_items i JOIN products p ON p.id = i.product_id \
         WHERE i.order_id = $1 AND i.stock_deducted = $2 ORDER BY i.product_id, i.id",
    )
    .bind(order_id)
    .bind(!deduct)
    .fetch_all(&mut *conn)
    .await?;
    for (item, tracked) in items {
        if deduct {
            if !tracked {
                continue;
            }
            let n = sqlx::query(
                "UPDATE products p SET stock = p.stock - i.qty FROM order_items i \
                 WHERE i.id = $1 AND p.id = i.product_id AND p.track_stock AND p.stock >= i.qty",
            )
            .bind(item)
            .execute(&mut *conn)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(FlowError::InsufficientStock);
            }
            sqlx::query("UPDATE order_items SET stock_deducted = true WHERE id = $1")
                .bind(item)
                .execute(&mut *conn)
                .await?;
        } else {
            sqlx::query(
                "UPDATE products p SET stock = p.stock + i.qty FROM order_items i \
                 WHERE i.id = $1 AND p.id = i.product_id",
            )
            .bind(item)
            .execute(&mut *conn)
            .await?;
            sqlx::query("UPDATE order_items SET stock_deducted = false WHERE id = $1")
                .bind(item)
                .execute(&mut *conn)
                .await?;
        }
    }
    Ok(())
}

/// Job dengan `dedupe_key` per order+tipe (idempoten).
pub async fn enqueue_job(
    conn: &mut PgConnection,
    kind: &str,
    order_id: Uuid,
    run_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES ($1,$2,$3,$4,$5) \
         ON CONFLICT (dedupe_key) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(kind)
    .bind(run_at)
    .bind(json!({ "order_id": order_id.to_string() }))
    .bind(format!("{kind}:{order_id}"))
    .execute(conn)
    .await?;
    Ok(())
}

/// Permintaan strike ke fraud-reputation (baris `strikes`; penghitung dan efek otomatis milik change itu).
pub async fn request_strike(
    conn: &mut PgConnection,
    target: &str,
    user_id: Uuid,
    order_id: Uuid,
    code: &str,
    expiry_days: i64,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO strikes (id, target, user_id, order_id, code, points, expires_at, created_by) \
         VALUES ($1, $2::strike_target, $3, $4, $5, 1, $6, 'SYSTEM')",
    )
    .bind(Uuid::new_v4())
    .bind(target)
    .bind(user_id)
    .bind(order_id)
    .bind(code)
    .bind(now + Duration::days(expiry_days))
    .execute(conn)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------ T2

pub struct AcceptParams {
    pub expected_version: i32,
    pub dispatch_deadline_min: i64,
}

pub async fn accept(
    conn: &mut PgConnection,
    o: &Locked,
    p: &AcceptParams,
    now: DateTime<Utc>,
) -> Result<Published, FlowError> {
    if o.version != p.expected_version {
        return Err(FlowError::VersionConflict);
    }
    if o.status != Status::PendingSeller || is_due(now, o.expires_at) {
        return Err(FlowError::Invalid);
    }
    adjust_stock(conn, o.id, true).await?;
    let deadline = now + Duration::minutes(p.dispatch_deadline_min);
    sqlx::query(
        "UPDATE orders SET dispatch_deadline_at = $2, seller_phone_revealed = true WHERE id = $1",
    )
    .bind(o.id)
    .bind(deadline)
    .execute(&mut *conn)
    .await?;
    let published = change(
        conn,
        o,
        &Change {
            to: Status::Accepted,
            actor: Actor::Seller,
            actor_id: Some(o.seller_id),
            reason: None,
            meta: json!({}),
        },
        now,
    )
    .await?;
    enqueue_job(conn, "AUTO_CANCEL_NOT_DISPATCHED", o.id, deadline).await?;
    Ok(published)
}

// ------------------------------------------------------------------ pengantaran

#[derive(Debug, Clone)]
pub struct Handover {
    pub hash: String,
    pub encrypted: Vec<u8>,
    pub expires_at: DateTime<Utc>,
    pub attempts: i32,
    pub locked_until: Option<DateTime<Utc>>,
    pub verified: bool,
}

pub async fn handover_lock(
    conn: &mut PgConnection,
    order_id: Uuid,
) -> Result<Option<Handover>, sqlx::Error> {
    let r = sqlx::query(
        "SELECT pin_hash, pin_encrypted, expires_at, attempts, locked_until, verified_at IS NOT NULL AS verified \
         FROM order_handovers WHERE order_id = $1 FOR UPDATE",
    )
    .bind(order_id)
    .fetch_optional(conn)
    .await?;
    Ok(r.map(|r| Handover {
        hash: r.get("pin_hash"),
        encrypted: r.get("pin_encrypted"),
        expires_at: r.get("expires_at"),
        attempts: r.get("attempts"),
        locked_until: r.get("locked_until"),
        verified: r.get("verified"),
    }))
}

/// T10: status ke `OUT_FOR_DELIVERY`, baris PIN baru, job overdue, posisi awal penjual.
pub async fn dispatch(
    conn: &mut PgConnection,
    o: &Locked,
    pin_hash: &str,
    pin_encrypted: &[u8],
    pin_ttl_min: i64,
    gps: (f64, f64),
    now: DateTime<Utc>,
) -> Result<Published, FlowError> {
    let published = change(
        conn,
        o,
        &Change {
            to: Status::OutForDelivery,
            actor: Actor::Seller,
            actor_id: Some(o.seller_id),
            reason: None,
            meta: json!({"gps": {"lat": gps.0, "lng": gps.1}}),
        },
        now,
    )
    .await?;
    let expires = now + Duration::minutes(pin_ttl_min);
    sqlx::query(
        "INSERT INTO order_handovers (order_id, pin_hash, pin_encrypted, expires_at, issued_at) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(o.id)
    .bind(pin_hash)
    .bind(pin_encrypted)
    .bind(expires)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    set_seller_position(conn, o.id, gps, now).await?;
    enqueue_job(conn, "OUT_FOR_DELIVERY_OVERDUE", o.id, expires).await?;
    Ok(published)
}

/// Catat posisi terakhir penjual (dasar T13 dan T12).
pub async fn set_seller_position(
    conn: &mut PgConnection,
    order_id: Uuid,
    gps: (f64, f64),
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE orders SET seller_last_gps = ST_SetSRID(ST_MakePoint($3, $2), 4326)::geography, \
                seller_last_gps_at = $4 WHERE id = $1",
    )
    .bind(order_id)
    .bind(gps.0)
    .bind(gps.1)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

/// Tandai kedatangan penjual (`arrived=true` hanya bila belum tercatat) atau hapus bila menjauh.
pub async fn set_arrival(
    conn: &mut PgConnection,
    order_id: Uuid,
    arrived: bool,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE orders SET seller_arrived_at = CASE WHEN $2 THEN COALESCE(seller_arrived_at, $3) ELSE NULL END \
         WHERE id = $1",
    )
    .bind(order_id)
    .bind(arrived)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

/// PIN salah: tambah percobaan; di batas, kunci `lockout_min` menit dan tandai admin.
/// Mengembalikan `(attempts, locked_until)` setelah pembaruan.
pub async fn record_pin_failure(
    conn: &mut PgConnection,
    order_id: Uuid,
    max_attempts: i32,
    lockout_min: i64,
    now: DateTime<Utc>,
) -> Result<(i32, Option<DateTime<Utc>>), sqlx::Error> {
    let r = sqlx::query(
        "UPDATE order_handovers SET attempts = attempts + 1, \
                locked_until = CASE WHEN attempts + 1 >= $2 THEN $3 ELSE locked_until END, \
                lockout_flagged_at = CASE WHEN attempts + 1 >= $2 THEN $4 ELSE lockout_flagged_at END \
         WHERE order_id = $1 RETURNING attempts, locked_until",
    )
    .bind(order_id)
    .bind(max_attempts)
    .bind(now + Duration::minutes(lockout_min))
    .bind(now)
    .fetch_one(conn)
    .await?;
    Ok((r.get("attempts"), r.get("locked_until")))
}

/// Kunci lama habis: percobaan kembali ke nol.
pub async fn reset_attempts(conn: &mut PgConnection, order_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE order_handovers SET attempts = 0, locked_until = NULL WHERE order_id = $1")
        .bind(order_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn reissue_pin(
    conn: &mut PgConnection,
    order_id: Uuid,
    pin_hash: &str,
    pin_encrypted: &[u8],
    expires_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE order_handovers SET pin_hash = $2, pin_encrypted = $3, expires_at = $4, issued_at = $5, \
                attempts = 0, locked_until = NULL, reissue_count = reissue_count + 1 WHERE order_id = $1",
    )
    .bind(order_id)
    .bind(pin_hash)
    .bind(pin_encrypted)
    .bind(expires_at)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

pub struct DeliverEvidence<'a> {
    pub gps: (f64, f64),
    pub distance_m: i64,
    pub photo_media_id: Option<Uuid>,
    pub override_reason: Option<&'a str>,
}

/// T11: PIN sudah diverifikasi pemanggil. Bukti disimpan permanen; job selesai dijadwalkan.
pub async fn deliver(
    conn: &mut PgConnection,
    o: &Locked,
    ev: &DeliverEvidence<'_>,
    complaint_hours: i64,
    now: DateTime<Utc>,
) -> Result<Published, FlowError> {
    let published = change(
        conn,
        o,
        &Change {
            to: Status::DeliveredPaid,
            actor: Actor::Seller,
            actor_id: Some(o.seller_id),
            reason: ev.override_reason,
            meta: json!({"gps": {"lat": ev.gps.0, "lng": ev.gps.1}, "distance_m": ev.distance_m}),
        },
        now,
    )
    .await?;
    sqlx::query(
        "UPDATE order_handovers SET verified_at = $2, seller_gps = ST_SetSRID(ST_MakePoint($4, $3), 4326)::geography, \
                seller_distance_m = $5, photo_media_id = $6, override_reason = $7 WHERE order_id = $1",
    )
    .bind(o.id)
    .bind(now)
    .bind(ev.gps.0)
    .bind(ev.gps.1)
    .bind(ev.distance_m as i32)
    .bind(ev.photo_media_id)
    .bind(ev.override_reason)
    .execute(&mut *conn)
    .await?;
    let deadline = now + Duration::hours(complaint_hours);
    sqlx::query("UPDATE orders SET complaint_deadline_at = $2 WHERE id = $1")
        .bind(o.id)
        .bind(deadline)
        .execute(&mut *conn)
        .await?;
    enqueue_job(conn, "COMPLETE_ORDER", o.id, deadline).await?;
    Ok(published)
}

pub struct FailureEvidence<'a> {
    pub gps: (f64, f64),
    pub distance_m: i64,
    pub waited_minutes: i64,
    pub note: &'a str,
    pub photo_media_id: Uuid,
    pub contact_attempts: i32,
}

/// T12: `order_delivery_failures` + status `DELIVERY_FAILED`.
pub async fn delivery_failed(
    conn: &mut PgConnection,
    o: &Locked,
    ev: &FailureEvidence<'_>,
    now: DateTime<Utc>,
) -> Result<Published, FlowError> {
    let published = change(
        conn,
        o,
        &Change {
            to: Status::DeliveryFailed,
            actor: Actor::Seller,
            actor_id: Some(o.seller_id),
            reason: Some("BUYER_NOT_FOUND"),
            meta: json!({"waited_minutes": ev.waited_minutes, "distance_m": ev.distance_m}),
        },
        now,
    )
    .await?;
    sqlx::query(
        "INSERT INTO order_delivery_failures (order_id, seller_gps, distance_m, waited_minutes, note, photo_media_id, contact_attempts, failed_at) \
         VALUES ($1, ST_SetSRID(ST_MakePoint($4, $3), 4326)::geography, $5, $6, $7, $8, $9, $2)",
    )
    .bind(o.id)
    .bind(now)
    .bind(ev.gps.0)
    .bind(ev.gps.1)
    .bind(ev.distance_m as i32)
    .bind(ev.waited_minutes as i32)
    .bind(ev.note)
    .bind(ev.photo_media_id)
    .bind(ev.contact_attempts)
    .execute(&mut *conn)
    .await?;
    Ok(published)
}

/// T15 oleh pembeli atau SYSTEM.
pub async fn complete(
    conn: &mut PgConnection,
    o: &Locked,
    actor: Actor,
    now: DateTime<Utc>,
) -> Result<Published, FlowError> {
    change(
        conn,
        o,
        &Change {
            to: Status::Completed,
            actor,
            actor_id: (actor == Actor::Buyer).then_some(o.buyer_id),
            reason: None,
            meta: json!({}),
        },
        now,
    )
    .await
}

// ------------------------------------------------------------------ transisi SYSTEM (T9, T15)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemKind {
    /// T9: lewat `dispatch_deadline_at` tanpa `OUT_FOR_DELIVERY`.
    NotDispatched,
    /// T15: `complaint_deadline_at` terlewati tanpa sengketa.
    Complete,
}

/// Kontrak untuk runner `notifications-worker`: idempoten, mengembalikan `None` (job `SKIPPED`) bila status
/// sudah berubah atau tenggat belum tiba. Stok kembali tepat sekali lewat flag `stock_deducted`.
pub async fn apply_system_transition(
    conn: &mut PgConnection,
    order_id: Uuid,
    kind: SystemKind,
    strike_expiry_days: i64,
    now: DateTime<Utc>,
) -> Result<Option<Published>, FlowError> {
    let o = match lock(conn, order_id, Scope::Any).await {
        Ok(o) => o,
        Err(FlowError::NotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    match kind {
        SystemKind::NotDispatched => {
            if !matches!(o.status, Status::Accepted | Status::Preparing)
                || !is_due(now, o.dispatch_deadline_at)
            {
                return Ok(None);
            }
            let p = change(
                conn,
                &o,
                &Change {
                    to: Status::AutoCancelled,
                    actor: Actor::System,
                    actor_id: None,
                    reason: Some("SELLER_NOT_DISPATCHED"),
                    meta: json!({}),
                },
                now,
            )
            .await?;
            request_strike(
                conn,
                "SELLER",
                o.seller_id,
                o.id,
                "SELLER_AUTO_CANCEL",
                strike_expiry_days,
                now,
            )
            .await?;
            crate::order_notify::order_cancelled(conn, o.id, "penjual tidak mengantar tepat waktu")
                .await
                .map_err(|e| FlowError::Db(sqlx::Error::Protocol(e.to_string())))?;
            Ok(Some(p))
        }
        SystemKind::Complete => {
            let due = sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
                "SELECT complaint_deadline_at FROM orders WHERE id = $1",
            )
            .bind(o.id)
            .fetch_one(&mut *conn)
            .await?;
            if o.status != Status::DeliveredPaid || !is_due(now, due) {
                return Ok(None);
            }
            let p = complete(conn, &o, Actor::System, now).await?;
            crate::order_notify::buyer_status(conn, o.id, "selesai")
                .await
                .map_err(|e| FlowError::Db(sqlx::Error::Protocol(e.to_string())))?;
            Ok(Some(p))
        }
    }
}

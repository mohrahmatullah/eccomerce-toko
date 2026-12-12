//! disputes-refunds: helper bersama rute sengketa (pembeli, penjual, admin): konfigurasi, pemetaan galat,
//! validasi media bukti, dan bentuk JSON sengketa per peran. Kepemilikan selalu lewat `Who` (IDOR -> 404).

use super::order_common::{flow_err, int_setting, now};
use super::seller_store::db_err;
use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use chrono::{DateTime, Utc};
use db::dispute_flow::{Cfg, DisputeError, Who};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

pub const MSG_FORBIDDEN: &str = "Anda tidak berhak mengakses ini.";

/// Salah audience -> `403 FORBIDDEN_ROLE` dengan pesan sengketa.
pub fn forbid<T>(r: Result<T, AppError>) -> Result<T, AppError> {
    r.map_err(|e| {
        if e.kind == ErrorKind::AUDIENCE_MISMATCH {
            AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message(MSG_FORBIDDEN)
        } else {
            e
        }
    })
}

pub async fn cfg(state: &AppState) -> Result<Cfg, AppError> {
    Ok(Cfg {
        window_h: int_setting(state, "complaint_window_hours").await?,
        seller_h: int_setting(state, "dispute_seller_response_hours").await?,
        sla_h: int_setting(state, "dispute_admin_sla_hours").await?,
        refund_h: int_setting(state, "refund_settlement_hours").await?,
        contest_h: int_setting(state, "delivery_failed_contest_hours").await?,
        strike_days: int_setting(state, "strike_expiry_days").await?,
        app_url: state.config.notify.app_url.clone(),
    })
}

pub fn dispute_err(e: DisputeError) -> AppError {
    match e {
        DisputeError::NotFound => AppError::not_found(),
        DisputeError::Invalid => AppError::new(ErrorKind::INVALID_STATE_TRANSITION),
        DisputeError::AlreadyExists => AppError::new(ErrorKind::ALREADY_EXISTS)
            .with_message("Sudah ada komplain aktif untuk pesanan ini."),
        DisputeError::WindowClosed => AppError::new(ErrorKind::COMPLAINT_WINDOW_CLOSED)
            .with_message("Batas waktu komplain sudah berakhir."),
        DisputeError::Validation(v, msg) => {
            let mut e = AppError::new(ErrorKind::VALIDATION_ERROR).with_message(msg);
            for (f, i) in v {
                e = e.with_detail(f, i);
            }
            e
        }
        DisputeError::MessageLimit => {
            AppError::new(ErrorKind::DISPUTE_MESSAGE_LIMIT).with_message("Batas 10 pesan tercapai.")
        }
        DisputeError::Flow(f) => flow_err(f),
        DisputeError::Db(e) => db_err(e),
    }
}

pub fn clock(state: &AppState) -> DateTime<Utc> {
    now(state)
}

/// Media bukti: milik `owner` (lain -> 404), terverifikasi, `DISPUTE_PHOTO`/`DISPUTE_VIDEO` (lain -> 400).
/// Mengembalikan `(foto, video)` tanpa duplikat.
pub async fn evidence_media(
    state: &AppState,
    owner: Uuid,
    ids: &[Uuid],
) -> Result<(Vec<Uuid>, Vec<Uuid>), AppError> {
    let mut photos = vec![];
    let mut videos = vec![];
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if !seen.insert(*id) {
            continue;
        }
        let m = db::media::find_owned(&state.pool, *id, owner)
            .await
            .map_err(db_err)?
            .ok_or_else(AppError::not_found)?;
        let invalid = |issue: &str| {
            AppError::validation("media_ids", issue).with_message("Data komplain tidak valid.")
        };
        if m.verified_at.is_none() {
            return Err(invalid("NOT_VERIFIED"));
        }
        match m.purpose.as_str() {
            "DISPUTE_PHOTO" => photos.push(*id),
            "DISPUTE_VIDEO" => videos.push(*id),
            _ => return Err(invalid("WRONG_PURPOSE")),
        }
    }
    Ok((photos, videos))
}

pub fn uuid_list(v: &Option<Vec<String>>, field: &str) -> Result<Vec<Uuid>, AppError> {
    v.iter()
        .flatten()
        .map(|s| Uuid::parse_str(s).map_err(|_| AppError::validation(field, "INVALID_UUID")))
        .collect()
}

fn ledger_json(r: &sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("l_id"),
        "status": r.get::<String, _>("l_status"),
        "amount": r.get::<i64, _>("l_amount"),
        "due_at": r.get::<DateTime<Utc>, _>("l_due_at"),
        "settled_at": r.get::<Option<DateTime<Utc>>, _>("l_settled_at"),
        "claimed_paid_at": r.get::<Option<DateTime<Utc>>, _>("l_claimed_paid_at"),
        "buyer_reported_not_received": r.get::<bool, _>("l_reported"),
        "buyer_report_note": r.get::<Option<String>, _>("l_report_note"),
        "seller_proof_media_id": r.get::<Option<Uuid>, _>("l_proof"),
        "note": r.get::<Option<String>, _>("l_note"),
    })
}

/// Ringkasan satu baris (daftar) dan detail dasar (tanpa bukti/pesan).
pub fn row_json(r: &sqlx::postgres::PgRow, now: DateTime<Utc>) -> Value {
    let status: String = r.get("status");
    let active = matches!(
        status.as_str(),
        "OPEN" | "SELLER_RESPONDED" | "UNDER_REVIEW"
    );
    let sla: Option<DateTime<Utc>> = r.get("admin_sla_at");
    let seller_deadline: DateTime<Utc> = r.get("seller_deadline_at");
    let has_ledger = r.get::<Option<Uuid>, _>("l_id").is_some();
    json!({
        "id": r.get::<Uuid, _>("id"),
        "order_id": r.get::<Uuid, _>("order_id"),
        "order_code": r.get::<String, _>("order_code"),
        "reason": r.get::<String, _>("reason"),
        "description": r.get::<String, _>("description"),
        "requested_amount": r.get::<i64, _>("requested_amount"),
        "total_amount": r.get::<i64, _>("total_amount"),
        "items": r.get::<Option<Value>, _>("items").unwrap_or(json!([])),
        "status": status,
        "seller_deadline_at": seller_deadline,
        "seller_awaiting": status == "OPEN" && now <= seller_deadline,
        "admin_sla_at": sla,
        "sla_overdue": active && sla.is_some_and(|s| now > s),
        "decision": r.get::<Option<String>, _>("decision"),
        "decision_amount": r.get::<Option<i64>, _>("decision_amount"),
        "decision_note": r.get::<Option<String>, _>("decision_note"),
        "decided_at": r.get::<Option<DateTime<Utc>>, _>("decided_at"),
        "return_required": r.get::<bool, _>("return_required"),
        "return_status": r.get::<String, _>("return_status"),
        "seller_action": r.get::<Option<String>, _>("seller_action"),
        "store": {"id": r.get::<Uuid, _>("store_id"), "name": r.get::<String, _>("store_name")},
        "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        "refund": if has_ledger { ledger_json(r) } else { Value::Null },
    })
}

/// Detail lengkap: bukti, pesan, riwayat status pesanan. `viewer` menentukan `mine` pada pesan.
pub async fn detail(
    state: &AppState,
    id: Uuid,
    who: Who,
    viewer: Option<Uuid>,
) -> Result<Value, AppError> {
    let (b, s) = match who {
        Who::Buyer(b) => (Some(b), None),
        Who::Seller(s) => (None, Some(s)),
        Who::Any => (None, None),
    };
    let sql = concat!(
        "SELECT ",
        "d.id, d.order_id, d.opened_by, d.reason::text AS reason, d.description, d.requested_amount, \
    d.items, d.status::text AS status, d.seller_deadline_at, d.admin_sla_at, d.contest_deadline_at, d.decision, \
    d.decision_amount, d.return_required, d.return_status, d.decision_note, d.decided_at, d.seller_action, \
    d.seller_responded_at, d.sla_alerted_at, d.false_claim, d.created_at, o.order_code, o.total_amount, o.store_id, \
    st.name AS store_name, \
    l.id AS l_id, l.status::text AS l_status, l.amount AS l_amount, l.due_at AS l_due_at, l.settled_at AS l_settled_at, \
    l.claimed_paid_at AS l_claimed_paid_at, l.buyer_reported_not_received AS l_reported, \
    l.buyer_report_note AS l_report_note, l.seller_proof_media_id AS l_proof, l.note AS l_note",
        " FROM disputes d JOIN orders o ON o.id = d.order_id JOIN stores st ON st.id = o.store_id \
    LEFT JOIN refund_ledger l ON l.dispute_id = d.id",
        " WHERE d.id = $1 AND ($2::uuid IS NULL OR d.opened_by = $2) AND ($3::uuid IS NULL OR st.owner_id = $3)"
    );
    let r = sqlx::query(sql)
        .bind(id)
        .bind(b)
        .bind(s)
        .fetch_optional(&state.pool)
        .await
        .map_err(db_err)?
        .ok_or_else(AppError::not_found)?;
    let mut out = row_json(&r, clock(state));
    let ev = sqlx::query(
        "SELECT id, media_id, side::text AS side, created_at FROM dispute_evidence WHERE dispute_id = $1 ORDER BY created_at, id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    out["evidence"] = json!(ev
        .iter()
        .map(|e| json!({
            "id": e.get::<Uuid, _>("id"),
            "media_id": e.get::<Uuid, _>("media_id"),
            "side": e.get::<String, _>("side"),
            "at": e.get::<DateTime<Utc>, _>("created_at"),
        }))
        .collect::<Vec<_>>());
    let ms = sqlx::query(
        "SELECT id, sender_id, sender_role::text AS role, to_role::text AS to_role, body, created_at \
         FROM dispute_messages WHERE dispute_id = $1 ORDER BY id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    out["messages"] = json!(ms
        .iter()
        .map(|m| json!({
            "id": m.get::<i64, _>("id"),
            "role": m.get::<String, _>("role"),
            "to_role": m.get::<Option<String>, _>("to_role"),
            "body": m.get::<String, _>("body"),
            "mine": viewer.is_some_and(|v| v == m.get::<Uuid, _>("sender_id")),
            "at": m.get::<DateTime<Utc>, _>("created_at"),
        }))
        .collect::<Vec<_>>());
    let order_id: Uuid = r.get("order_id");
    out["timeline"] = json!(super::order_common::timeline_json(state, order_id).await?);
    Ok(out)
}

/// Daftar sengketa dengan filter peran + kursor `created_at,id` menurun; `status` opsional.
pub async fn list(
    state: &AppState,
    who: Who,
    status: Option<&str>,
    order_id: Option<Uuid>,
    admin_queue: bool,
    limit: i64,
    cursor: Option<(DateTime<Utc>, Uuid)>,
) -> Result<(Vec<Value>, Option<String>), AppError> {
    let (b, s) = match who {
        Who::Buyer(b) => (Some(b), None),
        Who::Seller(s) => (None, Some(s)),
        Who::Any => (None, None),
    };
    let sql = concat!(
        "SELECT d.id, d.order_id, d.opened_by, d.reason::text AS reason, d.description, d.requested_amount, \
    d.items, d.status::text AS status, d.seller_deadline_at, d.admin_sla_at, d.contest_deadline_at, d.decision, \
    d.decision_amount, d.return_required, d.return_status, d.decision_note, d.decided_at, d.seller_action, \
    d.seller_responded_at, d.sla_alerted_at, d.false_claim, d.created_at, o.order_code, o.total_amount, o.store_id, \
    st.name AS store_name, \
    l.id AS l_id, l.status::text AS l_status, l.amount AS l_amount, l.due_at AS l_due_at, l.settled_at AS l_settled_at, \
    l.claimed_paid_at AS l_claimed_paid_at, l.buyer_reported_not_received AS l_reported, \
    l.buyer_report_note AS l_report_note, l.seller_proof_media_id AS l_proof, l.note AS l_note",
        " FROM disputes d JOIN orders o ON o.id = d.order_id JOIN stores st ON st.id = o.store_id \
    LEFT JOIN refund_ledger l ON l.dispute_id = d.id",
        " WHERE ($1::uuid IS NULL OR d.opened_by = $1) AND ($2::uuid IS NULL OR st.owner_id = $2) \
          AND ($3::text IS NULL OR d.status::text = $3) AND ($4::uuid IS NULL OR d.order_id = $4) \
          AND ($5::timestamptz IS NULL OR (d.created_at, d.id) < ($5, $6)) \
          AND (NOT $7 OR d.status IN ('OPEN','SELLER_RESPONDED','UNDER_REVIEW') \
               OR l.status IN ('PENDING','SELLER_CLAIMS_PAID')) ",
        "ORDER BY CASE WHEN $7 THEN d.admin_sla_at END ASC NULLS LAST, d.created_at DESC, d.id DESC LIMIT $8"
    );
    let rows = sqlx::query(sql)
        .bind(b)
        .bind(s)
        .bind(status)
        .bind(order_id)
        .bind(cursor.map(|c| c.0))
        .bind(cursor.map(|c| c.1))
        .bind(admin_queue)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await
        .map_err(db_err)?;
    let t = clock(state);
    let next = if rows.len() as i64 > limit && !admin_queue {
        let last = &rows[limit as usize - 1];
        Some(super::order_common::cursor_encode(
            last.get("created_at"),
            last.get("id"),
        ))
    } else {
        None
    };
    Ok((
        rows.iter()
            .take(limit as usize)
            .map(|r| row_json(r, t))
            .collect(),
        next,
    ))
}

/// Media bukti yang boleh dilihat peran ini pada sengketa: bukti sengketa atau bukti transfer ledger.
pub async fn evidence_visible(
    state: &AppState,
    dispute: Uuid,
    media: Uuid,
    who: Who,
) -> Result<(), AppError> {
    let (b, s) = match who {
        Who::Buyer(b) => (Some(b), None),
        Who::Seller(s) => (None, Some(s)),
        Who::Any => (None, None),
    };
    let n: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM disputes d JOIN orders o ON o.id = d.order_id JOIN stores st ON st.id = o.store_id \
         LEFT JOIN refund_ledger l ON l.dispute_id = d.id \
         WHERE d.id = $1 AND ($2::uuid IS NULL OR d.opened_by = $2) AND ($3::uuid IS NULL OR st.owner_id = $3) \
           AND (EXISTS (SELECT 1 FROM dispute_evidence e WHERE e.dispute_id = d.id AND e.media_id = $4) \
                OR l.seller_proof_media_id = $4)",
    )
    .bind(dispute)
    .bind(b)
    .bind(s)
    .bind(media)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    n.map(|_| ()).ok_or_else(AppError::not_found)
}

pub async fn review_url(state: &AppState, media: Uuid) -> Result<Value, AppError> {
    let (url, ttl) = super::media::svc(state)?
        .signed_url_for_review(media)
        .await
        .map_err(|_| AppError::not_found())?;
    Ok(json!({"url": url, "expires_in": ttl}))
}

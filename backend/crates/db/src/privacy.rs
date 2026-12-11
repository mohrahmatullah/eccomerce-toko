//! buyer-profile-reviews-privacy (PRV-01..03): persetujuan berversi, ekspor data pribadi, anonimisasi akun
//! terhapus dan retensi bukti sengketa/KYC. Semua operasi idempoten; waktu masuk lewat parameter (`Clock`).

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// Sama dengan `services::auth::ANON_PHONE`.
pub const ANON_PHONE: &str = "+620000000000";
/// Versi yang dianggap sudah disetujui pengguna lama yang belum punya catatan `consent_log` [DERIVED].
pub const BASELINE_VERSION: &str = "1";

/// Versi ToS dan Privasi terakhir yang disetujui `user_id` (baseline bila belum ada catatan).
pub async fn accepted_versions(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> Result<(String, String), sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (kind) kind, version FROM consent_log WHERE user_id = $1 ORDER BY kind, id DESC",
    )
    .bind(user_id)
    .fetch_all(conn)
    .await?;
    let pick = |k: &str| {
        rows.iter()
            .find(|(kind, _)| kind == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| BASELINE_VERSION.to_owned())
    };
    Ok((pick("TOS"), pick("PRIVACY")))
}

pub async fn record_consent(
    pool: &PgPool,
    user_id: Uuid,
    kind: &str,
    version: &str,
    ip: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO consent_log (user_id, kind, version, ip) VALUES ($1, $2, $3, $4::inet)",
    )
    .bind(user_id)
    .bind(kind)
    .bind(version)
    .bind(ip)
    .execute(pool)
    .await?;
    Ok(())
}

/// Ekspor JSON milik `user_id` saja. PIN serah-terima, nomor penjual dan data pengguna lain tidak disertakan.
pub async fn build_export(pool: &PgPool, user_id: Uuid) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT jsonb_build_object( \
           'profile', (SELECT jsonb_build_object('id', u.id, 'role', u.role::text, 'full_name', u.full_name, \
                          'phone', u.phone_e164, 'created_at', u.created_at, 'wa_notify', COALESCE(bp.wa_notify, false)) \
                       FROM users u LEFT JOIN buyer_profiles bp ON bp.user_id = u.id WHERE u.id = $1), \
           'addresses', COALESCE((SELECT jsonb_agg(jsonb_build_object('label', a.label, 'recipient_name', a.recipient_name, \
                          'recipient_phone', a.recipient_phone, 'address_text', a.address_text, 'landmark', a.landmark, \
                          'latitude', ST_Y(a.location::geometry), 'longitude', ST_X(a.location::geometry)) ORDER BY a.created_at) \
                       FROM buyer_addresses a WHERE a.user_id = $1 AND a.deleted_at IS NULL), '[]'::jsonb), \
           'orders', COALESCE((SELECT jsonb_agg(jsonb_build_object('id', o.id, 'order_code', o.order_code, 'store', s.name, \
                          'status', o.status::text, 'subtotal_amount', o.subtotal_amount, 'delivery_fee', o.delivery_fee, \
                          'total_amount', o.total_amount, 'recipient_name', o.recipient_name, \
                          'recipient_phone', o.recipient_phone, 'address_text', o.address_text, 'created_at', o.created_at, \
                          'items', COALESCE((SELECT jsonb_agg(jsonb_build_object('product_name', i.product_name, \
                                   'unit', i.unit::text, 'qty', i.qty, 'unit_price', i.unit_price, 'line_total', i.line_total)) \
                                 FROM order_items i WHERE i.order_id = o.id), '[]'::jsonb)) ORDER BY o.created_at) \
                       FROM orders o JOIN stores s ON s.id = o.store_id WHERE o.buyer_id = $1), '[]'::jsonb), \
           'disputes', COALESCE((SELECT jsonb_agg(jsonb_build_object('id', d.id, 'order_id', d.order_id, 'reason', d.reason::text, \
                          'description', d.description, 'status', d.status::text, 'requested_amount', d.requested_amount, \
                          'decision', d.decision, 'decision_amount', d.decision_amount, 'created_at', d.created_at) ORDER BY d.created_at) \
                       FROM disputes d WHERE d.opened_by = $1), '[]'::jsonb), \
           'reviews', COALESCE((SELECT jsonb_agg(jsonb_build_object('order_id', r.order_id, 'store_id', r.store_id, \
                          'rating', r.rating, 'comment', r.comment, 'created_at', r.created_at) ORDER BY r.created_at) \
                       FROM reviews r WHERE r.buyer_id = $1), '[]'::jsonb), \
           'consents', COALESCE((SELECT jsonb_agg(jsonb_build_object('kind', c.kind, 'version', c.version, \
                          'accepted_at', c.accepted_at) ORDER BY c.id) FROM consent_log c WHERE c.user_id = $1), '[]'::jsonb) \
         )",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
}

/// Anonimkan akun yang sudah `DELETED`. `Ok(false)` bila akun tidak ada atau belum dihapus (tidak ada yang diubah).
/// Jumlah transaksi, ulasan, strike dan hash blacklist dipertahankan; snapshot order di-scrub.
pub async fn anonymise_user(
    conn: &mut PgConnection,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT role::text FROM users WHERE id = $1 AND status = 'DELETED' FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((role,)) = row else {
        return Ok(false);
    };
    sqlx::query(
        "UPDATE users SET full_name = 'Pengguna Terhapus', phone_e164 = $2, email = NULL, password_hash = '!', \
                status_reason = NULL, status_until = NULL, totp_secret_enc = NULL, deleted_at = COALESCE(deleted_at, $3) \
         WHERE id = $1",
    )
    .bind(user_id)
    .bind(ANON_PHONE)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE devices SET fcm_token = NULL WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM web_push_subscriptions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, $2) WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE buyer_addresses SET recipient_name = 'Dihapus', recipient_phone = $2, address_text = 'Dihapus', landmark = NULL, \
                location = ST_SetSRID(ST_MakePoint(0, 0), 4326)::geography, deleted_at = COALESCE(deleted_at, $3) \
         WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(ANON_PHONE)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE orders SET recipient_name = 'Dihapus', recipient_phone = $2, address_text = 'Dihapus', landmark = NULL, \
                buyer_note = NULL, delivery_point = store_point_snapshot, buyer_gps_point = store_point_snapshot \
         WHERE buyer_id = $1",
    )
    .bind(user_id)
    .bind(ANON_PHONE)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE gps_integrity_events SET point = NULL WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    if role == "SELLER" {
        sqlx::query("UPDATE stores SET closed_at = COALESCE(closed_at, $2) WHERE owner_id = $1")
            .bind(user_id)
            .bind(now)
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM store_notify_phones WHERE store_id IN (SELECT id FROM stores WHERE owner_id = $1)")
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(true)
}

/// Lepas referensi bukti sengketa yang keputusannya lebih tua dari `months` bulan. Berkas dan baris media
/// dibersihkan `PURGE_ORPHAN_MEDIA` setelah tidak ada lagi yang merujuknya. Mengembalikan jumlah baris bukti.
pub async fn purge_dispute_evidence(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
    months: i64,
) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM dispute_evidence WHERE dispute_id IN ( \
           SELECT id FROM disputes WHERE decided_at IS NOT NULL AND decided_at < $1 - make_interval(months => $2::int))",
    )
    .bind(now)
    .bind(months as i32)
    .execute(conn)
    .await?
    .rows_affected())
}

/// Hapus dokumen KYC (KTP, selfie) dan NIK terenkripsi untuk toko yang ditutup lebih dari `months` bulan.
/// `ktp_hash` dipertahankan (pencegahan pendaftaran ulang). Mengembalikan jumlah toko yang dibersihkan.
pub async fn purge_kyc(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
    months: i64,
) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "DELETE FROM store_documents WHERE doc_type IN ('KTP','SELFIE_KTP') AND store_id IN ( \
           SELECT id FROM stores WHERE closed_at IS NOT NULL AND closed_at < $1 - make_interval(months => $2::int))",
    )
    .bind(now)
    .bind(months as i32)
    .execute(&mut *conn)
    .await?;
    Ok(sqlx::query(
        "UPDATE stores SET ktp_enc = NULL, ktp_last4 = NULL \
         WHERE closed_at IS NOT NULL AND closed_at < $1 - make_interval(months => $2::int) \
           AND (ktp_enc IS NOT NULL OR ktp_last4 IS NOT NULL)",
    )
    .bind(now)
    .bind(months as i32)
    .execute(conn)
    .await?
    .rows_affected())
}

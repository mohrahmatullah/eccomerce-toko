//! Penulisan `admin_audit_logs` (append-only) untuk aksi admin; selalu dipanggil dalam transaksi aksinya.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

pub struct Entry<'a> {
    pub admin_id: Uuid,
    pub action: &'a str,
    pub target_type: &'a str,
    pub target_id: &'a str,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub reason: Option<&'a str>,
    /// IP klien (teks); nilai yang bukan alamat IP sah disimpan sebagai NULL.
    pub ip: Option<&'a str>,
}

pub async fn insert(conn: &mut PgConnection, e: Entry<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason, ip) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $8::text ~ '^[0-9a-fA-F:.]+$' THEN $8::inet END)",
    )
    .bind(e.admin_id)
    .bind(e.action)
    .bind(e.target_type)
    .bind(e.target_id)
    .bind(e.before)
    .bind(e.after)
    .bind(e.reason)
    .bind(e.ip)
    .execute(conn)
    .await?;
    Ok(())
}

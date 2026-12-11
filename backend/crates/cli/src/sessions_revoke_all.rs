use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::CliError;

/// Cabut semua sesi (refresh token buyer, seller, dan cookie admin) dan naikkan ambang `auth_min_iat` ke `at`,
/// sehingga access token lama ditolak TOKEN_EXPIRED. Ambang tidak pernah turun (idempoten dan aman diulang).
/// `operator` (opsional) mencatat riwayat pengaturan; tanpa operator hanya pengaturannya yang berubah.
/// Mengembalikan jumlah refresh token yang dicabut.
pub async fn sessions_revoke_all(
    pool: &PgPool,
    at: DateTime<Utc>,
    operator: Option<Uuid>,
) -> Result<u64, CliError> {
    let mut tx = pool.begin().await?;
    let old: Option<i64> = sqlx::query_scalar(
        "SELECT (value #>> '{}')::bigint FROM system_settings WHERE key = 'auth_min_iat' FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await?;
    let old = old.unwrap_or(0);
    let new = old.max(at.timestamp());
    let revoked = sqlx::query("UPDATE refresh_tokens SET revoked_at = $1 WHERE revoked_at IS NULL")
        .bind(at)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query(
        "INSERT INTO system_settings (key, value, description, updated_by) \
         VALUES ('auth_min_iat', to_jsonb($1::bigint), '[DERIVED] Epoch detik; access token dengan iat lebih kecil ditolak', $2) \
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(new)
    .bind(operator)
    .execute(&mut *tx)
    .await?;
    if let Some(op) = operator {
        sqlx::query(
            "INSERT INTO system_settings_history (key, old_value, new_value, changed_by) \
             VALUES ('auth_min_iat', to_jsonb($1::bigint), to_jsonb($2::bigint), $3)",
        )
        .bind(old)
        .bind(new)
        .bind(op)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(revoked)
}

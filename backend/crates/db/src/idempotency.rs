//! Tabel `idempotency_keys` sebagai pemutus (FRD G15): klaim atomik per (user, endpoint, key).

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, PartialEq)]
pub enum Claim {
    /// Kunci baru: pemanggil menjalankan efeknya lalu memanggil `complete`.
    Claimed,
    /// Kunci sudah ada. `response` kosong bila pemilik klaim belum selesai.
    Existing {
        request_hash: Vec<u8>,
        response: Option<(i16, Value)>,
    },
}

pub async fn claim(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
    key: Uuid,
    request_hash: &[u8],
) -> Result<Claim, sqlx::Error> {
    let inserted = sqlx::query(
        "INSERT INTO idempotency_keys (key, user_id, endpoint, request_hash) VALUES ($1,$2,$3,$4)
         ON CONFLICT (user_id, endpoint, key) DO NOTHING",
    )
    .bind(key)
    .bind(user_id)
    .bind(endpoint)
    .bind(request_hash)
    .execute(pool)
    .await?
    .rows_affected();
    if inserted == 1 {
        return Ok(Claim::Claimed);
    }
    let row: Option<(Vec<u8>, Option<i16>, Option<Value>)> = sqlx::query_as(
        "SELECT request_hash, response_status, response_body FROM idempotency_keys
         WHERE user_id=$1 AND endpoint=$2 AND key=$3",
    )
    .bind(user_id)
    .bind(endpoint)
    .bind(key)
    .fetch_optional(pool)
    .await?;
    let Some((request_hash, status, body)) = row else {
        // dilepas pemiliknya di antara dua query; pemanggil mencoba lagi
        return Ok(Claim::Existing {
            request_hash: vec![],
            response: None,
        });
    };
    Ok(Claim::Existing {
        request_hash,
        response: status.zip(body),
    })
}

pub async fn complete(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
    key: Uuid,
    status: i16,
    body: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE idempotency_keys SET response_status=$4, response_body=$5
         WHERE user_id=$1 AND endpoint=$2 AND key=$3",
    )
    .bind(user_id)
    .bind(endpoint)
    .bind(key)
    .bind(status)
    .bind(body)
    .execute(pool)
    .await?;
    Ok(())
}

/// Lepas klaim yang efeknya gagal agar klien dapat mengulang dengan kunci yang sama.
pub async fn release(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
    key: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM idempotency_keys WHERE user_id=$1 AND endpoint=$2 AND key=$3 AND response_status IS NULL",
    )
    .bind(user_id)
    .bind(endpoint)
    .bind(key)
    .execute(pool)
    .await?;
    Ok(())
}

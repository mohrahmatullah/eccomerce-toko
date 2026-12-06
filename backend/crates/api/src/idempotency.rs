//! Eksekusi idempoten (FRD G15): klaim atomik di `idempotency_keys`; permintaan ulang mendapat
//! respons tersimpan + `Idempotent-Replay: true`; payload beda -> 422; permintaan paralel menunggu pemilik klaim.

use crate::error::{AppError, ErrorKind};
use crate::routes::ok;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use db::idempotency::{self, Claim};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::future::Future;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Lama maksimum menunggu pemilik klaim yang sedang berjalan.
const WAIT_LIMIT: Duration = Duration::from_secs(10);
const POLL_EVERY: Duration = Duration::from_millis(40);

pub fn request_hash<T: Serialize>(payload: &T) -> Vec<u8> {
    let canonical = serde_json::to_vec(payload).unwrap_or_default();
    Sha256::digest(canonical).to_vec()
}

fn replay(status: i16, body: Value) -> Response {
    // Pembuatan sukses (201) diputar ulang sebagai 200 (FRD G15): order yang sama, bukan order baru.
    let code = match StatusCode::from_u16(status as u16) {
        Ok(StatusCode::CREATED) | Err(_) => StatusCode::OK,
        Ok(c) => c,
    };
    let mut res = (code, ok(body)).into_response();
    res.headers_mut()
        .insert("idempotent-replay", HeaderValue::from_static("true"));
    res
}

pub async fn run<T, F, Fut>(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
    key: Uuid,
    payload: &T,
    effect: F,
) -> Result<Response, AppError>
where
    T: Serialize,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(StatusCode, Value), AppError>>,
{
    let hash = request_hash(payload);
    let started = Instant::now();
    loop {
        match idempotency::claim(pool, user_id, endpoint, key, &hash).await? {
            Claim::Claimed => break,
            Claim::Existing {
                request_hash: stored,
                response,
            } => {
                if !stored.is_empty() && stored != hash {
                    return Err(AppError::new(ErrorKind::IDEMPOTENCY_KEY_REUSED));
                }
                if let Some((status, body)) = response {
                    return Ok(replay(status, body));
                }
                if started.elapsed() > WAIT_LIMIT {
                    return Err(AppError::new(ErrorKind::SERVICE_UNAVAILABLE).retry_after(1));
                }
                tokio::time::sleep(POLL_EVERY).await;
            }
        }
    }
    match effect().await {
        Ok((status, body)) => {
            idempotency::complete(pool, user_id, endpoint, key, status.as_u16() as i16, &body)
                .await?;
            Ok((status, ok(body)).into_response())
        }
        Err(e) => {
            // efek gagal: lepas klaim agar klien dapat mengulang dengan kunci yang sama
            if let Err(re) = idempotency::release(pool, user_id, endpoint, key).await {
                tracing::error!(error = %re, "gagal melepas klaim idempotensi");
            }
            Err(e)
        }
    }
}

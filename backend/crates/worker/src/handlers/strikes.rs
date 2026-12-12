//! fraud-reputation: `RELEASE_COD_BAN` (lepas blokir COD bila tidak diperpanjang) dan `STRIKE_DECAY`
//! (hitung ulang tier dan penurunan peringkat; baris strike tidak dihapus). Keduanya idempoten.

use crate::registry::job_type;
use crate::runner::{Outcome, Runner};
use domain::clock::Clock;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

pub fn register(runner: &mut Runner, pool: PgPool, clock: Arc<dyn Clock>) {
    let (p, c) = (pool.clone(), clock.clone());
    runner.register_outcome(job_type::RELEASE_COD_BAN, move |payload: Value| {
        let (p, c) = (p.clone(), c.clone());
        async move {
            let user: Uuid = payload
                .get("user_id")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| "payload.user_id tidak valid".to_owned())?;
            let mut conn = p.acquire().await.map_err(|e| e.to_string())?;
            match db::fraud::release_cod_ban(&mut conn, user, c.now())
                .await
                .map_err(|e| e.to_string())?
            {
                Some(_) => Ok(Outcome::Done),
                None => Ok(Outcome::Skipped),
            }
        }
    });
    runner.register_outcome(job_type::STRIKE_DECAY, move |_| {
        let (p, c) = (pool.clone(), clock.clone());
        async move {
            let mut tx = p.begin().await.map_err(|e| e.to_string())?;
            let (b, s) = db::fraud::decay(&mut tx, c.now())
                .await
                .map_err(|e| e.to_string())?;
            tx.commit().await.map_err(|e| e.to_string())?;
            tracing::info!(buyers = b, stores = s, "STRIKE_DECAY dihitung ulang");
            Ok(Outcome::Done)
        }
    });
}

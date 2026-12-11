//! Pengirim outbox (SYS-02): ambil baris jatuh tempo dengan `FOR UPDATE SKIP LOCKED`, kirim lewat klien
//! kanal, catat hasil. Kegagalan satu kanal tidak menahan kanal lain; retry eksponensial maksimal 8 kali.

use chrono::{DateTime, Duration, Utc};
use db::order_notify;
use domain::clock::Clock;
use integrations::fcm::{self, FcmClient};
use integrations::webpush::WebPushClient;
use integrations::whatsapp::WaClient;
use integrations::SendError;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

use crate::runner::{BASE_BACKOFF_SECS, MAX_ATTEMPTS, MAX_BACKOFF_SECS};

const BATCH: i64 = 50;

#[derive(Clone, Default)]
pub struct Senders {
    pub wa: Option<WaClient>,
    pub fcm: Option<FcmClient>,
    pub push: Option<WebPushClient>,
}

pub struct OutboxCtx {
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub senders: Senders,
}

struct Row {
    id: Uuid,
    channel: String,
    to_address: String,
    template: String,
    params: Value,
    attempts: i32,
}

/// Kirim satu putaran baris yang jatuh tempo. Mengembalikan jumlah baris yang diproses.
pub async fn send_due(ctx: &OutboxCtx) -> Result<usize, sqlx::Error> {
    let now = ctx.clock.now();
    let rows = claim(&ctx.pool, now).await?;
    let n = rows.len();
    for r in rows {
        let result = send_one(ctx, &r).await;
        record(&ctx.pool, &r, result, ctx.clock.now()).await?;
    }
    Ok(n)
}

async fn claim(pool: &PgPool, now: DateTime<Utc>) -> Result<Vec<Row>, sqlx::Error> {
    let rows: Vec<(Uuid, String, String, String, Value, i32)> = sqlx::query_as(
        "UPDATE notification_outbox SET status = 'SENDING' WHERE id IN ( \
            SELECT id FROM notification_outbox \
            WHERE status IN ('QUEUED','FAILED') AND attempts < $1 AND next_attempt_at <= $2 \
            ORDER BY next_attempt_at LIMIT $3 FOR UPDATE SKIP LOCKED) \
         RETURNING id, channel::text, to_address, template, params, attempts",
    )
    .bind(MAX_ATTEMPTS)
    .bind(now)
    .bind(BATCH)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, channel, to_address, template, params, attempts)| Row {
                id,
                channel,
                to_address,
                template,
                params,
                attempts,
            },
        )
        .collect())
}

enum Sent {
    Id(Option<String>),
    /// Dibatalkan sebelum kirim (opt-out STOP).
    Cancelled,
}

fn not_configured(what: &str) -> SendError {
    SendError::Provider {
        code: "CHANNEL_NOT_CONFIGURED".into(),
        detail: format!("klien {what} belum dikonfigurasi"),
    }
}

async fn send_one(ctx: &OutboxCtx, r: &Row) -> Result<Sent, SendError> {
    match r.channel.as_str() {
        "WHATSAPP" => send_wa(ctx, r).await,
        "FCM" => {
            let c = ctx
                .senders
                .fcm
                .as_ref()
                .ok_or_else(|| not_configured("FCM"))?;
            c.send(&fcm_message(r)).await.map(|id| Sent::Id(Some(id)))
        }
        "WEBPUSH" => {
            let c = ctx
                .senders
                .push
                .as_ref()
                .ok_or_else(|| not_configured("Web Push"))?;
            c.send(&r.to_address).await.map(|()| Sent::Id(None))
        }
        other => Err(SendError::Provider {
            code: "CHANNEL_UNSUPPORTED".into(),
            detail: other.to_owned(),
        }),
    }
}

async fn send_wa(ctx: &OutboxCtx, r: &Row) -> Result<Sent, SendError> {
    let db_err = |e: sqlx::Error| SendError::Provider {
        code: "DB_ERROR".into(),
        detail: e.to_string().chars().take(200).collect(),
    };
    let tpl: Option<(String, String, Value)> = sqlx::query_as(
        "SELECT language, category, variables FROM wa_templates WHERE name = $1 AND is_active",
    )
    .bind(&r.template)
    .fetch_optional(&ctx.pool)
    .await
    .map_err(db_err)?;
    let Some((lang, category, variables)) = tpl else {
        return Err(SendError::Provider {
            code: "TEMPLATE_UNKNOWN".into(),
            detail: r.template.clone(),
        });
    };
    if category != "AUTHENTICATION" {
        let opted_out: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM wa_opt_outs WHERE phone_hash = sha256(convert_to($1,'UTF8')))",
        )
        .bind(&r.to_address)
        .fetch_one(&ctx.pool)
        .await
        .map_err(db_err)?;
        if opted_out {
            return Ok(Sent::Cancelled);
        }
    }
    let names: Vec<String> = variables
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let values = order_notify::ordered_values(&names, &r.params);
    let c = ctx
        .senders
        .wa
        .as_ref()
        .ok_or_else(|| not_configured("WhatsApp"))?;
    c.send_template(&r.to_address, &r.template, &lang, &values)
        .await
        .map(|s| Sent::Id(Some(s.message_id)))
}

fn fcm_message(r: &Row) -> Value {
    let p = |k: &str| r.params[k].as_str().unwrap_or_default().to_owned();
    let version = r.params["version"].as_i64().unwrap_or(0) as i32;
    let (title, body, alarm) = match r.template.as_str() {
        "order_baru_penjual" => (
            "Pesanan baru",
            "Segera buka aplikasi untuk merespons.",
            true,
        ),
        "pengingat_pesanan" => ("Pengingat pesanan", "Pesanan menunggu respons Anda.", true),
        "data_ekspor_siap" => (
            "Data Anda siap diunduh",
            "Buka aplikasi untuk mengunduh berkas ekspor data.",
            false,
        ),
        "pesanan_dibatalkan_penjual" => (
            "Pesanan dibatalkan",
            "Buka aplikasi untuk melihat rincian.",
            false,
        ),
        _ => (
            "Status pesanan",
            "Buka aplikasi untuk melihat rincian.",
            false,
        ),
    };
    if alarm {
        fcm::alarm_message(
            &r.to_address,
            title,
            body,
            &p("order_id"),
            &p("status"),
            version,
        )
    } else {
        fcm::update_message(
            &r.to_address,
            title,
            body,
            &p("order_id"),
            &p("status"),
            version,
        )
    }
}

fn backoff(attempts: i32) -> Duration {
    let exp = u32::try_from(attempts.saturating_sub(1).max(0))
        .unwrap_or(0)
        .min(20);
    Duration::seconds((BASE_BACKOFF_SECS << exp).min(MAX_BACKOFF_SECS))
}

async fn record(
    pool: &PgPool,
    r: &Row,
    result: Result<Sent, SendError>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    match result {
        Ok(Sent::Id(id)) => {
            sqlx::query(
                "UPDATE notification_outbox SET status='SENT', provider_message_id=$2, sent_at=$3, \
                 error_code=NULL, error_detail=NULL, attempts=attempts+1 WHERE id=$1",
            )
            .bind(r.id)
            .bind(id)
            .bind(now)
            .execute(pool)
            .await?;
        }
        Ok(Sent::Cancelled) => {
            sqlx::query("UPDATE notification_outbox SET status='CANCELLED', error_code='WA_OPT_OUT' WHERE id=$1")
                .bind(r.id)
                .execute(pool)
                .await?;
        }
        Err(e) => {
            let gone = is_gone(&r.channel, &e);
            let attempts = if gone { MAX_ATTEMPTS } else { r.attempts + 1 };
            let detail = match &e {
                SendError::Provider { detail, .. } => detail.clone(),
                SendError::Network(d) => d.clone(),
            };
            sqlx::query(
                "UPDATE notification_outbox SET status='FAILED', attempts=$2, error_code=$3, error_detail=$4, \
                 next_attempt_at=$5 WHERE id=$1",
            )
            .bind(r.id)
            .bind(attempts)
            .bind(e.code())
            .bind(detail.chars().take(200).collect::<String>())
            .bind(now + backoff(attempts))
            .execute(pool)
            .await?;
            if gone {
                cleanup_address(pool, r).await?;
            }
        }
    }
    Ok(())
}

/// Token/langganan yang sudah tidak berlaku: tidak ada gunanya mencoba ulang.
fn is_gone(channel: &str, e: &SendError) -> bool {
    match channel {
        "FCM" => matches!(e, SendError::Provider { code, .. } if code == "UNREGISTERED"),
        "WEBPUSH" => e.is_subscription_gone(),
        _ => false,
    }
}

async fn cleanup_address(pool: &PgPool, r: &Row) -> Result<(), sqlx::Error> {
    if r.channel == "FCM" {
        sqlx::query("UPDATE devices SET fcm_token = NULL WHERE fcm_token = $1")
            .bind(&r.to_address)
            .execute(pool)
            .await?;
    } else {
        sqlx::query("DELETE FROM web_push_subscriptions WHERE endpoint = $1")
            .bind(&r.to_address)
            .execute(pool)
            .await?;
    }
    Ok(())
}

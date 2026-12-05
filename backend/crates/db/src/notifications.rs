//! Kueri notifikasi untuk API: token perangkat, langganan Web Push, preferensi WA, deep link, status
//! webhook WhatsApp, opt-out STOP, dan log admin (daftar, kesehatan, retry, template).

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// Simpan token FCM pada perangkat pemanggil; token yang sama dilepas dari perangkat lain (satu pemilik).
pub async fn set_fcm_token(
    pool: &PgPool,
    user_id: Uuid,
    device_id: Uuid,
    token: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE devices SET fcm_token = NULL WHERE fcm_token = $1 AND id <> $2")
        .bind(token)
        .bind(device_id)
        .execute(&mut *tx)
        .await?;
    let n = sqlx::query("UPDATE devices SET fcm_token = $1 WHERE id = $2 AND user_id = $3")
        .bind(token)
        .bind(device_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(n == 1)
}

pub async fn upsert_push_subscription(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
    p256dh: &str,
    auth: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO web_push_subscriptions (id, user_id, endpoint, p256dh, auth) VALUES ($1,$2,$3,$4,$5) \
         ON CONFLICT (user_id, endpoint) DO UPDATE SET p256dh = EXCLUDED.p256dh, auth = EXCLUDED.auth",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(endpoint)
    .bind(p256dh)
    .bind(auth)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_wa_notify(pool: &PgPool, buyer_id: Uuid, on: bool) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query("UPDATE buyer_profiles SET wa_notify = $2 WHERE user_id = $1")
            .bind(buyer_id)
            .bind(on)
            .execute(pool)
            .await?
            .rows_affected()
            == 1,
    )
}

/// Deep link: hanya pesanan milik toko penjual itu (IDOR: toko lain -> `None`).
pub async fn resolve_order(
    pool: &PgPool,
    owner_id: Uuid,
    short_code: &str,
) -> Result<Option<(Uuid, String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.id, o.short_code, o.status::text FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE o.short_code = $1 AND s.owner_id = $2",
    )
    .bind(short_code)
    .bind(owner_id)
    .fetch_optional(pool)
    .await
}

/// Maju-saja dan idempoten: status yang sama atau lebih rendah tidak mengubah apa pun.
pub async fn apply_wa_status(
    pool: &PgPool,
    message_id: &str,
    status: &str,
    error_code: Option<&str>,
) -> Result<u64, sqlx::Error> {
    let q = match status {
        "delivered" => {
            "UPDATE notification_outbox SET status='DELIVERED', delivered_at=now() \
             WHERE provider_message_id=$1 AND status IN ('SENT','SENDING')"
        }
        "read" => {
            "UPDATE notification_outbox SET status='READ', read_at=now(), delivered_at=COALESCE(delivered_at, now()) \
             WHERE provider_message_id=$1 AND status IN ('SENT','SENDING','DELIVERED')"
        }
        "failed" => {
            "UPDATE notification_outbox SET status='FAILED', error_code=COALESCE($2,'WA_FAILED') \
             WHERE provider_message_id=$1 AND status IN ('SENT','SENDING')"
        }
        _ => return Ok(0),
    };
    let mut query = sqlx::query(q).bind(message_id);
    if status == "failed" {
        query = query.bind(error_code);
    }
    Ok(query.execute(pool).await?.rows_affected())
}

pub async fn opt_out(pool: &PgPool, e164: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO wa_opt_outs (phone_hash) VALUES (sha256(convert_to($1,'UTF8'))) ON CONFLICT DO NOTHING")
        .bind(e164)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
pub struct OutboxView {
    pub id: Uuid,
    pub channel: String,
    pub to_address: String,
    pub order_id: Option<Uuid>,
    pub order_code: Option<String>,
    pub template: String,
    pub status: String,
    pub attempts: i32,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    pub created_at: DateTime<Utc>,
    pub sent_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Default)]
pub struct OutboxFilter {
    pub channel: Option<String>,
    pub status: Option<String>,
    pub order_code: Option<String>,
}

/// Keyset `(created_at DESC, id DESC)`; kursor = `<mikrodetik>_<uuid>`. Mengambil `limit + 1` baris.
pub async fn list_outbox(
    pool: &PgPool,
    f: &OutboxFilter,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> Result<Vec<OutboxView>, sqlx::Error> {
    sqlx::query_as(
        "SELECT n.id, n.channel::text, n.to_address, n.order_id, o.order_code, n.template, n.status::text, \
                n.attempts, n.error_code, n.error_detail, n.created_at, n.sent_at, n.delivered_at \
         FROM notification_outbox n LEFT JOIN orders o ON o.id = n.order_id \
         WHERE ($1::text IS NULL OR n.channel::text = $1) \
           AND ($2::text IS NULL OR n.status::text = $2) \
           AND ($3::text IS NULL OR o.order_code = $3) \
           AND ($4::timestamptz IS NULL OR (n.created_at, n.id) < ($4, $5)) \
         ORDER BY n.created_at DESC, n.id DESC LIMIT $6",
    )
    .bind(f.channel.as_deref())
    .bind(f.status.as_deref())
    .bind(f.order_code.as_deref())
    .bind(cursor.map(|c| c.0))
    .bind(cursor.map(|c| c.1))
    .bind(limit)
    .fetch_all(pool)
    .await
}

#[derive(Debug)]
pub struct Health {
    pub queue_depth: i64,
    pub failed_count: i64,
    pub wa_failure_ratio: f64,
    pub degraded: bool,
}

/// [DERIVED] Degradasi: rasio gagal WA >= 50% dengan minimal 5 pesan dalam 1 jam terakhir.
pub async fn health(pool: &PgPool) -> Result<Health, sqlx::Error> {
    let (depth, failed): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status IN ('QUEUED','SENDING')), \
                count(*) FILTER (WHERE status='FAILED' AND created_at > now() - interval '24 hours') \
         FROM notification_outbox",
    )
    .fetch_one(pool)
    .await?;
    let (wa_failed, wa_total): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status='FAILED'), \
                count(*) FILTER (WHERE status IN ('SENT','DELIVERED','READ','FAILED')) \
         FROM notification_outbox WHERE channel='WHATSAPP' AND created_at > now() - interval '1 hour'",
    )
    .fetch_one(pool)
    .await?;
    let ratio = if wa_total == 0 {
        0.0
    } else {
        wa_failed as f64 / wa_total as f64
    };
    Ok(Health {
        queue_depth: depth,
        failed_count: failed,
        wa_failure_ratio: ratio,
        degraded: wa_total >= 5 && ratio >= 0.5,
    })
}

pub enum RetryResult {
    Queued,
    NotFound,
    NotFailed,
}

pub async fn retry(pool: &PgPool, id: Uuid, admin_id: Uuid) -> Result<RetryResult, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let row: Option<(String, i32)> = sqlx::query_as(
        "SELECT status::text, attempts FROM notification_outbox WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, attempts)) = row else {
        return Ok(RetryResult::NotFound);
    };
    if status != "FAILED" {
        return Ok(RetryResult::NotFailed);
    }
    sqlx::query("UPDATE notification_outbox SET status='QUEUED', attempts=0, next_attempt_at=now(), error_code=NULL, error_detail=NULL WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        admin_id,
        "NOTIFICATION_RETRY",
        "notification",
        &id.to_string(),
        Some(serde_json::json!({"status": status, "attempts": attempts})),
        Some(serde_json::json!({"status": "QUEUED"})),
    )
    .await?;
    tx.commit().await?;
    Ok(RetryResult::Queued)
}

pub async fn audit(
    conn: &mut sqlx::PgConnection,
    admin_id: Uuid,
    action: &str,
    target_type: &str,
    target_id: &str,
    before: Option<Value>,
    after: Option<Value>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(admin_id)
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(before)
    .bind(after)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
pub struct TemplateView {
    pub name: String,
    pub language: String,
    pub category: String,
    pub body_preview: String,
    pub variables: Value,
    pub meta_status: String,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

pub async fn list_templates(pool: &PgPool) -> Result<Vec<TemplateView>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, language, category, body_preview, variables, meta_status, is_active, updated_at \
         FROM wa_templates ORDER BY name",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_template(pool: &PgPool, name: &str) -> Result<Option<TemplateView>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, language, category, body_preview, variables, meta_status, is_active, updated_at \
         FROM wa_templates WHERE name = $1",
    )
    .bind(name)
    .fetch_optional(pool)
    .await
}

/// Ubah template dan catat sebelum/sesudah di `admin_audit_logs` dalam satu transaksi.
pub async fn update_template(
    pool: &PgPool,
    admin_id: Uuid,
    name: &str,
    body_preview: &str,
    variables: &Value,
    is_active: bool,
    meta_status: Option<&str>,
) -> Result<Option<TemplateView>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let before: Option<TemplateView> = sqlx::query_as(
        "SELECT name, language, category, body_preview, variables, meta_status, is_active, updated_at \
         FROM wa_templates WHERE name = $1 FOR UPDATE",
    )
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(before) = before else {
        return Ok(None);
    };
    let after: TemplateView = sqlx::query_as(
        "UPDATE wa_templates SET body_preview=$2, variables=$3, is_active=$4, \
                meta_status=COALESCE($5, meta_status), updated_by=$6, updated_at=now() \
         WHERE name=$1 RETURNING name, language, category, body_preview, variables, meta_status, is_active, updated_at",
    )
    .bind(name)
    .bind(body_preview)
    .bind(variables)
    .bind(is_active)
    .bind(meta_status)
    .bind(admin_id)
    .fetch_one(&mut *tx)
    .await?;
    let snap = |t: &TemplateView| serde_json::json!({"body_preview": t.body_preview, "variables": t.variables, "is_active": t.is_active, "meta_status": t.meta_status});
    audit(
        &mut tx,
        admin_id,
        "WA_TEMPLATE_UPDATE",
        "wa_template",
        name,
        Some(snap(&before)),
        Some(snap(&after)),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(after))
}

//! notifications-worker: token perangkat, Web Push, preferensi WA, deep link, webhook WhatsApp, dan log admin.

use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthAdmin, AuthBuyer, AuthSeller, Page, Validate, ValidatedJson};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, TimeZone, Utc};
use domain::permissions::Permission;
use dto::{
    Envelope, NotificationHealth, NotificationItem, NotificationRetried, ResolvedOrder,
    TemplateTestResult, TemplateVariable, WaTemplate,
};
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use utoipa::ToSchema;
use uuid::Uuid;

fn db_err(e: sqlx::Error) -> AppError {
    AppError::internal(e)
}

// ---------- token FCM ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FcmTokenBody {
    pub fcm_token: String,
}

impl Validate for FcmTokenBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        self.fcm_token = self.fcm_token.trim().to_owned();
        let n = self.fcm_token.chars().count();
        if n == 0 || n > 4096 || self.fcm_token.chars().any(char::is_whitespace) {
            return vec![("fcm_token", "INVALID")];
        }
        vec![]
    }
}

fn fcm_invalid(e: AppError) -> AppError {
    if e.kind == ErrorKind::VALIDATION_ERROR {
        e.with_message("Token FCM tidak valid.")
    } else {
        e
    }
}

async fn save_fcm(
    state: &AppState,
    claims: &services::tokens::Claims,
    token: &str,
) -> Result<StatusCode, AppError> {
    let user = Uuid::parse_str(&claims.sub).map_err(AppError::internal)?;
    let device = Uuid::parse_str(&claims.did).map_err(AppError::internal)?;
    if db::notifications::set_fcm_token(&state.pool, user, device, token)
        .await
        .map_err(db_err)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::not_found())
    }
}

#[utoipa::path(
    put, path = "/api/v1/buyer/devices/fcm", tag = "notifications", request_body = FcmTokenBody,
    responses((status = 204, description = "Token tersimpan"), (status = 400, description = "VALIDATION_ERROR: Token FCM tidak valid.", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn buyer_fcm(
    State(state): State<AppState>,
    auth: AuthBuyer,
    body: Result<ValidatedJson<FcmTokenBody>, AppError>,
) -> Result<StatusCode, AppError> {
    let ValidatedJson(b) = body.map_err(fcm_invalid)?;
    save_fcm(&state, &auth.0, &b.fcm_token).await
}

#[utoipa::path(
    put, path = "/api/v1/seller/devices/fcm", tag = "notifications", request_body = FcmTokenBody,
    responses((status = 204, description = "Token tersimpan"), (status = 400, description = "VALIDATION_ERROR: Token FCM tidak valid.", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn seller_fcm(
    State(state): State<AppState>,
    auth: AuthSeller,
    body: Result<ValidatedJson<FcmTokenBody>, AppError>,
) -> Result<StatusCode, AppError> {
    let ValidatedJson(b) = body.map_err(fcm_invalid)?;
    save_fcm(&state, &auth.0, &b.fcm_token).await
}

// ---------- Web Push ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PushKeys {
    pub p256dh: String,
    pub auth: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PushSubscribeBody {
    pub endpoint: String,
    pub keys: PushKeys,
}

impl Validate for PushSubscribeBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut bad = vec![];
        if !integrations::webpush::is_allowed_endpoint(&self.endpoint) || self.endpoint.len() > 2048
        {
            bad.push(("endpoint", "INVALID_URL"));
        }
        if self.keys.p256dh.is_empty() || self.keys.p256dh.len() > 256 {
            bad.push(("keys.p256dh", "INVALID"));
        }
        if self.keys.auth.is_empty() || self.keys.auth.len() > 128 {
            bad.push(("keys.auth", "INVALID"));
        }
        bad
    }
}

#[utoipa::path(
    post, path = "/api/v1/seller/web-push/subscribe", tag = "notifications", request_body = PushSubscribeBody,
    responses((status = 204, description = "Langganan tersimpan"), (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn web_push_subscribe(
    State(state): State<AppState>,
    auth: AuthSeller,
    ValidatedJson(b): ValidatedJson<PushSubscribeBody>,
) -> Result<StatusCode, AppError> {
    db::notifications::upsert_push_subscription(
        &state.pool,
        auth.user_id(),
        &b.endpoint,
        &b.keys.p256dh,
        &b.keys.auth,
    )
    .await
    .map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- preferensi WA pembeli ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WaNotifyBody {
    pub wa_notify: bool,
}

impl Validate for WaNotifyBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/buyer/notification-preferences", tag = "notifications", request_body = WaNotifyBody,
    responses((status = 204, description = "Preferensi tersimpan")),
    security(("bearer" = []))
)]
pub async fn buyer_preferences(
    State(state): State<AppState>,
    auth: AuthBuyer,
    ValidatedJson(b): ValidatedJson<WaNotifyBody>,
) -> Result<StatusCode, AppError> {
    if db::notifications::set_wa_notify(&state.pool, auth.user_id(), b.wa_notify)
        .await
        .map_err(db_err)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::not_found())
    }
}

// ---------- deep link ----------

#[utoipa::path(
    get, path = "/api/v1/seller/orders/resolve/{short_code}", tag = "notifications",
    params(("short_code" = String, Path, description = "Kode pendek pesanan")),
    responses(
        (status = 200, description = "Pesanan milik toko penjual", body = Envelope<ResolvedOrder>),
        (status = 404, description = "Pesanan tidak ditemukan.", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn resolve_order(
    State(state): State<AppState>,
    auth: AuthSeller,
    Path(short_code): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let found = db::notifications::resolve_order(&state.pool, auth.user_id(), &short_code)
        .await
        .map_err(db_err)?;
    match found {
        Some((order_id, short_code, status)) => Ok(ok(ResolvedOrder {
            order_id,
            short_code,
            status,
        })),
        None => Err(AppError::not_found().with_message("Pesanan tidak ditemukan.")),
    }
}

// ---------- webhook WhatsApp ----------

#[derive(Deserialize)]
pub struct VerifyQuery {
    #[serde(rename = "hub.mode")]
    mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    token: Option<String>,
    #[serde(rename = "hub.challenge")]
    challenge: Option<String>,
}

#[utoipa::path(
    get, path = "/webhooks/whatsapp", tag = "webhooks",
    responses((status = 200, description = "hub.challenge", content_type = "text/plain"),
              (status = 403, description = "FORBIDDEN_ROLE: Verifikasi webhook gagal.", body = dto::ApiError))
)]
pub async fn wa_verify(
    State(state): State<AppState>,
    Query(q): Query<VerifyQuery>,
) -> Result<Response, AppError> {
    let expected = state.config.notify.wa_verify_token.as_deref().unwrap_or("");
    let given = q.token.as_deref().unwrap_or("");
    let same = !expected.is_empty() && bool::from(given.as_bytes().ct_eq(expected.as_bytes()));
    if q.mode.as_deref() == Some("subscribe") && same {
        if let Some(c) = q.challenge {
            return Ok((StatusCode::OK, [("content-type", "text/plain")], c).into_response());
        }
    }
    Err(AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Verifikasi webhook gagal."))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn signature_ok(secret: &str, headers: &HeaderMap, body: &[u8]) -> bool {
    if secret.is_empty() {
        return false;
    }
    let Some(given) = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("sha256="))
    else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    let expected = hex(&mac.finalize().into_bytes());
    bool::from(
        expected
            .as_bytes()
            .ct_eq(given.to_ascii_lowercase().as_bytes()),
    )
}

#[utoipa::path(
    post, path = "/webhooks/whatsapp", tag = "webhooks",
    responses((status = 200, description = "Diterima (idempoten)"),
              (status = 401, description = "UNAUTHENTICATED: Tanda tangan tidak valid.", body = dto::ApiError))
)]
pub async fn wa_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, AppError> {
    let secret = state.config.notify.wa_app_secret.as_deref().unwrap_or("");
    if !signature_ok(secret, &headers, &body) {
        return Err(AppError::unauthenticated().with_message("Tanda tangan tidak valid."));
    }
    // Payload yang tak terbaca tetap dijawab 200 agar Meta tidak mengulang tanpa akhir.
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return Ok(StatusCode::OK);
    };
    let st = state.clone();
    tokio::spawn(async move {
        if let Err(e) = process_webhook(&st, &payload).await {
            tracing::error!(error = %e, "pemrosesan webhook WhatsApp gagal");
        }
    });
    Ok(StatusCode::OK)
}

/// Pemrosesan lanjutan: status pengiriman, opt-out STOP, dan balasan bantuan. Teks pesan tidak pernah
/// dijadikan perintah bisnis (SYS-02).
pub async fn process_webhook(state: &AppState, payload: &Value) -> Result<(), sqlx::Error> {
    let changes = payload["entry"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|e| e["changes"].as_array().into_iter().flatten());
    for change in changes {
        let value = &change["value"];
        for s in value["statuses"].as_array().into_iter().flatten() {
            let (Some(id), Some(status)) = (s["id"].as_str(), s["status"].as_str()) else {
                continue;
            };
            let code = s["errors"][0]["code"].as_i64().map(|c| c.to_string());
            db::notifications::apply_wa_status(&state.pool, id, status, code.as_deref()).await?;
        }
        for m in value["messages"].as_array().into_iter().flatten() {
            let Some(from) = m["from"].as_str() else {
                continue;
            };
            let e164 = format!("+{}", from.trim_start_matches('+'));
            let text = m["text"]["body"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_uppercase();
            if text == "STOP" {
                db::notifications::opt_out(&state.pool, &e164).await?;
                continue;
            }
            send_help(state, &e164).await;
        }
    }
    Ok(())
}

async fn send_help(state: &AppState, e164: &str) {
    let Some(cfg) = state.config.notify.wa.clone() else {
        return;
    };
    let url = state.config.notify.app_url.trim_end_matches('/').to_owned();
    let text = format!("Buka aplikasi untuk menindaklanjuti pesanan: {url}");
    if let Err(e) = integrations::whatsapp::WaClient::new(cfg)
        .send_text(e164, &text)
        .await
    {
        tracing::warn!(code = %e.code(), "balasan bantuan WhatsApp gagal");
    }
}

// ---------- admin: log notifikasi ----------

fn mask(channel: &str, addr: &str) -> String {
    let chars: Vec<char> = addr.chars().collect();
    match channel {
        "WHATSAPP" if chars.len() > 8 => {
            let head: String = chars[..5].iter().collect();
            let tail: String = chars[chars.len() - 3..].iter().collect();
            format!("{head}****{tail}")
        }
        "WEBPUSH" => addr
            .split_once("://")
            .map(|(s, r)| format!("{s}://{}/…", r.split('/').next().unwrap_or("")))
            .unwrap_or_else(|| "****".into()),
        _ if chars.len() > 8 => {
            let head: String = chars[..4].iter().collect();
            let tail: String = chars[chars.len() - 4..].iter().collect();
            format!("{head}…{tail}")
        }
        _ => "****".into(),
    }
}

fn iso(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn encode_cursor(t: DateTime<Utc>, id: Uuid) -> String {
    format!("{}_{id}", t.timestamp_micros())
}

fn decode_cursor(c: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (micros, id) = c.split_once('_')?;
    Some((
        Utc.timestamp_micros(micros.parse().ok()?).single()?,
        id.parse().ok()?,
    ))
}

#[derive(Deserialize)]
pub struct ListQuery {
    channel: Option<String>,
    status: Option<String>,
    order_code: Option<String>,
}

const CHANNELS: [&str; 4] = ["WHATSAPP", "FCM", "WEBPUSH", "SMS"];
const STATUSES: [&str; 7] = [
    "QUEUED",
    "SENDING",
    "SENT",
    "DELIVERED",
    "READ",
    "FAILED",
    "CANCELLED",
];

#[utoipa::path(
    get, path = "/api/v1/admin/notifications", tag = "admin",
    params(("channel" = Option<String>, Query, description = "WHATSAPP|FCM|WEBPUSH|SMS"),
           ("status" = Option<String>, Query, description = "Status outbox"),
           ("order_code" = Option<String>, Query, description = "Kode pesanan"),
           ("limit" = Option<u32>, Query, description = "Maksimal 50"),
           ("cursor" = Option<String>, Query, description = "Kursor halaman berikutnya")),
    responses((status = 200, description = "Log notifikasi", body = Envelope<Vec<NotificationItem>>),
              (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError))
)]
pub async fn admin_list(
    State(state): State<AppState>,
    auth: AuthAdmin,
    page: Page,
    Query(q): Query<ListQuery>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewNotificationLog)?;
    if q.channel.as_deref().is_some_and(|c| !CHANNELS.contains(&c)) {
        return Err(AppError::validation("channel", "INVALID_ENUM"));
    }
    if q.status.as_deref().is_some_and(|s| !STATUSES.contains(&s)) {
        return Err(AppError::validation("status", "INVALID_ENUM"));
    }
    let cursor = match &page.cursor {
        Some(c) => Some(decode_cursor(c).ok_or_else(|| AppError::validation("cursor", "INVALID"))?),
        None => None,
    };
    let filter = db::notifications::OutboxFilter {
        channel: q.channel,
        status: q.status,
        order_code: q.order_code.filter(|c| !c.is_empty()),
    };
    let limit = i64::from(page.limit);
    let mut rows = db::notifications::list_outbox(&state.pool, &filter, cursor, limit + 1)
        .await
        .map_err(db_err)?;
    let next = (rows.len() as i64 > limit).then(|| {
        rows.truncate(limit as usize);
        rows.last().map(|r| encode_cursor(r.created_at, r.id))
    });
    let items: Vec<NotificationItem> = rows
        .into_iter()
        .map(|r| NotificationItem {
            to_address: mask(&r.channel, &r.to_address),
            id: r.id,
            channel: r.channel,
            order_id: r.order_id,
            order_code: r.order_code,
            template: r.template,
            status: r.status,
            attempts: r.attempts,
            error_code: r.error_code,
            error_detail: r.error_detail,
            created_at: iso(r.created_at),
            sent_at: r.sent_at.map(iso),
            delivered_at: r.delivered_at.map(iso),
        })
        .collect();
    Ok(ok_page(items, next.flatten()))
}

#[utoipa::path(
    get, path = "/api/v1/admin/notifications/health", tag = "admin",
    responses((status = 200, description = "Kesehatan antrean notifikasi", body = Envelope<NotificationHealth>))
)]
pub async fn admin_health(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewNotificationLog)?;
    let h = db::notifications::health(&state.pool)
        .await
        .map_err(db_err)?;
    Ok(ok(NotificationHealth {
        queue_depth: h.queue_depth,
        failed_count: h.failed_count,
        wa_failure_ratio: h.wa_failure_ratio,
        degraded: h.degraded,
    }))
}

#[utoipa::path(
    post, path = "/api/v1/admin/notifications/{id}/retry", tag = "admin",
    params(("id" = Uuid, Path, description = "Id baris outbox")),
    responses((status = 200, description = "Dijadwalkan ulang", body = Envelope<NotificationRetried>),
              (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError),
              (status = 404, description = "NOT_FOUND", body = dto::ApiError),
              (status = 409, description = "INVALID_STATE_TRANSITION (bukan FAILED)", body = dto::ApiError))
)]
pub async fn admin_retry(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::RetryNotification)?;
    match db::notifications::retry(&state.pool, id, auth.0.user_id)
        .await
        .map_err(db_err)?
    {
        db::notifications::RetryResult::Queued => Ok(ok(NotificationRetried {
            id,
            status: "QUEUED".into(),
        })),
        db::notifications::RetryResult::NotFound => Err(AppError::not_found()),
        db::notifications::RetryResult::NotFailed => {
            Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION))
        }
    }
}

// ---------- admin: template WhatsApp ----------

fn template_dto(t: db::notifications::TemplateView) -> WaTemplate {
    let variables = t
        .variables
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| TemplateVariable {
                    name: v["name"].as_str().unwrap_or_default().to_owned(),
                    example: v["example"].as_str().unwrap_or_default().to_owned(),
                })
                .collect()
        })
        .unwrap_or_default();
    WaTemplate {
        name: t.name,
        language: t.language,
        category: t.category,
        body_preview: t.body_preview,
        variables,
        meta_status: t.meta_status,
        is_active: t.is_active,
        updated_at: iso(t.updated_at),
    }
}

#[utoipa::path(
    get, path = "/api/v1/admin/wa-templates", tag = "admin",
    responses((status = 200, description = "Daftar template", body = Envelope<Vec<WaTemplate>>))
)]
pub async fn templates_list(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewNotificationLog)?;
    let rows = db::notifications::list_templates(&state.pool)
        .await
        .map_err(db_err)?;
    Ok(ok(rows.into_iter().map(template_dto).collect::<Vec<_>>()))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TemplateVariableBody {
    pub name: String,
    pub example: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TemplateUpdateBody {
    pub body_preview: String,
    pub variables: Vec<TemplateVariableBody>,
    pub is_active: bool,
    pub meta_status: Option<String>,
}

impl Validate for TemplateUpdateBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut bad = vec![];
        let n = self.body_preview.chars().count();
        if n == 0 || n > 1024 {
            bad.push(("body_preview", "LENGTH_1_1024"));
        }
        if self.variables.len() > 20
            || self
                .variables
                .iter()
                .any(|v| v.name.is_empty() || v.name.len() > 40)
        {
            bad.push(("variables", "INVALID"));
        }
        if self
            .meta_status
            .as_deref()
            .is_some_and(|s| !["PENDING", "APPROVED", "REJECTED"].contains(&s))
        {
            bad.push(("meta_status", "INVALID_ENUM"));
        }
        bad
    }
}

#[utoipa::path(
    put, path = "/api/v1/admin/wa-templates/{name}", tag = "admin", request_body = TemplateUpdateBody,
    params(("name" = String, Path, description = "Nama template")),
    responses((status = 200, description = "Template diubah", body = Envelope<WaTemplate>),
              (status = 400, description = "VALIDATION_ERROR: Variabel template tidak sesuai.", body = dto::ApiError),
              (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError),
              (status = 404, description = "NOT_FOUND", body = dto::ApiError))
)]
pub async fn template_update(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(name): Path<String>,
    ValidatedJson(b): ValidatedJson<TemplateUpdateBody>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageCatalogMeta)?;
    if domain::wa_template::validate(&b.body_preview, b.variables.len()).is_err() {
        return Err(AppError::validation("body_preview", "VARIABLE_MISMATCH")
            .with_message("Variabel template tidak sesuai."));
    }
    let vars: Value = Value::Array(
        b.variables
            .iter()
            .map(|v| json!({"name": v.name, "example": v.example}))
            .collect(),
    );
    let updated = db::notifications::update_template(
        &state.pool,
        auth.0.user_id,
        &name,
        &b.body_preview,
        &vars,
        b.is_active,
        b.meta_status.as_deref(),
    )
    .await
    .map_err(db_err)?;
    updated
        .map(|t| ok(template_dto(t)))
        .ok_or_else(AppError::not_found)
}

#[utoipa::path(
    post, path = "/api/v1/admin/wa-templates/{name}/test", tag = "admin",
    params(("name" = String, Path, description = "Nama template")),
    responses((status = 200, description = "Uji kirim terkirim", body = Envelope<TemplateTestResult>),
              (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError),
              (status = 404, description = "NOT_FOUND", body = dto::ApiError),
              (status = 503, description = "SERVICE_UNAVAILABLE (provider gagal)", body = dto::ApiError))
)]
pub async fn template_test(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageCatalogMeta)?;
    let t = db::notifications::get_template(&state.pool, &name)
        .await
        .map_err(db_err)?
        .ok_or_else(AppError::not_found)?;
    let (Some(cfg), Some(phone)) = (
        state.config.notify.wa.clone(),
        state.config.notify.wa_admin_test_phone.clone(),
    ) else {
        return Err(AppError::validation("wa", "NOT_CONFIGURED")
            .with_message("Nomor uji admin belum dikonfigurasi."));
    };
    let examples: Vec<String> = t
        .variables
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v["example"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default();
    integrations::whatsapp::WaClient::new(cfg)
        .send_template(&phone, &t.name, &t.language, &examples)
        .await
        .map_err(|e| {
            tracing::warn!(code = %e.code(), "uji kirim template gagal");
            AppError::new(ErrorKind::SERVICE_UNAVAILABLE)
                .with_message(format!("Uji kirim gagal: {}", e.code()))
        })?;
    Ok(ok(TemplateTestResult {
        status: "SENT".into(),
        message: "Terkirim ke nomor admin".into(),
    }))
}

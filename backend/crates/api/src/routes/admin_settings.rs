//! admin-console ADM-CFG-01: baca, ubah, riwayat, dan rollback `system_settings` (SUPER_ADMIN saja).
//! Ubah dan rollback butuh jendela re-auth; nilai divalidasi registri skema (FRD §4.0), versi optimistis lewat
//! `expected_updated_at`, riwayat dan audit ditulis dalam transaksi yang sama.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthAdmin, ClientMeta, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use db::settings::{AdminAction, SettingsError};
use domain::permissions::Permission;
use domain::settings_schema::{self, Rule, SettingError};
use dto::{Envelope, SettingValue};
use serde::Deserialize;
use serde_json::{json, Value};
use utoipa::ToSchema;

fn rule_json(key: &str) -> Value {
    match settings_schema::rule(key) {
        Some(Rule::Int { min, max }) => json!({"type": "int", "min": min, "max": max}),
        Some(Rule::Bool) => json!({"type": "bool"}),
        Some(Rule::Enum(v)) => json!({"type": "enum", "values": v}),
        Some(Rule::SemVer) => json!({"type": "semver"}),
        Some(Rule::IntList) => json!({"type": "int_list"}),
        Some(Rule::StrList) => json!({"type": "str_list"}),
        Some(Rule::Text { min, max }) => json!({"type": "text", "min": min, "max": max}),
        None => Value::Null,
    }
}

pub fn map_settings_err(e: SettingsError) -> AppError {
    match e {
        SettingsError::Validation(SettingError::UnknownKey) | SettingsError::NotFound => {
            AppError::not_found()
        }
        SettingsError::VersionConflict => AppError::new(ErrorKind::VERSION_CONFLICT)
            .with_message("Data telah diubah pihak lain. Muat ulang."),
        SettingsError::Validation(v) => {
            let issue = match v {
                SettingError::OutOfRange => "OUT_OF_RANGE",
                _ => "WRONG_TYPE",
            };
            AppError::validation("value", issue)
        }
        SettingsError::Internal(e) => AppError::internal(e),
    }
}

#[utoipa::path(get, path = "/api/v1/admin/settings", tag = "admin-console",
    responses((status = 200, description = "Semua setting dengan aturan rentang"), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::SettingsWrite)?;
    let rows = state.settings.list().await.map_err(map_settings_err)?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let rule = rule_json(&r.key);
            json!({"key": r.key, "value": r.value, "description": r.description, "updated_at": r.updated_at, "rule": rule})
        })
        .collect();
    Ok(ok(json!({ "items": items })))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SettingBody {
    /// Nilai JSON sesuai skema key (angka, boolean, enum, daftar).
    pub value: Value,
    /// `updated_at` yang dibaca klien; bila sudah berbeda -> 409 `VERSION_CONFLICT`.
    pub expected_updated_at: Option<DateTime<Utc>>,
}

impl Validate for SettingBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

#[utoipa::path(put, path = "/api/v1/admin/settings/{key}", tag = "admin-console",
    params(("key" = String, Path, description = "Key setting")),
    request_body = SettingBody,
    responses(
        (status = 200, description = "Setting diubah", body = Envelope<SettingValue>),
        (status = 400, description = "VALIDATION_ERROR (di luar rentang)", body = dto::ApiError),
        (status = 401, description = "UNAUTHENTICATED (butuh re-auth)", body = dto::ApiError),
        (status = 403, description = "FORBIDDEN_ROLE atau CSRF_INVALID", body = dto::ApiError),
        (status = 404, description = "NOT_FOUND (key tidak dikenal)", body = dto::ApiError),
        (status = 409, description = "VERSION_CONFLICT", body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn put_setting(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(key): Path<String>,
    ValidatedJson(body): ValidatedJson<SettingBody>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::SettingsWrite)?;
    state.auth.require_reauth(&auth.0).await?;
    let applied = state
        .settings
        .update_as_admin(
            &key,
            body.value,
            AdminAction {
                admin_id: auth.0.user_id,
                action: "SETTING_UPDATE",
                ip: Some(&meta.ip),
                expected_updated_at: body.expected_updated_at,
            },
        )
        .await
        .map_err(map_settings_err)?;
    Ok(ok(
        json!({"key": key, "value": applied.value, "updated_at": applied.updated_at}),
    ))
}

#[utoipa::path(get, path = "/api/v1/admin/settings/{key}/history", tag = "admin-console",
    params(("key" = String, Path, description = "Key setting")),
    responses((status = 200, description = "Riwayat perubahan, terbaru dulu (maks 50)"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn history(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(key): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::SettingsWrite)?;
    let rows = state
        .settings
        .history(&key)
        .await
        .map_err(map_settings_err)?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| json!({"id": r.id, "old_value": r.old_value, "new_value": r.new_value, "changed_by": r.changed_by, "changed_at": r.changed_at}))
        .collect();
    Ok(ok(json!({ "items": items })))
}

#[utoipa::path(post, path = "/api/v1/admin/settings/{key}/rollback", tag = "admin-console",
    params(("key" = String, Path, description = "Key setting")),
    responses((status = 200, description = "Nilai kembali ke old_value terakhir"), (status = 400, body = dto::ApiError),
              (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, description = "Tanpa riwayat", body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn rollback(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(key): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::SettingsWrite)?;
    state.auth.require_reauth(&auth.0).await?;
    let applied = state
        .settings
        .rollback(
            &key,
            AdminAction {
                admin_id: auth.0.user_id,
                action: "SETTING_ROLLBACK",
                ip: Some(&meta.ip),
                expected_updated_at: None,
            },
        )
        .await
        .map_err(map_settings_err)?;
    Ok(ok(
        json!({"key": key, "value": applied.value, "updated_at": applied.updated_at}),
    ))
}

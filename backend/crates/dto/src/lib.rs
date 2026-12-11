//! Tipe bersama API (FRD §6.2): serde + utoipa; sumber kontrak `openapi/openapi.json`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct GeoPoint {
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct GpsFix {
    pub lat: f64,
    pub lng: f64,
    pub accuracy_m: f32,
    pub captured_at: DateTime<Utc>,
    pub is_mock: bool,
    pub provider: String,
}

/// 13 status pesanan (FRD §3.5). Nama JSON = nama enum database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderStatus {
    PendingSeller,
    Accepted,
    Preparing,
    OutForDelivery,
    DeliveredPaid,
    Completed,
    RejectedBySeller,
    CancelledByBuyer,
    CancelledBySeller,
    AutoCancelled,
    DeliveryFailed,
    Disputed,
    Refunded,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Meta {
    pub request_id: uuid::Uuid,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Envelope<T> {
    pub data: T,
    pub meta: Meta,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ErrorDetail {
    pub field: String,
    pub issue: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApiErrorBody {
    /// Kode stabil (FRD §6.1), mis. `VALIDATION_ERROR`.
    pub code: String,
    /// Pesan id-ID untuk pengguna.
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub details: Vec<ErrorDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorMeta {
    pub request_id: uuid::Uuid,
}

/// Envelope galat `{error, meta}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApiError {
    pub error: ApiErrorBody,
    pub meta: ErrorMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MinAppVersion {
    pub buyer: String,
    pub seller: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PublicConfig {
    pub buyer_radius_options_m: Vec<i64>,
    pub min_app_version: MinAppVersion,
    pub maintenance_mode: bool,
    pub tos_url: String,
    /// Versi Syarat Layanan terkini (PRV-01).
    pub tos_version: String,
    /// Versi Kebijakan Privasi terkini (PRV-01).
    pub privacy_version: String,
    /// Kontak DPO; string kosong bila belum diisi pemilik.
    pub dpo_contact: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PublicStats {
    pub active_stores: i64,
    pub completed_orders: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CategoryNode {
    pub id: uuid::Uuid,
    pub name: String,
    pub slug: String,
    pub icon: Option<String>,
    #[schema(no_recursion)]
    pub children: Vec<CategoryNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Readiness {
    pub database: String,
    pub migrations: String,
}

/// Profil ringkas pada respons autentikasi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AuthUser {
    pub id: uuid::Uuid,
    /// `BUYER`, `SELLER`, atau `ADMIN`.
    pub role: String,
    pub full_name: String,
    pub phone_e164: String,
    pub status: String,
    /// Sub-peran admin; hanya ada pada sesi admin (`GET /me`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_role: Option<String>,
}

/// Sesi baru: access JWT 15 menit dan refresh token opak (FRD §6.3).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuthSession {
    pub access_token: String,
    /// Detik; selalu 900.
    pub access_expires_in: i64,
    pub refresh_token: String,
    pub user: AuthUser,
}

/// Respons permintaan OTP; identik untuk nomor yang ada dan tidak ada.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OtpRequested {
    pub expires_in_sec: i64,
    pub resend_after_sec: i64,
}

/// Login dari perangkat baru: OTP dikirim, ulangi login dengan `otp_code` (HTTP 202).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OtpChallenge {
    /// Selalu `true`.
    pub otp_required: bool,
    pub expires_in_sec: i64,
    pub resend_after_sec: i64,
}

/// Sesi aktif (satu per perangkat); `id` dipakai di `DELETE /me/sessions/{id}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SessionItem {
    pub id: uuid::Uuid,
    /// `android` atau `web`.
    pub platform: String,
    pub app_pkg: String,
    pub app_version: Option<String>,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    /// Sesi yang sedang dipakai untuk permintaan ini.
    pub current: bool,
}

/// Langkah 1 login admin.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminLoginResult {
    /// Token pendek untuk `POST /auth/admin/mfa/verify`.
    pub mfa_token: String,
    /// `true` pada login pertama: daftarkan `totp_secret` di aplikasi autentikator.
    pub totp_enrollment_required: bool,
    /// Rahasia TOTP base32 (hanya saat pendaftaran).
    pub totp_secret: Option<String>,
    pub otpauth_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminUserData {
    pub id: uuid::Uuid,
    pub email: String,
    pub full_name: String,
    /// `SUPER_ADMIN`, `OPS_ADMIN`, `DISPUTE_MEDIATOR`, atau `SUPPORT_VIEWER`.
    pub admin_role: String,
}

/// Sesi admin; token sesi hanya ada di cookie `HttpOnly`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminSessionData {
    /// Kirim sebagai header `X-CSRF-Token` pada setiap mutasi.
    pub csrf_token: String,
    pub expires_at: DateTime<Utc>,
    pub user: AdminUserData,
    /// Kode pemulihan sekali pakai; hanya pada aktivasi TOTP pertama.
    #[serde(default)]
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SettingValue {
    pub key: String,
    pub value: serde_json::Value,
}

// ---- notifications-worker ----

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationItem {
    pub id: uuid::Uuid,
    pub channel: String,
    /// Alamat tujuan tersamar (nomor/token/endpoint tidak pernah utuh).
    pub to_address: String,
    pub order_id: Option<uuid::Uuid>,
    pub order_code: Option<String>,
    pub template: String,
    pub status: String,
    pub attempts: i32,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    pub created_at: String,
    pub sent_at: Option<String>,
    pub delivered_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationHealth {
    pub queue_depth: i64,
    pub failed_count: i64,
    pub wa_failure_ratio: f64,
    pub degraded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationRetried {
    pub id: uuid::Uuid,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TemplateVariable {
    pub name: String,
    pub example: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WaTemplate {
    pub name: String,
    pub language: String,
    pub category: String,
    pub body_preview: String,
    pub variables: Vec<TemplateVariable>,
    pub meta_status: String,
    pub is_active: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TemplateTestResult {
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ResolvedOrder {
    pub order_id: uuid::Uuid,
    pub short_code: String,
    pub status: String,
}

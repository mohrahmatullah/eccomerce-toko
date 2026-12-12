//! store-onboarding-kyc: wizard + draft, pengaturan toko penjual (radius, buka/tutup, jam, ongkir), heartbeat.
//! Token bukan penjual ditolak `403 FORBIDDEN_ROLE`; setiap query memfilter `owner_id` pemanggil (IDOR).

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthSeller, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use domain::store_rules::{fee_tiers_valid, hours_valid, parse_hhmm, radius_in_bounds, HourSlot};
use serde::Deserialize;
use serde_json::{json, Value};
use services::onboarding::{OnboardError, OnboardingInput};
use utoipa::ToSchema;
use uuid::Uuid;

pub(super) fn db_err(e: sqlx::Error) -> AppError {
    AppError::internal(e)
}

/// Pembeli atau aplikasi lain di rute penjual: `FORBIDDEN_ROLE`; tanpa kredensial tetap 401.
pub(super) fn seller(r: Result<AuthSeller, AppError>) -> Result<AuthSeller, AppError> {
    r.map_err(|e| {
        if e.kind == ErrorKind::AUDIENCE_MISMATCH {
            AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Anda tidak memiliki akses.")
        } else {
            e
        }
    })
}

pub(super) fn owner_id(a: &AuthSeller) -> Uuid {
    Uuid::parse_str(&a.0.sub).unwrap_or_default()
}

pub(super) async fn my_store(state: &AppState, owner: Uuid) -> Result<(Uuid, String), AppError> {
    sqlx::query_as::<_, (Uuid, String)>("SELECT id, status::text FROM stores WHERE owner_id = $1")
        .bind(owner)
        .fetch_optional(&state.pool)
        .await
        .map_err(db_err)?
        .ok_or_else(AppError::not_found)
}

pub(super) fn invalid(msg: &'static str, field: &str, issue: &str) -> AppError {
    AppError::validation(field, issue).with_message(msg)
}

fn map_onboard(e: OnboardError) -> AppError {
    match e {
        OnboardError::Validation(f, i, msg) => {
            let err = AppError::validation(f, i);
            match msg {
                Some(m) => err.with_message(m),
                None => err,
            }
        }
        OnboardError::AlreadyExists(m) => AppError::new(ErrorKind::ALREADY_EXISTS).with_message(m),
        OnboardError::OutOfServiceArea => AppError::new(ErrorKind::OUT_OF_SERVICE_AREA),
        OnboardError::LocationCooldown(days) => AppError::new(ErrorKind::LOCATION_CHANGE_COOLDOWN)
            .with_message(format!(
                "Lokasi toko hanya dapat diubah sekali dalam {days} hari."
            )),
        OnboardError::Internal(m) => AppError::internal(m),
    }
}

// ---------- draft ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DraftBody {
    pub step: i16,
    pub data: Value,
}

impl Validate for DraftBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if !(1..=4).contains(&self.step) {
            return vec![("step", "OUT_OF_RANGE")];
        }
        let Some(obj) = self.data.as_object() else {
            return vec![("data", "MUST_BE_OBJECT")];
        };
        // Draft tidak boleh menyimpan rahasia polos (NIK, password).
        if obj
            .keys()
            .any(|k| matches!(k.as_str(), "ktp_nik" | "nik" | "password"))
        {
            return vec![("data", "SENSITIVE_FIELD")];
        }
        if self.data.to_string().len() > 16 * 1024 {
            return vec![("data", "TOO_LARGE")];
        }
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/seller/store/onboarding/draft", tag = "store", request_body = DraftBody,
    responses((status = 204, description = "Draft tersimpan"), (status = 400, body = dto::ApiError), (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn put_draft(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<DraftBody>, AppError>,
) -> Result<StatusCode, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    sqlx::query(
        "INSERT INTO store_onboarding_drafts (owner_id, step, data) VALUES ($1, $2, $3) \
         ON CONFLICT (owner_id) DO UPDATE SET step = EXCLUDED.step, data = EXCLUDED.data, updated_at = now()",
    )
    .bind(owner_id(&auth))
    .bind(b.step)
    .bind(&b.data)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get, path = "/api/v1/seller/store/onboarding/draft", tag = "store",
    responses((status = 200, description = "Draft terakhir atau null"), (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn get_draft(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let row: Option<(i16, Value)> =
        sqlx::query_as("SELECT step, data FROM store_onboarding_drafts WHERE owner_id = $1")
            .bind(owner_id(&auth))
            .fetch_optional(&state.pool)
            .await
            .map_err(db_err)?;
    Ok(ok(
        row.map(|(step, data)| json!({ "step": step, "data": data }))
    ))
}

// ---------- onboarding ----------

#[utoipa::path(
    post, path = "/api/v1/seller/store/onboarding", tag = "store",
    request_body(content = String, description = "name, description?, address_text, location{lat,lng,accuracy_m,captured_at,is_mock} (fix GPS, header X-Integrity-Token), radius_m, ktp_nik, media{ktp,selfie_ktp,store_front}, accept_partner_terms"),
    responses((status = 201, description = "Toko PENDING_REVIEW"), (status = 400, body = dto::ApiError), (status = 403, description = "FORBIDDEN_ROLE / MOCK_LOCATION_DETECTED / INTEGRITY_FAILED", body = dto::ApiError),
              (status = 409, description = "ALREADY_EXISTS (KTP/toko)", body = dto::ApiError), (status = 422, description = "OUT_OF_SERVICE_AREA", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn onboarding(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let invalid_body = || AppError::validation("body", "INVALID_BODY");
    let mut doc: Value = serde_json::from_slice(&body).map_err(|_| invalid_body())?;
    // Titik toko wajib fix GPS asli dan lolos integritas (SEC-14); sub-objek `location` memuat fix.
    let fix = doc
        .get("location")
        .filter(|l| l.is_object())
        .ok_or_else(|| AppError::validation("location", "REQUIRED"))?;
    let fix_bytes = serde_json::to_vec(fix).map_err(|_| invalid_body())?;
    super::location::run_check_hashed(&state, &auth.0, &headers, &fix_bytes, &body).await?;
    let (lat, lng) = (fix["lat"].clone(), fix["lng"].clone());
    doc["location"] = json!({ "lat": lat, "lng": lng });
    let input: OnboardingInput = serde_json::from_value(doc).map_err(|_| invalid_body())?;
    let id = state
        .onboarding
        .submit(owner_id(&auth), &input)
        .await
        .map_err(map_onboard)?;
    Ok((
        StatusCode::CREATED,
        ok(json!({ "store_id": id, "status": "PENDING_REVIEW" })),
    ))
}

// ---------- radius ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RadiusBody {
    pub radius_m: i64,
}
impl Validate for RadiusBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/seller/store/radius", tag = "store", request_body = RadiusBody,
    responses((status = 200, description = "Radius tersimpan"), (status = 400, description = "Radius harus antara batas minimum dan maksimum.", body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn put_radius(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<RadiusBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    let (min, max) = state
        .onboarding
        .radius_bounds()
        .await
        .map_err(map_onboard)?;
    if !radius_in_bounds(b.radius_m, min, max) {
        return Err(invalid(
            "Radius harus antara batas minimum dan maksimum.",
            "radius_m",
            "OUT_OF_BOUNDS",
        ));
    }
    sqlx::query("UPDATE stores SET delivery_radius_m = $2 WHERE id = $1")
        .bind(store)
        .bind(b.radius_m as i32)
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    invalidate(&state, store).await;
    Ok(ok(json!({ "radius_m": b.radius_m })))
}

// ---------- lokasi ----------

#[utoipa::path(
    put, path = "/api/v1/seller/store/location", tag = "store", request_body = super::location::LocationCheckBody,
    responses(
        (status = 200, description = "Menunggu persetujuan; lokasi lama tetap dipakai discovery"),
        (status = 403, description = "MOCK_LOCATION_DETECTED / INTEGRITY_FAILED / FORBIDDEN_ROLE", body = dto::ApiError),
        (status = 409, description = "LOCATION_CHANGE_COOLDOWN", body = dto::ApiError),
        (status = 422, description = "OUT_OF_SERVICE_AREA", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn put_location(
    State(state): State<AppState>,
    guard: super::location::SellerGpsGuard,
) -> Result<impl IntoResponse, AppError> {
    // Titik toko harus fix GPS asli (bukan mock) dan lolos integritas perangkat (SEC-14).
    let g = guard.0;
    let owner = Uuid::parse_str(&g.claims.sub).unwrap_or_default();
    let id = state
        .onboarding
        .request_location_change(
            owner,
            &services::onboarding::Point {
                lat: g.lat,
                lng: g.lng,
            },
        )
        .await
        .map_err(map_onboard)?;
    invalidate(&state, id).await;
    Ok(ok(json!({ "status": "PENDING_APPROVAL" })))
}

// ---------- status toko ----------

#[utoipa::path(
    get, path = "/api/v1/seller/store", tag = "store",
    responses((status = 200, description = "Status toko: buka efektif, jeda, badge offline"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn get_store(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
) -> Result<impl IntoResponse, AppError> {
    use sqlx::Row;
    let auth = seller(auth)?;
    let row = sqlx::query(
        "SELECT id, name, status::text AS status, status_reason, delivery_radius_m, is_open_manual, closed_until, \
                last_seen_at, timezone, pending_location IS NOT NULL AS location_pending, \
                auto_closed_at IS NOT NULL AS auto_closed, \
                ST_Y(location::geometry) AS lat, ST_X(location::geometry) AS lng \
         FROM stores WHERE owner_id = $1",
    )
    .bind(owner_id(&auth))
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let id: Uuid = row.get("id");
    let hours: Vec<(i16, chrono::NaiveTime, chrono::NaiveTime)> = sqlx::query_as(
        "SELECT weekday, open_time, close_time FROM store_hours WHERE store_id = $1 ORDER BY weekday, open_time",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let slots: Vec<HourSlot> = hours
        .iter()
        .map(|(d, o, c)| {
            use chrono::Timelike;
            HourSlot {
                weekday: *d as u8,
                open: (o.hour() * 60 + o.minute()) as u16,
                close: (c.hour() * 60 + c.minute()) as u16,
            }
        })
        .collect();
    let now = Utc::now();
    let manual: bool = row.get("is_open_manual");
    let until: Option<DateTime<Utc>> = row.get("closed_until");
    let tz: String = row.get("timezone");
    let last_seen: Option<DateTime<Utc>> = row.get("last_seen_at");
    let after = state
        .onboarding
        .setting_i64("seller_offline_after_min")
        .await
        .map_err(map_onboard)?;
    Ok(ok(json!({
        "id": id,
        "name": row.get::<String, _>("name"),
        "status": row.get::<String, _>("status"),
        "status_reason": row.get::<Option<String>, _>("status_reason"),
        "delivery_radius_m": row.get::<i32, _>("delivery_radius_m"),
        "open_manual": manual,
        "closed_until": until,
        "open_effective": domain::store_hours::effective_open(manual, until, &slots, &tz, now),
        "offline": domain::store_hours::is_offline(last_seen, after, now),
        "location_pending": row.get::<bool, _>("location_pending"),
        "auto_closed": row.get::<bool, _>("auto_closed"),
        // titik toko milik penjual sendiri (pin di peta; mobile-maps C08)
        "location": json!({ "lat": row.get::<f64, _>("lat"), "lng": row.get::<f64, _>("lng") }),
    })))
}

// ---------- nomor staf notifikasi ----------

/// Batas nomor staf per toko (FRD SEL-STO-05).
const MAX_STAFF: i64 = 2;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StaffOtpBody {
    pub phone: String,
}
impl Validate for StaffOtpBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        match services::auth::normalize_phone(&self.phone) {
            Some(p) => {
                self.phone = p;
                vec![]
            }
            None => vec![("phone", "INVALID_PHONE")],
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StaffAddBody {
    pub phone: String,
    pub otp_code: String,
}
impl Validate for StaffAddBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut out = vec![];
        match services::auth::normalize_phone(&self.phone) {
            Some(p) => self.phone = p,
            None => out.push(("phone", "INVALID_PHONE")),
        }
        if self.otp_code.len() != 6 || !self.otp_code.bytes().all(|b| b.is_ascii_digit()) {
            out.push(("otp_code", "INVALID_FORMAT"));
        }
        out
    }
}

async fn staff_count(state: &AppState, store: Uuid) -> Result<i64, AppError> {
    sqlx::query_scalar("SELECT count(*) FROM store_notify_phones WHERE store_id = $1")
        .bind(store)
        .fetch_one(&state.pool)
        .await
        .map_err(db_err)
}

fn staff_full() -> AppError {
    invalid("Maksimal 2 nomor staf.", "phone", "MAX_2")
}

#[utoipa::path(
    post, path = "/api/v1/seller/store/staff/otp", tag = "store", request_body = StaffOtpBody,
    responses((status = 200, description = "OTP ADD_STAFF_PHONE dikirim ke nomor staf"), (status = 400, body = dto::ApiError), (status = 429, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn staff_otp(
    State(state): State<AppState>,
    meta: crate::extract::ClientMeta,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<StaffOtpBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let owner = owner_id(&auth);
    let (store, _) = my_store(&state, owner).await?;
    if staff_count(&state, store).await? >= MAX_STAFF {
        return Err(staff_full());
    }
    let issued = state
        .otp
        .request(
            &b.phone,
            "SELLER",
            services::otp::OtpPurpose::AddStaffPhone,
            &meta.ip,
            &owner.to_string(),
            true,
        )
        .await?;
    Ok(ok(json!({
        "expires_in": issued.expires_in_secs,
        "resend_after": issued.resend_after_secs,
    })))
}

#[utoipa::path(
    post, path = "/api/v1/seller/store/staff", tag = "store", request_body = StaffAddBody,
    responses((status = 201, description = "Nomor staf ditambahkan"), (status = 400, description = "MAX_2 atau format", body = dto::ApiError), (status = 422, description = "OTP_INVALID", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn staff_add(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<StaffAddBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    if staff_count(&state, store).await? >= MAX_STAFF {
        return Err(staff_full());
    }
    state
        .otp
        .verify(
            &b.phone,
            services::otp::OtpPurpose::AddStaffPhone,
            &b.otp_code,
        )
        .await?;
    // Batas dijaga di transaksi dengan kunci baris toko (dua permintaan bersamaan tidak melewati 2).
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    sqlx::query("SELECT 1 FROM stores WHERE id = $1 FOR UPDATE")
        .bind(store)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM store_notify_phones WHERE store_id = $1")
        .bind(store)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
    if n >= MAX_STAFF {
        return Err(staff_full());
    }
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO store_notify_phones (store_id, phone_e164) VALUES ($1, $2) \
         ON CONFLICT (store_id, phone_e164) DO NOTHING RETURNING id",
    )
    .bind(store)
    .bind(&b.phone)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let id = id.ok_or_else(|| AppError::new(ErrorKind::ALREADY_EXISTS))?;
    tx.commit().await.map_err(db_err)?;
    Ok((
        StatusCode::CREATED,
        ok(json!({ "id": id, "phone": b.phone })),
    ))
}

#[utoipa::path(
    get, path = "/api/v1/seller/store/staff", tag = "store",
    responses((status = 200, description = "Nomor staf toko ini")),
    security(("bearer" = []))
)]
pub async fn staff_list(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, phone_e164 FROM store_notify_phones WHERE store_id = $1 ORDER BY verified_at, id",
    )
    .bind(store)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(json!({
        "staff": rows.into_iter().map(|(id, phone)| json!({"id": id, "phone": phone})).collect::<Vec<Value>>(),
        "max": MAX_STAFF,
    })))
}

#[utoipa::path(
    delete, path = "/api/v1/seller/store/staff/{id}", tag = "store",
    params(("id" = Uuid, Path, description = "ID nomor staf")),
    responses((status = 200, description = "Dihapus"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn staff_delete(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    // Filter store_id pemanggil: nomor toko lain = 404 (IDOR).
    let res = sqlx::query("DELETE FROM store_notify_phones WHERE id = $1 AND store_id = $2")
        .bind(id)
        .bind(store)
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    Ok(ok(json!({ "id": id })))
}

// ---------- buka/tutup ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenBody {
    pub open: bool,
    pub closed_until: Option<DateTime<Utc>>,
}
impl Validate for OpenBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if self.open && self.closed_until.is_some() {
            return vec![("closed_until", "ONLY_WHEN_CLOSED")];
        }
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/seller/store/open", tag = "store", request_body = OpenBody,
    responses((status = 200, description = "Status buka tersimpan"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn put_open(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<OpenBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    sqlx::query(
        "UPDATE stores SET is_open_manual = $2, closed_until = $3, \
                consecutive_missed_orders = CASE WHEN $2 THEN 0 ELSE consecutive_missed_orders END, \
                auto_closed_at = CASE WHEN $2 THEN NULL ELSE auto_closed_at END \
         WHERE id = $1",
    )
        .bind(store)
        .bind(b.open)
        .bind(b.closed_until)
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    invalidate(&state, store).await;
    Ok(ok(
        json!({ "open": b.open, "closed_until": b.closed_until }),
    ))
}

// ---------- jam ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HourItem {
    pub weekday: u8,
    pub open_time: String,
    pub close_time: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HoursBody {
    pub hours: Vec<HourItem>,
}
impl Validate for HoursBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/seller/store/hours", tag = "store", request_body = HoursBody,
    responses((status = 200, description = "Jam tersimpan (menggantikan seluruh jam)"), (status = 400, description = "Jam operasional tidak boleh tumpang tindih.", body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn put_hours(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<HoursBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    let bad = || {
        invalid(
            "Jam operasional tidak boleh tumpang tindih.",
            "hours",
            "INVALID_OR_OVERLAP",
        )
    };
    if b.hours.len() > 28 {
        return Err(bad());
    }
    let mut slots = vec![];
    for h in &b.hours {
        let (Some(o), Some(c)) = (parse_hhmm(&h.open_time), parse_hhmm(&h.close_time)) else {
            return Err(bad());
        };
        slots.push(HourSlot {
            weekday: h.weekday,
            open: o,
            close: c,
        });
    }
    if !hours_valid(&slots) {
        return Err(bad());
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    sqlx::query("DELETE FROM store_hours WHERE store_id = $1")
        .bind(store)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    for h in &b.hours {
        sqlx::query(
            "INSERT INTO store_hours (store_id, weekday, open_time, close_time) VALUES ($1, $2, $3::time, $4::time)",
        )
        .bind(store)
        .bind(h.weekday as i16)
        .bind(&h.open_time)
        .bind(&h.close_time)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    tx.commit().await.map_err(db_err)?;
    invalidate(&state, store).await;
    Ok(ok(json!({ "count": b.hours.len() })))
}

// ---------- ongkir ----------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FeeBody {
    pub fee_mode: String,
    pub fee_flat: Option<i64>,
    pub fee_tiers: Option<Value>,
    pub min_order_amount: Option<i64>,
    pub est_prep_minutes: Option<i32>,
}
impl Validate for FeeBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/seller/store/delivery-fee", tag = "store", request_body = FeeBody,
    responses((status = 200, description = "Tarif tersimpan"), (status = 400, description = "Tarif ongkir bertingkat tidak valid.", body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn put_fee(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<FeeBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    let bad_tier = || {
        invalid(
            "Tarif ongkir bertingkat tidak valid.",
            "fee_tiers",
            "INVALID",
        )
    };
    let (flat, tiers) = match b.fee_mode.as_str() {
        "FREE" => (0, None),
        "FLAT" => match b.fee_flat {
            Some(f) if f >= 0 => (f, None),
            _ => return Err(invalid("Tarif ongkir tidak valid.", "fee_flat", "INVALID")),
        },
        "TIERED" => match &b.fee_tiers {
            Some(t) if fee_tiers_valid(t) => (0, Some(t.clone())),
            _ => return Err(bad_tier()),
        },
        _ => return Err(AppError::validation("fee_mode", "INVALID")),
    };
    if b.min_order_amount.is_some_and(|m| m < 0) {
        return Err(AppError::validation("min_order_amount", "INVALID"));
    }
    if b.est_prep_minutes.is_some_and(|m| !(1..=240).contains(&m)) {
        return Err(AppError::validation("est_prep_minutes", "OUT_OF_RANGE"));
    }
    sqlx::query(
        "UPDATE stores SET fee_mode = $2::delivery_fee_mode, fee_flat = $3, fee_tiers = $4, \
                min_order_amount = COALESCE($5, min_order_amount), est_prep_minutes = COALESCE($6, est_prep_minutes) \
         WHERE id = $1",
    )
    .bind(store)
    .bind(&b.fee_mode)
    .bind(flat)
    .bind(tiers)
    .bind(b.min_order_amount)
    .bind(b.est_prep_minutes)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    invalidate(&state, store).await;
    Ok(ok(json!({ "fee_mode": b.fee_mode })))
}

// ---------- heartbeat ----------

#[utoipa::path(
    post, path = "/api/v1/seller/heartbeat", tag = "store",
    responses((status = 204, description = "Heartbeat tercatat"), (status = 403, body = dto::ApiError), (status = 404, description = "Belum punya toko", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn heartbeat(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
) -> Result<StatusCode, AppError> {
    let auth = seller(auth)?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    // Redis dulu; DB hanya bila catatan lebih tua dari 5 menit (hemat tulis).
    if let Some(r) = &state.redis {
        let _ = r
            .set(&cache::keys::seller_seen(&store.to_string()), "1")
            .await;
    }
    sqlx::query(
        "UPDATE stores SET last_seen_at = now() \
         WHERE id = $1 AND (last_seen_at IS NULL OR last_seen_at < now() - interval '5 minutes')",
    )
    .bind(store)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Invalidasi cache kartu dan status buka toko; kegagalan Redis tidak membatalkan perubahan (DB sumber kebenaran).
pub async fn invalidate(state: &AppState, store: Uuid) {
    if let Some(r) = &state.redis {
        let id = store.to_string();
        let _ = r.del(&cache::keys::store_card(&id)).await;
        let _ = r.del(&cache::keys::store_open(&id)).await;
    }
}

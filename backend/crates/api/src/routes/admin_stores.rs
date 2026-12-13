//! store-onboarding-kyc: tinjauan toko oleh admin. Mutasi butuh `ManageStores` (OPS_ADMIN, SUPER_ADMIN);
//! detail hanya menampilkan 4 digit terakhir KTP. Setiap keputusan menulis `admin_audit_logs` dan outbox WA
//! dalam satu transaksi.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthAdmin, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use db::outbox::{enqueue, Channel, NewOutbox};
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

fn db_err(e: sqlx::Error) -> AppError {
    AppError::internal(e)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DecisionBody {
    pub reason: Option<String>,
}

impl Validate for DecisionBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        self.reason = self
            .reason
            .take()
            .map(|r| crate::extract::sanitize_text(&r))
            .filter(|r| !r.is_empty());
        if self
            .reason
            .as_ref()
            .is_some_and(|r| r.chars().count() > 500)
        {
            return vec![("reason", "MAX_500")];
        }
        vec![]
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct ListQuery {
    /// PENDING_REVIEW, ACTIVE, REJECTED, SUSPENDED; kosong = semua.
    pub status: Option<String>,
}

#[utoipa::path(
    get, path = "/api/v1/admin/stores", tag = "store", params(ListQuery),
    responses((status = 200, description = "Daftar toko (maks 100, terbaru dulu); KTP tidak disertakan"), (status = 400, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn list(
    State(state): State<AppState>,
    _auth: AuthAdmin,
    Query(q): Query<ListQuery>,
) -> Result<impl IntoResponse, AppError> {
    if let Some(st) = &q.status {
        if !["PENDING_REVIEW", "ACTIVE", "REJECTED", "SUSPENDED"].contains(&st.as_str()) {
            return Err(AppError::validation("status", "INVALID"));
        }
    }
    let rows: Vec<(Uuid, String, String, chrono::DateTime<chrono::Utc>, bool)> = sqlx::query_as(
        "SELECT id, name, status::text, created_at, pending_location IS NOT NULL FROM stores \
         WHERE ($1::text IS NULL OR status::text = $1) ORDER BY created_at DESC, id LIMIT 100",
    )
    .bind(q.status)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(rows
        .into_iter()
        .map(|(id, name, status, created_at, loc)| {
            json!({"id": id, "name": name, "status": status, "created_at": created_at, "location_pending": loc})
        })
        .collect::<Vec<Value>>()))
}

#[utoipa::path(
    get, path = "/api/v1/admin/stores/{id}", tag = "store",
    params(("id" = Uuid, Path, description = "ID toko")),
    responses((status = 200, description = "Detail toko; KTP hanya 4 digit terakhir. `ktp_last4` dan `documents` hanya untuk peran ManageStores (OPS, SUPER); peran lain mendapat null dan daftar kosong"), (status = 404, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn detail(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    use sqlx::Row;
    let row = sqlx::query(
        "SELECT id, name, status::text AS status, status_reason, ktp_last4, delivery_radius_m FROM stores WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let sid: Uuid = row.get("id");
    let name: String = row.get("name");
    let status: String = row.get("status");
    let reason: Option<String> = row.get("status_reason");
    let last4: Option<String> = row.get("ktp_last4");
    let radius: i32 = row.get("delivery_radius_m");
    // Data KYC (4 digit NIK, daftar dokumen) hanya untuk yang boleh memutuskan toko (FRD §6.7 OPS+);
    // SUPPORT_VIEWER dan DISPUTE_MEDIATOR tetap melihat nama/status/radius.
    let kyc_visible = auth.0.can(Permission::ManageStores);
    let docs: Vec<(String, Uuid)> = if kyc_visible {
        sqlx::query_as(
            "SELECT doc_type, media_id FROM store_documents WHERE store_id = $1 ORDER BY doc_type",
        )
        .bind(id)
        .fetch_all(&state.pool)
        .await
        .map_err(db_err)?
    } else {
        Vec::new()
    };
    let last4 = if kyc_visible { last4 } else { None };
    Ok(ok(json!({
        "id": sid, "name": name, "status": status, "status_reason": reason,
        "ktp_last4": last4, "delivery_radius_m": radius,
        "documents": docs.into_iter().map(|(t, m)| json!({"doc_type": t, "media_id": m})).collect::<Vec<Value>>(),
    })))
}

#[utoipa::path(
    get, path = "/api/v1/admin/stores/{id}/documents/{doc_type}/url", tag = "store",
    params(
        ("id" = Uuid, Path, description = "ID toko"),
        ("doc_type" = String, Path, description = "KTP, SELFIE_KTP, atau STORE_FRONT")
    ),
    responses(
        (status = 200, description = "URL baca berumur <= 60 detik; akses tercatat di audit"),
        (status = 403, body = dto::ApiError),
        (status = 404, body = dto::ApiError)
    ),
    security(("cookie" = []))
)]
pub async fn document_url(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path((id, doc_type)): Path<(Uuid, String)>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageStores)?;
    let media_id: Uuid = sqlx::query_scalar(
        "SELECT media_id FROM store_documents WHERE store_id = $1 AND doc_type = $2 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(id)
    .bind(&doc_type)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let svc = state
        .media
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    let (url, expires_in) = svc
        .signed_url_for_review(media_id)
        .await
        .map_err(|_| AppError::not_found())?;
    // Audit akses dokumen sensitif; gagal menulis audit = tidak memberi URL (fail closed).
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, 'STORE_KYC_VIEW', 'STORE', $2, NULL, $3, NULL)",
    )
    .bind(auth.0.user_id)
    .bind(id.to_string())
    .bind(json!({ "doc_type": doc_type, "media_id": media_id }))
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(json!({ "url": url, "expires_in": expires_in })))
}

async fn decide_location(
    state: &AppState,
    auth: &AuthAdmin,
    id: Uuid,
    approve: bool,
    reason: Option<String>,
) -> Result<Value, AppError> {
    auth.require(Permission::ManageStores)?;
    if !approve && reason.is_none() {
        return Err(AppError::validation("reason", "REQUIRED").with_message("Alasan wajib diisi."));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let found: Option<(bool,)> =
        sqlx::query_as("SELECT pending_location IS NOT NULL FROM stores WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?;
    match found {
        None => return Err(AppError::not_found()),
        Some((false,)) => return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION)),
        Some(_) => {}
    }
    let sql = if approve {
        "UPDATE stores SET location = pending_location, pending_location = NULL, location_changed_at = now() WHERE id = $1"
    } else {
        "UPDATE stores SET pending_location = NULL, location_requested_at = NULL WHERE id = $1"
    };
    sqlx::query(sql)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, $2, 'STORE', $3, NULL, NULL, $4)",
    )
    .bind(auth.0.user_id)
    .bind(if approve { "STORE_LOCATION_APPROVE" } else { "STORE_LOCATION_REJECT" })
    .bind(id.to_string())
    .bind(&reason)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    super::seller_store::invalidate(state, id).await;
    Ok(json!({ "id": id, "location": if approve { "APPROVED" } else { "REJECTED" } }))
}

#[utoipa::path(
    post, path = "/api/v1/admin/stores/{id}/location/approve", tag = "store",
    params(("id" = Uuid, Path, description = "ID toko")), request_body = DecisionBody,
    responses((status = 200, description = "Lokasi berganti"), (status = 409, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn approve_location(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    ValidatedJson(b): ValidatedJson<DecisionBody>,
) -> Result<impl IntoResponse, AppError> {
    Ok(ok(decide_location(&state, &auth, id, true, b.reason).await?))
}

#[utoipa::path(
    post, path = "/api/v1/admin/stores/{id}/location/reject", tag = "store",
    params(("id" = Uuid, Path, description = "ID toko")), request_body = DecisionBody,
    responses((status = 200, description = "Permintaan ditolak"), (status = 409, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn reject_location(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    ValidatedJson(b): ValidatedJson<DecisionBody>,
) -> Result<impl IntoResponse, AppError> {
    Ok(ok(
        decide_location(&state, &auth, id, false, b.reason).await?
    ))
}

/// Keputusan toko: transisi `from` -> `to`, nama aksi audit, dan template WA (bila ada).
struct Decision {
    from: &'static str,
    to: &'static str,
    action: &'static str,
    notify: Option<&'static str>,
}

/// Pindah status dari `from` ke `to` secara atomik (`UPDATE ... WHERE status = from`), tulis audit dan outbox.
async fn decide(
    state: &AppState,
    auth: &AuthAdmin,
    id: Uuid,
    d: Decision,
    reason: Option<String>,
) -> Result<Value, AppError> {
    let Decision {
        from,
        to,
        action,
        notify,
    } = d;
    auth.require(Permission::ManageStores)?;
    if matches!(to, "REJECTED" | "SUSPENDED") && reason.is_none() {
        return Err(AppError::validation("reason", "REQUIRED").with_message("Alasan wajib diisi."));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let exists: Option<(String, Uuid, String)> = sqlx::query_as(
        "SELECT s.name, s.owner_id, u.phone_e164 FROM stores s JOIN users u ON u.id = s.owner_id WHERE s.id = $1 FOR UPDATE OF s",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let (name, owner, phone) = exists.ok_or_else(AppError::not_found)?;
    let res = sqlx::query(
        "UPDATE stores SET status = $3::store_status, status_reason = $4, \
                approved_by = CASE WHEN $3 = 'ACTIVE' THEN $5 ELSE approved_by END, \
                approved_at = CASE WHEN $3 = 'ACTIVE' THEN now() ELSE approved_at END \
         WHERE id = $1 AND status = $2::store_status",
    )
    .bind(id)
    .bind(from)
    .bind(to)
    .bind(&reason)
    .bind(auth.0.user_id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, $2, 'STORE', $3, $4, $5, $6)",
    )
    .bind(auth.0.user_id)
    .bind(action)
    .bind(id.to_string())
    .bind(json!({ "status": from }))
    .bind(json!({ "status": to }))
    .bind(&reason)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if let Some(template) = notify {
        let params = match template {
            "toko_disetujui" => json!({ "nama_toko": name }),
            _ => json!({ "nama_toko": name, "alasan": reason.clone().unwrap_or_default() }),
        };
        enqueue(
            &mut tx,
            &NewOutbox {
                channel: Channel::Whatsapp,
                to_user_id: Some(owner),
                to_address: phone,
                order_id: None,
                template: template.into(),
                params,
            },
        )
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;
    }
    tx.commit().await.map_err(db_err)?;
    super::seller_store::invalidate(state, id).await;
    Ok(json!({ "id": id, "status": to }))
}

macro_rules! decision_route {
    ($name:ident, $path:literal, $from:literal, $to:literal, $action:literal, $notify:expr, $doc:literal) => {
        #[utoipa::path(
            post, path = $path, tag = "store", request_body = DecisionBody,
            params(("id" = Uuid, Path, description = "ID toko")),
            responses((status = 200, description = $doc), (status = 400, description = "Alasan wajib diisi.", body = dto::ApiError),
                      (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError), (status = 409, description = "INVALID_STATE_TRANSITION", body = dto::ApiError)),
            security(("cookie" = []))
        )]
        pub async fn $name(
            State(state): State<AppState>,
            auth: AuthAdmin,
            Path(id): Path<Uuid>,
            ValidatedJson(b): ValidatedJson<DecisionBody>,
        ) -> Result<impl IntoResponse, AppError> {
            Ok(ok(decide(
                &state,
                &auth,
                id,
                Decision { from: $from, to: $to, action: $action, notify: $notify },
                b.reason,
            )
            .await?))
        }
    };
}

decision_route!(
    approve,
    "/api/v1/admin/stores/{id}/approve",
    "PENDING_REVIEW",
    "ACTIVE",
    "STORE_APPROVE",
    Some("toko_disetujui"),
    "Toko aktif"
);
decision_route!(
    reject,
    "/api/v1/admin/stores/{id}/reject",
    "PENDING_REVIEW",
    "REJECTED",
    "STORE_REJECT",
    Some("toko_ditolak"),
    "Toko ditolak"
);
decision_route!(
    suspend,
    "/api/v1/admin/stores/{id}/suspend",
    "ACTIVE",
    "SUSPENDED",
    "STORE_SUSPEND",
    None,
    "Toko ditangguhkan"
);
decision_route!(
    activate,
    "/api/v1/admin/stores/{id}/activate",
    "SUSPENDED",
    "ACTIVE",
    "STORE_ACTIVATE",
    None,
    "Toko diaktifkan kembali"
);

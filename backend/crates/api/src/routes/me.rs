//! `GET /me` (FRD §6.3): profil sendiri untuk role BUYER/SELLER mana pun.

use super::ok;
use crate::error::AppError;
use crate::extract::Authenticated;
use crate::state::AppState;
use axum::extract::State;
use axum::response::IntoResponse;
use dto::{AuthUser, Envelope};

#[utoipa::path(
    get, path = "/api/v1/me", tag = "me",
    responses(
        (status = 200, description = "Profil sendiri", body = Envelope<AuthUser>),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn me(
    State(state): State<AppState>,
    auth: Authenticated,
) -> Result<impl IntoResponse, AppError> {
    let u = state.auth.me(auth.user_id()).await?;
    Ok(ok(AuthUser {
        id: u.id,
        role: u.role.into(),
        full_name: u.full_name,
        phone_e164: u.phone_e164,
        status: u.status.into(),
    }))
}

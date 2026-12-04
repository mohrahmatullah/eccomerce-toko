pub mod auth_admin;
pub mod auth_buyer;
pub mod auth_common;
pub mod auth_seller;
pub mod me;
pub mod ops;
pub mod public;
pub mod testing;

use crate::error::{current_request_id, AppError};
use axum::Json;
use dto::{Envelope, Meta};
use serde::Serialize;

/// Bungkus sukses `{data, meta}`.
pub fn ok<T: Serialize>(data: T) -> Json<Envelope<T>> {
    ok_page(data, None)
}

pub fn ok_page<T: Serialize>(data: T, next_cursor: Option<String>) -> Json<Envelope<T>> {
    Json(Envelope {
        data,
        meta: Meta {
            request_id: current_request_id(),
            next_cursor,
        },
    })
}

/// Rute grup terproteksi (`/buyer`, `/seller`, `/admin`) tanpa extractor autentikasi: selalu 401
/// sampai change `auth-rbac-isolation` memasang extractor sebenarnya (FRD §6.1, SEC-36).
pub async fn unauthenticated() -> AppError {
    AppError::unauthenticated()
}

pub async fn not_found() -> AppError {
    AppError::not_found()
}

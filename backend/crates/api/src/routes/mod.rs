pub mod admin_admins;
pub mod admin_announcements;
pub mod admin_audit;
pub mod admin_categories;
pub mod admin_common;
pub mod admin_dashboard;
pub mod admin_disputes;
pub mod admin_orders;
pub mod admin_reports;
pub mod admin_reviews;
pub mod admin_settings;
pub mod admin_stores;
pub mod admin_users;
pub mod auth_admin;
pub mod auth_buyer;
pub mod auth_common;
pub mod auth_seller;
pub mod buyer_cart;
pub mod buyer_checkout;
pub mod buyer_discover;
pub mod buyer_disputes;
pub mod buyer_orders;
pub mod buyer_profile;
pub mod dispute_common;
pub mod fraud;
pub mod location;
pub mod me;
pub mod me_privacy;
pub mod media;
pub mod notifications;
pub mod ops;
pub mod order_common;
pub mod public;
pub mod seller_disputes;
pub mod seller_orders;
pub mod seller_products;
pub mod seller_store;
pub mod seller_workspace;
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

/// Rute grup terproteksi yang belum punya handler bisnis. Extractor tetap dipasang sehingga kredensial
/// diperiksa lebih dulu: tanpa kredensial 401, aplikasi lain 403 `AUDIENCE_MISMATCH`, cocok -> 404.
pub async fn buyer_group(_: crate::extract::AuthBuyer) -> AppError {
    AppError::not_found()
}

pub async fn seller_group(_: crate::extract::AuthSeller) -> AppError {
    AppError::not_found()
}

pub async fn admin_group(_: crate::extract::AuthAdmin) -> AppError {
    AppError::not_found()
}

pub async fn not_found() -> AppError {
    AppError::not_found()
}

//! Perakitan router dan urutan middleware (luar -> dalam):
//! request_id -> header keamanan -> metrik -> CORS -> timeout -> 413 -> batas body -> rate limit IP
//! -> pemeliharaan -> versi minimum -> rute.

use crate::config::Config;
use crate::middleware::{app_version, maintenance, misc, request_id};
use crate::routes::{
    self, auth_admin, auth_buyer, auth_seller, me, media, notifications, ops, public, testing,
};
use crate::state::AppState;
use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{any, get, post, put};
use axum::Router;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;

fn cors(config: &Config) -> CorsLayer {
    let origins: Vec<HeaderValue> = config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("idempotency-key"),
            HeaderName::from_static("x-app-id"),
            HeaderName::from_static("x-app-version"),
            HeaderName::from_static("x-device-id"),
            HeaderName::from_static("x-request-id"),
            HeaderName::from_static("x-csrf-token"),
        ])
        .expose_headers([
            HeaderName::from_static("x-request-id"),
            HeaderName::from_static("retry-after"),
            HeaderName::from_static("idempotent-replay"),
        ])
        .allow_credentials(true)
}

pub fn router(state: AppState) -> Router {
    let mut v1 = Router::new()
        .route("/public/config", get(public::config))
        .route("/public/stats", get(public::stats))
        .route("/public/categories", get(public::categories))
        .route("/auth/buyer/otp/request", post(auth_buyer::otp_request))
        .route("/auth/buyer/register", post(auth_buyer::register))
        .route("/auth/buyer/login", post(auth_buyer::login))
        .route("/auth/buyer/refresh", post(auth_buyer::refresh))
        .route("/auth/buyer/logout", post(auth_buyer::logout))
        .route(
            "/auth/buyer/password/reset",
            post(auth_buyer::reset_password),
        )
        .route("/auth/seller/otp/request", post(auth_seller::otp_request))
        .route("/auth/seller/register", post(auth_seller::register))
        .route("/auth/seller/login", post(auth_seller::login))
        .route("/auth/seller/refresh", post(auth_seller::refresh))
        .route("/auth/seller/logout", post(auth_seller::logout))
        .route(
            "/auth/seller/password/reset",
            post(auth_seller::reset_password),
        )
        .route("/auth/admin/login", post(auth_admin::login))
        .route("/auth/admin/mfa/verify", post(auth_admin::mfa_verify))
        .route("/auth/admin/logout", post(auth_admin::logout))
        .route("/auth/admin/reauth", post(auth_admin::reauth))
        .route(
            "/admin/dashboard/summary",
            get(routes::admin_dashboard::summary),
        )
        .route("/admin/buyers", get(routes::admin_users::list))
        .route("/admin/buyers/{id}", get(routes::admin_users::detail))
        .route(
            "/admin/users/{id}/suspend",
            post(routes::admin_users::suspend),
        )
        .route(
            "/admin/users/{id}/activate",
            post(routes::admin_users::activate),
        )
        .route(
            "/admin/users/{id}/devices/{device_id}/block",
            post(routes::admin_users::block_device),
        )
        .route(
            "/admin/admins",
            get(routes::admin_admins::list).post(routes::admin_admins::create),
        )
        .route("/admin/admins/{id}", put(routes::admin_admins::update))
        .route(
            "/admin/admins/{id}/deactivate",
            post(routes::admin_admins::deactivate),
        )
        .route(
            "/admin/admins/{id}/reset-2fa",
            post(routes::admin_admins::reset_2fa),
        )
        .route("/admin/audit-logs", get(routes::admin_audit::list))
        .route(
            "/admin/announcements",
            get(routes::admin_announcements::list).post(routes::admin_announcements::create),
        )
        .route(
            "/admin/announcements/{id}",
            put(routes::admin_announcements::update).delete(routes::admin_announcements::remove),
        )
        .route(
            "/public/announcements",
            get(routes::admin_announcements::public_list),
        )
        .route(
            "/admin/reports/orders.csv",
            get(routes::admin_reports::orders),
        )
        .route(
            "/admin/reports/stores.csv",
            get(routes::admin_reports::stores),
        )
        .route(
            "/admin/reports/cancellations.csv",
            get(routes::admin_reports::cancellations),
        )
        .route("/admin/settings", get(routes::admin_settings::list))
        .route(
            "/admin/settings/{key}",
            put(routes::admin_settings::put_setting),
        )
        .route(
            "/admin/settings/{key}/history",
            get(routes::admin_settings::history),
        )
        .route(
            "/admin/settings/{key}/rollback",
            post(routes::admin_settings::rollback),
        )
        .route("/me", get(me::me).delete(me::delete_me))
        .route("/me/password", put(me::change_password))
        .route("/me/phone", put(me::change_phone))
        .route("/me/sessions", get(me::sessions))
        .route(
            "/me/sessions/{id}",
            axum::routing::delete(me::revoke_session),
        )
        .route("/me/phone/otp", post(me::phone_otp))
        // grup terproteksi: extractor per role memeriksa kredensial lebih dulu (tidak ada data bocor)
        .route(
            "/buyer/discover/stores",
            get(routes::buyer_discover::discover_stores),
        )
        .route(
            "/buyer/discover/products",
            get(routes::buyer_discover::discover_products),
        )
        .route(
            "/buyer/stores/{id}",
            get(routes::buyer_discover::store_detail),
        )
        .route(
            "/buyer/stores/{id}/products",
            get(routes::buyer_discover::store_products),
        )
        .route(
            "/buyer/stores/{id}/reviews",
            get(routes::buyer_discover::store_reviews),
        )
        .route(
            "/buyer/products/{id}",
            get(routes::buyer_discover::product_detail),
        )
        .route(
            "/buyer/cart",
            get(routes::buyer_cart::get_cart).delete(routes::buyer_cart::clear_cart),
        )
        .route(
            "/buyer/cart/items/{product_id}",
            put(routes::buyer_cart::put_item),
        )
        .route(
            "/buyer/addresses",
            get(routes::buyer_cart::list_addresses).post(routes::buyer_cart::create_address),
        )
        .route(
            "/buyer/addresses/{id}",
            put(routes::buyer_cart::update_address).delete(routes::buyer_cart::delete_address),
        )
        .route("/buyer/checkout/quote", post(routes::buyer_checkout::quote))
        .route(
            "/buyer/orders",
            get(routes::buyer_orders::list).post(routes::buyer_checkout::create_order),
        )
        .route("/buyer/orders/{id}", get(routes::buyer_orders::detail))
        .route(
            "/buyer/orders/{id}/cancel",
            post(routes::buyer_orders::cancel),
        )
        .route(
            "/buyer/orders/{id}/handover",
            get(routes::buyer_orders::handover),
        )
        .route(
            "/buyer/orders/{id}/confirm-received",
            post(routes::buyer_orders::confirm_received),
        )
        .route(
            "/buyer/orders/{id}/messages",
            get(routes::buyer_orders::messages).post(routes::buyer_orders::post_message),
        )
        .route("/seller/orders", get(routes::seller_orders::list))
        .route(
            "/seller/orders/summary",
            get(routes::seller_orders::summary),
        )
        .route(
            "/seller/orders/export.csv",
            get(routes::seller_orders::export_csv),
        )
        .route("/seller/orders/stream", get(routes::seller_orders::stream))
        .route("/seller/orders/{id}", get(routes::seller_orders::detail))
        .route(
            "/seller/orders/{id}/accept",
            post(routes::seller_orders::accept),
        )
        .route(
            "/seller/orders/{id}/reject",
            post(routes::seller_orders::reject),
        )
        .route(
            "/seller/orders/{id}/preparing",
            post(routes::seller_orders::preparing),
        )
        .route(
            "/seller/orders/{id}/dispatch",
            post(routes::seller_orders::dispatch),
        )
        .route(
            "/seller/orders/{id}/location",
            post(routes::seller_orders::location),
        )
        .route(
            "/seller/orders/{id}/deliver",
            post(routes::seller_orders::deliver),
        )
        .route(
            "/seller/orders/{id}/delivery-failed",
            post(routes::seller_orders::delivery_failed),
        )
        .route(
            "/seller/orders/{id}/cancel",
            post(routes::seller_orders::cancel),
        )
        .route(
            "/seller/orders/{id}/handover/reissue",
            post(routes::seller_orders::reissue),
        )
        .route(
            "/seller/orders/{id}/messages",
            get(routes::seller_orders::messages).post(routes::seller_orders::post_message),
        )
        .route("/admin/orders", get(routes::admin_orders::list))
        .route("/admin/orders/stream", get(routes::admin_orders::stream))
        .route("/admin/orders/{id}", get(routes::admin_orders::detail))
        .route(
            "/admin/orders/{id}/force-cancel",
            post(routes::admin_orders::force_cancel),
        )
        .route(
            "/buyer/orders/{id}/disputes",
            post(routes::buyer_disputes::open),
        )
        .route("/buyer/disputes", get(routes::buyer_disputes::list))
        .route("/buyer/disputes/{id}", get(routes::buyer_disputes::get))
        .route(
            "/buyer/disputes/{id}/messages",
            post(routes::buyer_disputes::post_message),
        )
        .route(
            "/buyer/disputes/{id}/refund/confirm",
            post(routes::buyer_disputes::confirm_refund),
        )
        .route(
            "/buyer/disputes/{id}/return/confirm",
            post(routes::buyer_disputes::confirm_return),
        )
        .route(
            "/buyer/disputes/{id}/evidence/{media_id}/url",
            get(routes::buyer_disputes::evidence_url),
        )
        .route("/seller/strikes", get(routes::fraud::seller_strikes))
        .route(
            "/seller/dashboard",
            get(routes::seller_workspace::dashboard),
        )
        .route(
            "/seller/notifications",
            get(routes::seller_workspace::notifications),
        )
        .route(
            "/seller/notifications/{id}/read",
            post(routes::seller_workspace::mark_read),
        )
        .route(
            "/admin/users/{id}/strikes/reset",
            post(routes::fraud::reset_strikes),
        )
        .route(
            "/admin/users/{id}/blacklist",
            post(routes::fraud::blacklist_add),
        )
        .route(
            "/admin/users/{id}/blacklist/revoke",
            post(routes::fraud::blacklist_revoke),
        )
        .route("/me/appeals", post(routes::fraud::appeal))
        .route("/admin/fraud-flags", get(routes::fraud::fraud_flags))
        .route("/seller/disputes", get(routes::seller_disputes::list))
        .route("/seller/disputes/{id}", get(routes::seller_disputes::get))
        .route(
            "/seller/disputes/{id}/respond",
            post(routes::seller_disputes::respond),
        )
        .route(
            "/seller/disputes/{id}/messages",
            post(routes::seller_disputes::post_message),
        )
        .route(
            "/seller/disputes/{id}/return-picked-up",
            post(routes::seller_disputes::return_picked_up),
        )
        .route(
            "/seller/disputes/{id}/evidence/{media_id}/url",
            get(routes::seller_disputes::evidence_url),
        )
        .route(
            "/seller/refunds/{id}/mark-paid",
            post(routes::seller_disputes::mark_paid),
        )
        .route("/admin/disputes", get(routes::admin_disputes::list))
        .route("/admin/disputes/{id}", get(routes::admin_disputes::get))
        .route(
            "/admin/disputes/{id}/decision",
            post(routes::admin_disputes::decision),
        )
        .route(
            "/admin/disputes/{id}/request-evidence",
            post(routes::admin_disputes::request_evidence),
        )
        .route(
            "/admin/disputes/{id}/evidence/{media_id}/url",
            get(routes::admin_disputes::evidence_url),
        )
        .route(
            "/admin/refunds/{id}/mark-defaulted",
            post(routes::admin_disputes::mark_defaulted),
        )
        .route(
            "/admin/refunds/{id}/force",
            post(routes::admin_disputes::force),
        )
        .route("/buyer/location/check", post(routes::location::check))
        .route("/buyer/devices/fcm", put(notifications::buyer_fcm))
        .route(
            "/buyer/profile",
            get(routes::buyer_profile::get_profile).put(routes::buyer_profile::put_profile),
        )
        .route(
            "/buyer/orders/{id}/review",
            post(routes::buyer_profile::post_review),
        )
        .route("/admin/reviews", get(routes::admin_reviews::list))
        .route(
            "/admin/reviews/{id}/hide",
            post(routes::admin_reviews::hide),
        )
        .route(
            "/admin/reviews/{id}/unhide",
            post(routes::admin_reviews::unhide),
        )
        .route(
            "/me/consents",
            get(routes::me_privacy::get_consents).post(routes::me_privacy::post_consent),
        )
        .route("/me/export", post(routes::me_privacy::request_export))
        .route("/me/export/{id}", get(routes::me_privacy::get_export))
        .route(
            "/buyer/notification-preferences",
            put(notifications::buyer_preferences),
        )
        .route("/seller/devices/fcm", put(notifications::seller_fcm))
        .route(
            "/seller/web-push/subscribe",
            post(notifications::web_push_subscribe),
        )
        .route(
            "/seller/orders/resolve/{short_code}",
            get(notifications::resolve_order),
        )
        .route("/admin/notifications", get(notifications::admin_list))
        .route(
            "/admin/notifications/health",
            get(notifications::admin_health),
        )
        .route(
            "/admin/notifications/{id}/retry",
            post(notifications::admin_retry),
        )
        .route("/admin/wa-templates", get(notifications::templates_list))
        .route(
            "/admin/wa-templates/{name}",
            put(notifications::template_update),
        )
        .route(
            "/admin/wa-templates/{name}/test",
            post(notifications::template_test),
        )
        .route("/buyer/media/presign", post(media::buyer_presign))
        .route("/buyer/media/{id}/complete", post(media::buyer_complete))
        .route("/buyer/media/{id}/url", get(media::buyer_url))
        .route("/seller/media/presign", post(media::seller_presign))
        .route("/seller/media/{id}/complete", post(media::seller_complete))
        .route("/seller/media/{id}/url", get(media::seller_url))
        .route(
            "/seller/store/onboarding/draft",
            get(routes::seller_store::get_draft).put(routes::seller_store::put_draft),
        )
        .route(
            "/seller/store/onboarding",
            post(routes::seller_store::onboarding),
        )
        .route(
            "/seller/store/radius",
            put(routes::seller_store::put_radius),
        )
        .route("/seller/store", get(routes::seller_store::get_store))
        .route("/seller/store/open", put(routes::seller_store::put_open))
        .route("/seller/store/hours", put(routes::seller_store::put_hours))
        .route(
            "/seller/store/delivery-fee",
            put(routes::seller_store::put_fee),
        )
        .route(
            "/seller/store/location",
            put(routes::seller_store::put_location),
        )
        .route(
            "/seller/store/staff/otp",
            post(routes::seller_store::staff_otp),
        )
        .route(
            "/seller/store/staff",
            get(routes::seller_store::staff_list).post(routes::seller_store::staff_add),
        )
        .route(
            "/seller/store/staff/{id}",
            axum::routing::delete(routes::seller_store::staff_delete),
        )
        .route("/seller/heartbeat", post(routes::seller_store::heartbeat))
        .route(
            "/seller/products",
            get(routes::seller_products::list).post(routes::seller_products::create),
        )
        .route(
            "/seller/products/status",
            axum::routing::patch(routes::seller_products::patch_status_bulk),
        )
        .route(
            "/seller/products/{id}",
            get(routes::seller_products::detail)
                .put(routes::seller_products::update)
                .delete(routes::seller_products::remove),
        )
        .route(
            "/seller/products/{id}/stock",
            axum::routing::patch(routes::seller_products::patch_stock),
        )
        .route(
            "/seller/products/{id}/status",
            axum::routing::patch(routes::seller_products::patch_status),
        )
        .route(
            "/admin/categories",
            get(routes::admin_categories::list).post(routes::admin_categories::create),
        )
        .route(
            "/admin/categories/{id}",
            put(routes::admin_categories::update).delete(routes::admin_categories::remove),
        )
        .route("/admin/stores", get(routes::admin_stores::list))
        .route("/admin/stores/{id}", get(routes::admin_stores::detail))
        .route(
            "/admin/stores/{id}/documents/{doc_type}/url",
            get(routes::admin_stores::document_url),
        )
        .route(
            "/admin/stores/{id}/location/approve",
            post(routes::admin_stores::approve_location),
        )
        .route(
            "/admin/stores/{id}/location/reject",
            post(routes::admin_stores::reject_location),
        )
        .route(
            "/admin/stores/{id}/approve",
            post(routes::admin_stores::approve),
        )
        .route(
            "/admin/stores/{id}/reject",
            post(routes::admin_stores::reject),
        )
        .route(
            "/admin/stores/{id}/suspend",
            post(routes::admin_stores::suspend),
        )
        .route(
            "/admin/stores/{id}/activate",
            post(routes::admin_stores::activate),
        )
        .route("/buyer/{*rest}", any(routes::buyer_group))
        .route("/seller/{*rest}", any(routes::seller_group))
        .route("/admin/{*rest}", any(routes::admin_group));
    if state.config.enable_test_routes {
        v1 = v1
            .route("/_test/echo", post(testing::echo))
            .route("/_test/items", get(testing::items))
            .route(
                "/_test/effects",
                post(testing::create_effect).get(testing::count_effects),
            )
            .route("/_test/faults", post(testing::set_faults))
            .route("/_test/discover", get(testing::discover))
            .route("/_test/guard/order", post(testing::guard_order))
            .route("/_test/gps-guarded", post(routes::location::guarded));
    }

    let mut root = Router::new();
    if state.config.notify.e2e_test_hooks {
        root = root.route("/__test__/clock/advance", post(testing::advance_clock));
    }
    root.route(
        "/webhooks/whatsapp",
        get(notifications::wa_verify).post(notifications::wa_webhook),
    )
    .route("/healthz", get(ops::healthz))
    .route("/readyz", get(ops::readyz))
    .route("/metrics", get(ops::metrics))
    .route("/openapi.json", get(ops::openapi))
    .nest("/api/v1", v1)
    .fallback(routes::not_found)
    .method_not_allowed_fallback(routes::not_found)
    .layer(from_fn_with_state(state.clone(), app_version::layer))
    .layer(from_fn_with_state(state.clone(), maintenance::layer))
    .layer(from_fn_with_state(state.clone(), misc::ip_rate_limit))
    .layer(RequestBodyLimitLayer::new(misc::MAX_BODY_BYTES))
    .layer(from_fn(misc::body_too_large))
    .layer(from_fn(misc::timeout))
    .layer(cors(&state.config))
    .layer(from_fn_with_state(state.clone(), misc::count_metrics))
    .layer(from_fn(misc::security_headers))
    .layer(from_fn(request_id::layer))
    .with_state(state)
}

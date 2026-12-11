//! Kontrak OpenAPI (utoipa). `api openapi > openapi/openapi.json` meregenerasi berkasnya.

use crate::routes::{
    admin_admins, admin_announcements, admin_audit, admin_categories, admin_dashboard,
    admin_disputes, admin_orders, admin_reports, admin_reviews, admin_settings, admin_stores,
    admin_users, auth_admin, auth_buyer, auth_common, auth_seller, buyer_cart, buyer_checkout,
    buyer_discover, buyer_disputes, buyer_orders, buyer_profile, fraud, location, me, me_privacy,
    media, notifications as nt, ops, public, seller_disputes, seller_orders, seller_products,
    seller_store, seller_workspace,
};
use dto::*;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "DariDanKe API", version = "1.0.0"),
    paths(
        public::config, public::stats, public::categories,
        auth_buyer::otp_request, auth_seller::otp_request, auth_buyer::register, auth_seller::register, auth_buyer::login, auth_seller::login, auth_buyer::refresh, auth_seller::refresh, auth_buyer::logout, auth_seller::logout, me::me, auth_admin::login, auth_admin::mfa_verify, auth_admin::logout, auth_admin::reauth, me::sessions, me::revoke_session, me::delete_me, me::change_password, me::phone_otp, me::change_phone, auth_buyer::reset_password, auth_seller::reset_password,
        nt::buyer_fcm, nt::seller_fcm, nt::web_push_subscribe, nt::buyer_preferences, nt::resolve_order, nt::wa_verify, nt::wa_webhook, nt::admin_list, nt::admin_health, nt::admin_retry, nt::templates_list, nt::template_update, nt::template_test,
        media::buyer_presign, media::seller_presign, media::buyer_complete, media::seller_complete, media::buyer_url, media::seller_url,
        buyer_discover::discover_stores, buyer_discover::discover_products, buyer_discover::store_detail, buyer_discover::store_products, buyer_discover::product_detail, buyer_discover::store_reviews,
        buyer_cart::get_cart, buyer_cart::put_item, buyer_cart::clear_cart, buyer_cart::list_addresses, buyer_cart::create_address, buyer_cart::update_address, buyer_cart::delete_address, buyer_checkout::quote, buyer_checkout::create_order,
        seller_products::create, seller_products::update, seller_products::detail, seller_products::remove, seller_products::list, seller_products::patch_stock, seller_products::patch_status, seller_products::patch_status_bulk,
        admin_categories::list, admin_categories::create, admin_categories::update, admin_categories::remove,
        seller_store::put_draft, seller_store::get_draft, seller_store::onboarding, seller_store::put_radius, seller_store::put_location, seller_store::get_store, seller_store::staff_otp, seller_store::staff_add, seller_store::staff_list, seller_store::staff_delete, seller_store::put_open, seller_store::put_hours, seller_store::put_fee, seller_store::heartbeat,
        admin_stores::list, admin_stores::detail, admin_stores::document_url, admin_stores::approve_location, admin_stores::reject_location, admin_stores::approve, admin_stores::reject, admin_stores::suspend, admin_stores::activate,
        buyer_orders::list, buyer_orders::detail, buyer_orders::cancel, buyer_orders::handover, buyer_orders::confirm_received, buyer_orders::messages, buyer_orders::post_message,
        seller_orders::list, seller_orders::detail, seller_orders::accept, seller_orders::reject, seller_orders::preparing, seller_orders::dispatch, seller_orders::location, seller_orders::deliver, seller_orders::delivery_failed, seller_orders::cancel, seller_orders::reissue, seller_orders::messages, seller_orders::post_message, seller_orders::summary, seller_orders::export_csv,
        admin_orders::list, admin_orders::detail, admin_orders::force_cancel,
        buyer_disputes::open, buyer_disputes::list, buyer_disputes::get, buyer_disputes::post_message, buyer_disputes::confirm_refund, buyer_disputes::confirm_return, buyer_disputes::evidence_url,
        seller_workspace::dashboard, seller_workspace::notifications, seller_workspace::mark_read,
        fraud::seller_strikes, fraud::reset_strikes, fraud::blacklist_add, fraud::blacklist_revoke, fraud::appeal, fraud::fraud_flags,
        seller_disputes::list, seller_disputes::get, seller_disputes::respond, seller_disputes::post_message, seller_disputes::return_picked_up, seller_disputes::mark_paid, seller_disputes::evidence_url,
        admin_disputes::list, admin_disputes::get, admin_disputes::decision, admin_disputes::request_evidence, admin_disputes::mark_defaulted, admin_disputes::force, admin_disputes::evidence_url,
        buyer_profile::get_profile, buyer_profile::put_profile, buyer_profile::post_review,
        admin_reviews::list, admin_reviews::hide, admin_reviews::unhide,
        me_privacy::get_consents, me_privacy::post_consent, me_privacy::request_export, me_privacy::get_export,
        admin_settings::list, admin_settings::put_setting, admin_settings::history, admin_settings::rollback,
        admin_dashboard::summary, admin_users::list, admin_users::detail, admin_users::suspend, admin_users::activate, admin_users::block_device,
        admin_admins::list, admin_admins::create, admin_admins::update, admin_admins::deactivate, admin_admins::reset_2fa, admin_audit::list,
        admin_announcements::list, admin_announcements::create, admin_announcements::update, admin_announcements::remove, admin_announcements::public_list, admin_reports::orders, admin_reports::stores, admin_reports::cancellations,
        location::check,
        ops::healthz, ops::readyz, ops::metrics, ops::openapi
    ),
    components(schemas(
        buyer_cart::CartItemBody, buyer_cart::AddressBody, buyer_checkout::QuoteBody, buyer_checkout::OrderBody, buyer_orders::CancelBody, buyer_orders::MessageBody, seller_orders::AcceptBody, seller_orders::ReasonBody, seller_orders::MessageBody, admin_orders::ForceCancelBody, buyer_disputes::OpenDisputeBody, buyer_disputes::OpenDisputeItem, buyer_disputes::DisputeMessageBody, buyer_disputes::RefundConfirmBody, seller_disputes::DisputeRespondBody, seller_disputes::SellerDisputeMessageBody, seller_disputes::RefundMarkPaidBody, admin_disputes::DisputeDecisionBody, admin_disputes::DisputeEvidenceRequestBody, admin_disputes::RefundAdminNoteBody, fraud::StrikeResetBody, fraud::BlacklistBody, fraud::AppealBody,
        seller_products::ProductInput, seller_products::StockBody, seller_products::StatusBody, seller_products::BulkStatusBody, admin_categories::CategoryBody,
        buyer_profile::ProfileBody, buyer_profile::ReviewBody, admin_reviews::ReviewHideBody, admin_users::UserActionBody, admin_admins::CreateAdminBody, admin_admins::UpdateAdminBody, admin_announcements::AnnouncementBody, admin_announcements::AnnouncementPatch, me_privacy::ConsentBody,
        GeoPoint, GpsFix, location::LocationCheckBody, location::LocationCheckResult, seller_store::DraftBody, seller_store::RadiusBody, seller_store::StaffOtpBody, seller_store::StaffAddBody, seller_store::OpenBody, seller_store::HourItem, seller_store::HoursBody, seller_store::FeeBody, admin_stores::DecisionBody, OrderStatus, Meta, ApiError, ApiErrorBody, ErrorDetail, ErrorMeta,
        PublicConfig, MinAppVersion, PublicStats, CategoryNode, Readiness,
        AuthUser, AuthSession, AdminLoginResult, AdminSessionData, AdminUserData, SettingValue, auth_admin::AdminLoginBody, auth_admin::MfaVerifyBody, auth_admin::ReauthBody, admin_settings::SettingBody, Envelope<AdminLoginResult>, Envelope<AdminSessionData>, Envelope<SettingValue>, SessionItem, Envelope<Vec<SessionItem>>, OtpRequested, auth_common::OtpRequestBody, auth_common::OtpPurposeBody,
        auth_common::RegisterBody, auth_common::LoginBody, auth_common::RefreshBody, auth_common::ResetPasswordBody, me::ChangePasswordBody, me::PhoneOtpBody, me::ChangePhoneBody, Envelope<AuthUser>, OtpChallenge, Envelope<OtpChallenge>, Envelope<AuthSession>, Envelope<OtpRequested>,
        NotificationItem, NotificationHealth, NotificationRetried, TemplateVariable, WaTemplate, TemplateTestResult, ResolvedOrder, nt::FcmTokenBody, nt::PushKeys, nt::PushSubscribeBody, nt::WaNotifyBody, nt::TemplateVariableBody, nt::TemplateUpdateBody,
        Envelope<Vec<NotificationItem>>, Envelope<NotificationHealth>, Envelope<NotificationRetried>, Envelope<Vec<WaTemplate>>, Envelope<WaTemplate>, Envelope<TemplateTestResult>, Envelope<ResolvedOrder>,
        media::PresignBody, media::PresignResponse, media::MediaCompleted, media::MediaUrl, Envelope<media::PresignResponse>, Envelope<media::MediaCompleted>, Envelope<media::MediaUrl>,
        Envelope<PublicConfig>, Envelope<PublicStats>, Envelope<Vec<CategoryNode>>, Envelope<Readiness>
    ))
)]
pub struct ApiDoc;

pub fn json() -> String {
    ApiDoc::openapi()
        .to_pretty_json()
        .expect("OpenAPI dapat diserialisasi")
}

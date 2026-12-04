//! Kontrak OpenAPI (utoipa). `api openapi > openapi/openapi.json` meregenerasi berkasnya.

use crate::routes::{auth_buyer, auth_common, auth_seller, me, ops, public};
use dto::*;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "DariDanKe API", version = "1.0.0"),
    paths(
        public::config, public::stats, public::categories,
        auth_buyer::otp_request, auth_seller::otp_request, auth_buyer::register, auth_seller::register, auth_buyer::login, auth_seller::login, auth_buyer::refresh, auth_seller::refresh, auth_buyer::logout, auth_seller::logout, me::me, me::sessions, me::revoke_session, me::delete_me, me::change_password, me::phone_otp, me::change_phone, auth_buyer::reset_password, auth_seller::reset_password,
        ops::healthz, ops::readyz, ops::metrics, ops::openapi
    ),
    components(schemas(
        GeoPoint, GpsFix, OrderStatus, Meta, ApiError, ApiErrorBody, ErrorDetail, ErrorMeta,
        PublicConfig, MinAppVersion, PublicStats, CategoryNode, Readiness,
        AuthUser, AuthSession, SessionItem, Envelope<Vec<SessionItem>>, OtpRequested, auth_common::OtpRequestBody, auth_common::OtpPurposeBody,
        auth_common::RegisterBody, auth_common::LoginBody, auth_common::RefreshBody, auth_common::ResetPasswordBody, me::ChangePasswordBody, me::PhoneOtpBody, me::ChangePhoneBody, Envelope<AuthUser>, OtpChallenge, Envelope<OtpChallenge>, Envelope<AuthSession>, Envelope<OtpRequested>,
        Envelope<PublicConfig>, Envelope<PublicStats>, Envelope<Vec<CategoryNode>>, Envelope<Readiness>
    ))
)]
pub struct ApiDoc;

pub fn json() -> String {
    ApiDoc::openapi()
        .to_pretty_json()
        .expect("OpenAPI dapat diserialisasi")
}

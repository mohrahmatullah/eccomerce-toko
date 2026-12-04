//! Kontrak OpenAPI (utoipa). `api openapi > openapi/openapi.json` meregenerasi berkasnya.

use crate::routes::{auth_buyer, ops, public};
use dto::*;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "DariDanKe API", version = "1.0.0"),
    paths(
        public::config, public::stats, public::categories,
        auth_buyer::otp_request, auth_buyer::register,
        ops::healthz, ops::readyz, ops::metrics, ops::openapi
    ),
    components(schemas(
        GeoPoint, GpsFix, OrderStatus, Meta, ApiError, ApiErrorBody, ErrorDetail, ErrorMeta,
        PublicConfig, MinAppVersion, PublicStats, CategoryNode, Readiness,
        AuthUser, AuthSession, OtpRequested, auth_buyer::OtpRequestBody, auth_buyer::OtpPurposeBody,
        auth_buyer::RegisterBuyerBody, Envelope<AuthSession>, Envelope<OtpRequested>,
        Envelope<PublicConfig>, Envelope<PublicStats>, Envelope<Vec<CategoryNode>>, Envelope<Readiness>
    ))
)]
pub struct ApiDoc;

pub fn json() -> String {
    ApiDoc::openapi()
        .to_pretty_json()
        .expect("OpenAPI dapat diserialisasi")
}

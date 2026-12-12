//! `AppError`: katalog galat FRD §6.1 (status HTTP, kode stabil, pesan id-ID) dan envelope `{error, meta}`.
//! Pesan untuk kode yang logikanya dimiliki change lain bertanda [DERIVED] (FRD hanya memberi kode).

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use dto::{ApiError, ApiErrorBody, ErrorDetail, ErrorMeta};
use uuid::Uuid;

tokio::task_local! {
    /// Id korelasi permintaan yang sedang diproses (diisi middleware `request_id`).
    pub static REQUEST_ID: Uuid;
}

pub fn current_request_id() -> Uuid {
    REQUEST_ID
        .try_with(|id| *id)
        .unwrap_or_else(|_| Uuid::nil())
}

macro_rules! catalog {
    ($( $variant:ident => ($status:expr, $msg:expr) ),+ $(,)?) => {
        /// Semua kode galat bertipe; tidak ada kode di luar katalog.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[allow(non_camel_case_types)]
        pub enum ErrorKind { $($variant),+ }

        impl ErrorKind {
            pub const ALL: &'static [ErrorKind] = &[$(ErrorKind::$variant),+];

            pub fn code(self) -> &'static str {
                match self { $(ErrorKind::$variant => stringify!($variant)),+ }
            }
            pub fn status(self) -> StatusCode {
                match self { $(ErrorKind::$variant => $status),+ }
            }
            pub fn message(self) -> &'static str {
                match self { $(ErrorKind::$variant => $msg),+ }
            }
        }
    };
}

// Kode yang cukup dikonversi ke SCREAMING_SNAKE lewat nama varian; ditulis eksplisit agar kode stabil.
catalog! {
    VALIDATION_ERROR => (StatusCode::BAD_REQUEST, "Input tidak valid."),
    UNAUTHENTICATED => (StatusCode::UNAUTHORIZED, "Autentikasi diperlukan."),
    TOKEN_EXPIRED => (StatusCode::UNAUTHORIZED, "Sesi telah berakhir. Silakan masuk kembali."),
    TOKEN_REUSE_DETECTED => (StatusCode::UNAUTHORIZED, "Sesi tidak valid. Silakan masuk kembali."),
    FORBIDDEN_ROLE => (StatusCode::FORBIDDEN, "Anda tidak berhak mengakses sumber ini."),
    ROLE_MISMATCH => (StatusCode::FORBIDDEN, "Peran akun tidak sesuai."),
    AUDIENCE_MISMATCH => (StatusCode::FORBIDDEN, "Token tidak berlaku untuk aplikasi ini."),
    ACCOUNT_SUSPENDED => (StatusCode::FORBIDDEN, "Akun Anda ditangguhkan."),
    ACCOUNT_BLACKLISTED => (StatusCode::FORBIDDEN, "Akun Anda diblokir."),
    MOCK_LOCATION_DETECTED => (StatusCode::FORBIDDEN, "Matikan aplikasi lokasi palsu."),
    INTEGRITY_FAILED => (StatusCode::FORBIDDEN, "Verifikasi perangkat gagal."),
    COD_BLOCKED => (StatusCode::FORBIDDEN, "COD Anda diblokir sementara."),
    // [DERIVED] kode dan pesan auth-rbac-isolation (design.md Gate 0).
    DEVICE_ACCOUNT_LIMIT => (StatusCode::FORBIDDEN, "Perangkat ini sudah dipakai oleh 3 akun."),
    PHONE_NOT_VERIFIED => (StatusCode::FORBIDDEN, "Verifikasi nomor WhatsApp terlebih dahulu."),
    CSRF_INVALID => (StatusCode::FORBIDDEN, "Token keamanan tidak valid."),
    // [DERIVED] buyer-profile-reviews-privacy (design.md Gate 0).
    CONSENT_REQUIRED => (StatusCode::FORBIDDEN, "Setujui syarat dan kebijakan privasi terbaru."),
    NOT_FOUND => (StatusCode::NOT_FOUND, "Data tidak ditemukan."),
    INVALID_STATE_TRANSITION => (StatusCode::CONFLICT, "Perubahan status tidak diizinkan."),
    INSUFFICIENT_STOCK => (StatusCode::CONFLICT, "Stok tidak mencukupi."),
    PRICE_CHANGED => (StatusCode::CONFLICT, "Harga berubah. Periksa kembali pesanan Anda."),
    STORE_CLOSED => (StatusCode::CONFLICT, "Toko sedang tutup."),
    VERSION_CONFLICT => (StatusCode::CONFLICT, "Data telah berubah. Muat ulang lalu coba lagi."),
    // [DERIVED] store-onboarding-kyc (design.md Gate 0).
    LOCATION_CHANGE_COOLDOWN => (StatusCode::CONFLICT, "Lokasi toko hanya dapat diubah sekali dalam 30 hari."),
    ALREADY_EXISTS => (StatusCode::CONFLICT, "Data sudah ada."),
    // [DERIVED] admin-console (design.md Gate 0).
    LAST_SUPER_ADMIN => (StatusCode::CONFLICT, "Super admin terakhir tidak dapat dinonaktifkan."),
    // [DERIVED] cart-checkout-cod (design.md Gate 0).
    CART_STORE_MISMATCH => (StatusCode::CONFLICT, "Keranjang berisi produk dari toko lain."),
    ITEM_UNAVAILABLE => (StatusCode::CONFLICT, "Ada produk yang tidak tersedia."),
    ADDRESS_CONFIRMATION_REQUIRED => (StatusCode::UNPROCESSABLE_ENTITY, "Konfirmasi titik antar di peta."),
    // [DERIVED] catalog-products (design.md Gate 0).
    STORE_NOT_ACTIVE => (StatusCode::CONFLICT, "Toko belum disetujui. Produk belum bisa dipublikasikan."),
    CATEGORY_NOT_EMPTY => (StatusCode::CONFLICT, "Kategori berisi produk. Nonaktifkan saja."),
    PROHIBITED_CATEGORY => (StatusCode::UNPROCESSABLE_ENTITY, "Kategori ini tidak diperbolehkan."),
    QUOTE_EXPIRED => (StatusCode::GONE, "Penawaran sudah kedaluwarsa. Hitung ulang."),
    EXPORT_EXPIRED => (StatusCode::GONE, "Berkas ekspor sudah kedaluwarsa."),
    PIN_EXPIRED => (StatusCode::GONE, "PIN telah kedaluwarsa."),
    // [DERIVED] store-onboarding-kyc: titik toko di luar poligon `service_areas` aktif.
    OUT_OF_SERVICE_AREA => (StatusCode::UNPROCESSABLE_ENTITY, "Lokasi toko di luar wilayah layanan."),
    OUT_OF_RADIUS => (StatusCode::UNPROCESSABLE_ENTITY, "Alamat antar di luar jangkauan toko."),
    BELOW_MIN_ORDER => (StatusCode::UNPROCESSABLE_ENTITY, "Pesanan di bawah minimum order toko."),
    COD_LIMIT_EXCEEDED => (StatusCode::UNPROCESSABLE_ENTITY, "Total melebihi batas COD akun Anda."),
    IDEMPOTENCY_KEY_REUSED => (StatusCode::UNPROCESSABLE_ENTITY, "Kunci idempotensi sudah dipakai untuk permintaan lain."),
    OTP_INVALID => (StatusCode::UNPROCESSABLE_ENTITY, "Kode OTP tidak valid."),
    PIN_INVALID => (StatusCode::UNPROCESSABLE_ENTITY, "PIN tidak valid."),
    // [DERIVED] order-lifecycle-handover (design.md Gate 0): jarak dan tunggu T10–T12.
    OUT_OF_RANGE => (StatusCode::UNPROCESSABLE_ENTITY, "Anda terlalu jauh dari titik antar."),
    DELIVERY_FAILED_TOO_EARLY => (StatusCode::UNPROCESSABLE_ENTITY, "Tunggu beberapa menit sebelum menandai gagal."),
    COMPLAINT_WINDOW_CLOSED => (StatusCode::UNPROCESSABLE_ENTITY, "Batas waktu pengaduan telah lewat."),
    // [DERIVED] disputes-refunds (design.md Gate 0).
    DISPUTE_MESSAGE_LIMIT => (StatusCode::UNPROCESSABLE_ENTITY, "Batas 10 pesan tercapai."),
    PIN_LOCKED => (StatusCode::LOCKED, "PIN terkunci."),
    OTP_LOCKED => (StatusCode::LOCKED, "Verifikasi OTP terkunci sementara."),
    ACCOUNT_LOCKED => (StatusCode::LOCKED, "Akun terkunci sementara."),
    APP_UPGRADE_REQUIRED => (StatusCode::UPGRADE_REQUIRED, "Versi aplikasi terlalu lama. Silakan perbarui."),
    RATE_LIMITED => (StatusCode::TOO_MANY_REQUESTS, "Terlalu banyak permintaan. Coba lagi nanti."),
    ORDER_LIMIT => (StatusCode::TOO_MANY_REQUESTS, "Batas pesanan aktif tercapai."),
    MAINTENANCE => (StatusCode::SERVICE_UNAVAILABLE, "Sistem sedang dalam pemeliharaan."),
    // [DERIVED] FRD tidak punya kode 500 maupun 503 non-pemeliharaan.
    INTERNAL_ERROR => (StatusCode::INTERNAL_SERVER_ERROR, "Terjadi kesalahan pada server."),
    SERVICE_UNAVAILABLE => (StatusCode::SERVICE_UNAVAILABLE, "Layanan sementara tidak tersedia."),
}

#[derive(Debug, Clone)]
pub struct AppError {
    pub kind: ErrorKind,
    pub details: Vec<ErrorDetail>,
    pub retry_after_secs: Option<u64>,
    /// Pesan khusus untuk kode yang sama (mis. OTP salah vs kedaluwarsa); kode tetap stabil.
    pub message: Option<String>,
}

impl AppError {
    pub fn new(kind: ErrorKind) -> Self {
        Self {
            kind,
            details: vec![],
            retry_after_secs: None,
            message: None,
        }
    }
    pub fn validation(field: &str, issue: &str) -> Self {
        Self::new(ErrorKind::VALIDATION_ERROR).with_detail(field, issue)
    }
    pub fn with_detail(mut self, field: &str, issue: &str) -> Self {
        self.details.push(ErrorDetail {
            field: field.into(),
            issue: issue.into(),
        });
        self
    }
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }
    pub fn retry_after(mut self, secs: u64) -> Self {
        self.retry_after_secs = Some(secs);
        self
    }
    pub fn not_found() -> Self {
        Self::new(ErrorKind::NOT_FOUND)
    }
    pub fn unauthenticated() -> Self {
        Self::new(ErrorKind::UNAUTHENTICATED)
    }
    /// Galat tak terduga: detail hanya ke log, klien hanya mendapat `request_id`.
    pub fn internal(err: impl std::fmt::Display) -> Self {
        tracing::error!(request_id = %current_request_id(), error = %err, "galat internal");
        Self::new(ErrorKind::INTERNAL_ERROR)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        Self::internal(e)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let body = ApiError {
            error: ApiErrorBody {
                code: self.kind.code().into(),
                message: self
                    .message
                    .unwrap_or_else(|| self.kind.message().to_owned()),
                details: self.details,
            },
            meta: ErrorMeta {
                request_id: current_request_id(),
            },
        };
        let mut res = (self.kind.status(), Json(body)).into_response();
        if let Some(secs) = self.retry_after_secs {
            if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, v);
            }
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_complete_and_unique() {
        let mut codes: Vec<_> = ErrorKind::ALL.iter().map(|k| k.code()).collect();
        let n = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), n, "kode ganda");
        // 35 kode FRD §6.1 + INTERNAL_ERROR + SERVICE_UNAVAILABLE + 3 kode auth [DERIVED] + OUT_OF_SERVICE_AREA + LOCATION_CHANGE_COOLDOWN + 3 kode catalog-products + 3 kode cart-checkout-cod + DISPUTE_MESSAGE_LIMIT + CONSENT_REQUIRED + EXPORT_EXPIRED
        assert_eq!(n, 54); // + LAST_SUPER_ADMIN (admin-console)
        for k in ErrorKind::ALL {
            assert!(!k.message().is_empty());
        }
    }
}

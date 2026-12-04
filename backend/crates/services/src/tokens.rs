//! Token (FRD SEC-02): access JWT EdDSA 15 menit dengan `kid` dan refresh token opak 256-bit.
//! JWT dirakit dan diverifikasi manual agar ketat: hanya `alg=EdDSA`, `kid` wajib dan dikenal,
//! tanda tangan diperiksa dengan `verify_strict`, tidak ada jalur `none`/HMAC.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as B64};
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Umur access token (detik).
pub const ACCESS_TTL_SECS: i64 = 900;
/// Toleransi selisih jam untuk `iat` di masa depan (detik).
const CLOCK_SKEW_SECS: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Buyer,
    Seller,
    SellerWeb,
    AdminWeb,
}

impl Audience {
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Buyer, Self::Seller, Self::SellerWeb, Self::AdminWeb]
            .into_iter()
            .find(|a| a.as_str() == s)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buyer => "daridanke-buyer",
            Self::Seller => "daridanke-seller",
            Self::SellerWeb => "daridanke-seller-web",
            Self::AdminWeb => "daridanke-admin-web",
        }
    }
}

/// Pasangan `X-App-Id` -> audience (FRD §6.3). Id lain tidak punya audience.
pub fn app_pkg_audience(app_pkg: &str) -> Option<Audience> {
    match app_pkg {
        "com.daridanke.buyer" => Some(Audience::Buyer),
        "com.daridanke.seller" => Some(Audience::Seller),
        "web-seller" => Some(Audience::SellerWeb),
        "web-admin" => Some(Audience::AdminWeb),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    pub iss: String,
    pub sub: String,
    pub aud: String,
    pub role: String,
    pub app_pkg: String,
    pub did: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    /// Bentuk, algoritma, kid, tanda tangan, atau penerbit tidak sah.
    #[error("token tidak valid")]
    Invalid,
    #[error("token kedaluwarsa")]
    Expired,
}

#[derive(Serialize, Deserialize)]
struct Header {
    alg: String,
    typ: String,
    kid: Option<String>,
}

pub struct TokenService {
    keys: BTreeMap<String, SigningKey>,
    current: String,
    issuer: String,
}

impl std::fmt::Debug for TokenService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "TokenService {{ kids: {:?}, current: {} }}",
            self.keys.keys().collect::<Vec<_>>(),
            self.current
        )
    }
}

impl TokenService {
    /// `keys` = (kid, seed Ed25519 32 byte). Kid yang masih terdaftar tetap memverifikasi (rotasi 90 hari).
    pub fn new<I: IntoIterator<Item = (String, [u8; 32])>>(
        keys: I,
        current: &str,
        issuer: &str,
    ) -> Result<Self, String> {
        let keys: BTreeMap<String, SigningKey> = keys
            .into_iter()
            .map(|(k, seed)| (k, SigningKey::from_bytes(&seed)))
            .collect();
        if !keys.contains_key(current) {
            return Err(format!("kunci aktif {current} tidak ada"));
        }
        Ok(Self {
            keys,
            current: current.to_owned(),
            issuer: issuer.to_owned(),
        })
    }

    /// `spec` = `JWT_SIGNING_KEYS` (`kid:base64(seed 32 byte),...`), `current` = `JWT_CURRENT_KID`.
    pub fn from_spec(spec: &str, current: &str, issuer: &str) -> Result<Self, String> {
        let mut keys = Vec::new();
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (kid, b64) = part
                .split_once(':')
                .ok_or("JWT_SIGNING_KEYS: format entri harus `kid:base64`")?;
            let raw = STANDARD
                .decode(b64)
                .map_err(|_| format!("JWT_SIGNING_KEYS: kunci {kid} bukan base64 valid"))?;
            let seed: [u8; 32] = raw
                .try_into()
                .map_err(|_| format!("JWT_SIGNING_KEYS: kunci {kid} harus tepat 32 byte"))?;
            keys.push((kid.to_owned(), seed));
        }
        if keys.is_empty() {
            return Err("JWT_SIGNING_KEYS wajib diisi".into());
        }
        Self::new(keys, current, issuer).map_err(|e| format!("JWT_CURRENT_KID: {e}"))
    }

    /// Terbitkan access token. Mengembalikan token dan klaimnya.
    pub fn issue(
        &self,
        now: i64,
        sub: Uuid,
        aud: Audience,
        role: &str,
        app_pkg: &str,
        device: Uuid,
    ) -> Result<(String, Claims), TokenError> {
        let claims = Claims {
            iss: self.issuer.clone(),
            sub: sub.to_string(),
            aud: aud.as_str().to_owned(),
            role: role.to_owned(),
            app_pkg: app_pkg.to_owned(),
            did: device.to_string(),
            jti: Uuid::new_v4().to_string(),
            iat: now,
            exp: now + ACCESS_TTL_SECS,
        };
        let header = Header {
            alg: "EdDSA".into(),
            typ: "JWT".into(),
            kid: Some(self.current.clone()),
        };
        let signing_input = format!(
            "{}.{}",
            B64.encode(serde_json::to_vec(&header).map_err(|_| TokenError::Invalid)?),
            B64.encode(serde_json::to_vec(&claims).map_err(|_| TokenError::Invalid)?)
        );
        let key = self.keys.get(&self.current).ok_or(TokenError::Invalid)?;
        let sig = key.sign(signing_input.as_bytes());
        Ok((
            format!("{signing_input}.{}", B64.encode(sig.to_bytes())),
            claims,
        ))
    }

    pub fn verify(&self, token: &str, now: i64) -> Result<Claims, TokenError> {
        let mut it = token.split('.');
        let (Some(h), Some(p), Some(s), None) = (it.next(), it.next(), it.next(), it.next()) else {
            return Err(TokenError::Invalid);
        };
        let header: Header =
            serde_json::from_slice(&B64.decode(h).map_err(|_| TokenError::Invalid)?)
                .map_err(|_| TokenError::Invalid)?;
        if header.alg != "EdDSA" || header.typ != "JWT" {
            return Err(TokenError::Invalid);
        }
        let key = header
            .kid
            .as_deref()
            .and_then(|k| self.keys.get(k))
            .ok_or(TokenError::Invalid)?;
        let sig_bytes: [u8; 64] = B64
            .decode(s)
            .map_err(|_| TokenError::Invalid)?
            .try_into()
            .map_err(|_| TokenError::Invalid)?;
        let verifying: VerifyingKey = key.verifying_key();
        verifying
            .verify_strict(
                format!("{h}.{p}").as_bytes(),
                &Signature::from_bytes(&sig_bytes),
            )
            .map_err(|_| TokenError::Invalid)?;
        let claims: Claims =
            serde_json::from_slice(&B64.decode(p).map_err(|_| TokenError::Invalid)?)
                .map_err(|_| TokenError::Invalid)?;
        if claims.iss != self.issuer || claims.iat > now + CLOCK_SKEW_SECS {
            return Err(TokenError::Invalid);
        }
        if now >= claims.exp {
            return Err(TokenError::Expired);
        }
        Ok(claims)
    }
}

/// Refresh token opak 256-bit (base64url) dan hash SHA-256-nya (yang disimpan di DB).
pub fn generate_refresh_token() -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes);
    let raw = B64.encode(bytes);
    let hash = hash_refresh_token(&raw);
    (raw, hash)
}

pub fn hash_refresh_token(raw: &str) -> Vec<u8> {
    Sha256::digest(raw.as_bytes()).to_vec()
}

//! Change auth-rbac-isolation, tugas 1.3: access JWT EdDSA dan refresh token opak (C11, M09; SEC-02).
//! Pemeriksaan tingkat HTTP (login -> decode, token palsu ke rute terproteksi) ada di Playwright (tugas 2.2/4.1).

use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use services::tokens::{
    app_pkg_audience, generate_refresh_token, hash_refresh_token, Audience, TokenError,
    TokenService,
};
use uuid::Uuid;

const NOW: i64 = 1_800_000_000;

fn svc() -> TokenService {
    TokenService::new([("k1".to_string(), [7u8; 32])], "k1", "daridanke").unwrap()
}

fn issue(s: &TokenService) -> String {
    s.issue(
        NOW,
        Uuid::from_u128(1),
        Audience::Buyer,
        "BUYER",
        "com.daridanke.buyer",
        Uuid::from_u128(2),
    )
    .unwrap()
    .0
}

fn parts(t: &str) -> Vec<String> {
    t.split('.').map(str::to_owned).collect()
}

/// auth-rbac-isolation-C11: semua klaim, aud/app_pkg buyer, exp - iat = 900.
#[test]
fn c11_claims_are_complete_for_a_buyer_token() {
    let s = svc();
    let (token, claims) = s
        .issue(
            NOW,
            Uuid::from_u128(1),
            Audience::Buyer,
            "BUYER",
            "com.daridanke.buyer",
            Uuid::from_u128(2),
        )
        .unwrap();
    let v = s.verify(&token, NOW + 10).unwrap();
    assert_eq!(v, claims);
    assert_eq!(v.iss, "daridanke");
    assert_eq!(v.sub, Uuid::from_u128(1).to_string());
    assert_eq!(v.aud, "daridanke-buyer");
    assert_eq!(v.role, "BUYER");
    assert_eq!(v.app_pkg, "com.daridanke.buyer");
    assert_eq!(v.did, Uuid::from_u128(2).to_string());
    assert!(Uuid::parse_str(&v.jti).is_ok());
    assert_eq!((v.iat, v.exp - v.iat), (NOW, 900));

    // header membawa kid dan alg EdDSA; payload berisi tepat klaim yang disepakati
    let header: serde_json::Value =
        serde_json::from_slice(&B64.decode(&parts(&token)[0]).unwrap()).unwrap();
    assert_eq!(header["alg"], "EdDSA");
    assert_eq!(header["kid"], "k1");
    let payload: serde_json::Value =
        serde_json::from_slice(&B64.decode(&parts(&token)[1]).unwrap()).unwrap();
    let mut keys: Vec<_> = payload.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        ["app_pkg", "aud", "did", "exp", "iat", "iss", "jti", "role", "sub"]
    );
}

#[test]
fn audience_is_derived_from_the_app_id_pair() {
    assert_eq!(
        app_pkg_audience("com.daridanke.buyer"),
        Some(Audience::Buyer)
    );
    assert_eq!(
        app_pkg_audience("com.daridanke.seller"),
        Some(Audience::Seller)
    );
    assert_eq!(app_pkg_audience("web-seller"), Some(Audience::SellerWeb));
    assert_eq!(app_pkg_audience("web-admin"), Some(Audience::AdminWeb));
    assert_eq!(app_pkg_audience("com.evil.app"), None);
    assert_eq!(Audience::SellerWeb.as_str(), "daridanke-seller-web");
    assert_eq!(Audience::AdminWeb.as_str(), "daridanke-admin-web");
    assert_eq!(Audience::Seller.as_str(), "daridanke-seller");
}

#[test]
fn access_token_lifetime_is_15_minutes_for_every_audience() {
    // umur access 15 menit untuk semua audience; 8 jam admin berlaku pada refresh/sesi, bukan access
    let s = svc();
    let (_, c) = s
        .issue(
            NOW,
            Uuid::from_u128(1),
            Audience::AdminWeb,
            "ADMIN",
            "web-admin",
            Uuid::from_u128(2),
        )
        .unwrap();
    assert_eq!(c.exp - c.iat, 900);
}

/// auth-rbac-isolation-M09: alg=none, tanda tangan salah, kid asing, dan variasi lain ditolak.
#[test]
fn m09_forged_tokens_are_rejected() {
    let s = svc();
    let good = issue(&s);
    let p = parts(&good);

    let none_header = B64.encode(br#"{"alg":"none","typ":"JWT","kid":"k1"}"#);
    let forged = [
        // alg none, dengan dan tanpa tanda tangan
        format!("{none_header}.{}.", p[1]),
        format!("{none_header}.{}.{}", p[1], p[2]),
        // HS256 (confusion attack) dengan tanda tangan apa pun
        format!(
            "{}.{}.{}",
            B64.encode(br#"{"alg":"HS256","typ":"JWT","kid":"k1"}"#),
            p[1],
            p[2]
        ),
        // kid tidak dikenal
        format!(
            "{}.{}.{}",
            B64.encode(br#"{"alg":"EdDSA","typ":"JWT","kid":"asing"}"#),
            p[1],
            p[2]
        ),
        // tanpa kid
        format!(
            "{}.{}.{}",
            B64.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#),
            p[1],
            p[2]
        ),
        // payload dimodifikasi (naik role) dengan tanda tangan lama
        format!("{}.{}.{}", p[0], B64.encode(br#"{"role":"ADMIN"}"#), p[2]),
        // tanda tangan diganti
        format!("{}.{}.{}", p[0], p[1], B64.encode([0u8; 64])),
        // tanda tangan dipotong / bukan base64
        format!("{}.{}.{}", p[0], p[1], &p[2][..10]),
        format!("{}.{}.!!!", p[0], p[1]),
        // bentuk salah
        "a.b".to_string(),
        "a.b.c.d".to_string(),
        String::new(),
        "bukan-token".to_string(),
    ];
    for t in forged {
        assert_eq!(
            s.verify(&t, NOW + 1),
            Err(TokenError::Invalid),
            "harus ditolak: {t}"
        );
    }
}

/// Token yang ditandatangani kunci lain dengan kid yang sama ditolak.
#[test]
fn token_signed_by_another_key_is_rejected() {
    let other = TokenService::new([("k1".to_string(), [9u8; 32])], "k1", "daridanke").unwrap();
    assert_eq!(
        svc().verify(&issue(&other), NOW + 1),
        Err(TokenError::Invalid)
    );
}

#[test]
fn expired_and_not_yet_valid_tokens_are_distinguished() {
    let s = svc();
    let t = issue(&s);
    assert!(s.verify(&t, NOW + 899).is_ok());
    assert_eq!(s.verify(&t, NOW + 900), Err(TokenError::Expired));
    assert_eq!(s.verify(&t, NOW + 100_000), Err(TokenError::Expired));
    // toleransi jam mundur kecil, bukan token dari masa depan jauh
    assert!(s.verify(&t, NOW - 30).is_ok());
    assert_eq!(s.verify(&t, NOW - 3600), Err(TokenError::Invalid));
}

#[test]
fn wrong_issuer_is_rejected() {
    let other = TokenService::new([("k1".to_string(), [7u8; 32])], "k1", "penerbit-lain").unwrap();
    assert_eq!(
        svc().verify(&issue(&other), NOW + 1),
        Err(TokenError::Invalid)
    );
}

/// Rotasi kunci: token lama (k1) tetap sah selama k1 masih ada; penerbitan baru memakai kid aktif.
#[test]
fn key_rotation_keeps_old_tokens_valid_and_signs_with_the_current_kid() {
    let old = svc();
    let old_token = issue(&old);
    let rotated = TokenService::new(
        [("k1".to_string(), [7u8; 32]), ("k2".to_string(), [8u8; 32])],
        "k2",
        "daridanke",
    )
    .unwrap();
    assert!(rotated.verify(&old_token, NOW + 1).is_ok());
    let fresh = issue(&rotated);
    let header: serde_json::Value =
        serde_json::from_slice(&B64.decode(&parts(&fresh)[0]).unwrap()).unwrap();
    assert_eq!(header["kid"], "k2");
    // kid lama dicabut -> token lama ditolak
    let revoked = TokenService::new([("k2".to_string(), [8u8; 32])], "k2", "daridanke").unwrap();
    assert_eq!(
        revoked.verify(&old_token, NOW + 1),
        Err(TokenError::Invalid)
    );
}

#[test]
fn every_issued_token_has_a_unique_jti() {
    let s = svc();
    assert_ne!(
        s.verify(&issue(&s), NOW).unwrap().jti,
        s.verify(&issue(&s), NOW).unwrap().jti
    );
}

#[test]
fn service_requires_the_current_key() {
    assert!(TokenService::new([("k1".to_string(), [7u8; 32])], "k9", "daridanke").is_err());
}

#[test]
fn keys_parse_from_env_style_values_without_leaking() {
    let seed = base64::engine::general_purpose::STANDARD.encode([5u8; 32]);
    let s = TokenService::from_spec(&format!("k1:{seed}"), "k1", "daridanke").unwrap();
    assert!(s.verify(&issue(&s), NOW + 1).is_ok());
    for (spec, cur) in [
        ("", "k1"),
        ("k1:%%%", "k1"),
        ("k1:AAAA", "k1"),
        ("tanpa-titik-dua", "k1"),
        (&format!("k1:{seed}"), "k2"),
    ] {
        let err = TokenService::from_spec(spec, cur, "daridanke")
            .err()
            .expect("harus gagal")
            .to_string();
        assert!(
            err.contains("JWT_SIGNING_KEYS") || err.contains("JWT_CURRENT_KID"),
            "{err}"
        );
        assert!(!err.contains(&seed));
    }
    assert!(!format!("{s:?}").contains(&seed));
}

#[test]
fn refresh_tokens_are_opaque_256_bit_and_stored_as_sha256() {
    let (raw, hash) = generate_refresh_token();
    assert_eq!(B64.decode(&raw).unwrap().len(), 32, "256 bit");
    assert_eq!(hash.len(), 32);
    assert_eq!(hash, hash_refresh_token(&raw));
    assert_ne!(hash.as_slice(), raw.as_bytes());
    let (raw2, hash2) = generate_refresh_token();
    assert_ne!(raw, raw2);
    assert_ne!(hash, hash2);
    // hash deterministik dan berbeda untuk input berbeda
    assert_ne!(hash_refresh_token("a"), hash_refresh_token("b"));
}

//! Change auth-rbac-isolation, tugas 1.1: kebijakan dan hash password (C10; FRD SEC-01).

use services::password::{check_policy, hash_password, verify_password, PolicyError};

const PEPPER: &[u8] = b"pepper-uji-bukan-rahasia";

/// auth-rbac-isolation-C10: argon2id m=65536 t=3 p=1, verifikasi gagal tanpa/dengan pepper lain.
#[test]
fn c10_hash_uses_argon2id_parameters_and_requires_the_pepper() {
    let hash = hash_password(PEPPER, "Uji-Pass-2026!").unwrap();
    assert!(
        hash.starts_with("$argon2id$v=19$m=65536,t=3,p=1$"),
        "format hash: {hash}"
    );
    assert!(
        !hash.contains("Uji-Pass-2026!"),
        "password tidak boleh tersimpan polos"
    );
    assert!(verify_password(PEPPER, &hash, "Uji-Pass-2026!"));
    assert!(
        !verify_password(b"", &hash, "Uji-Pass-2026!"),
        "tanpa pepper gagal"
    );
    assert!(!verify_password(b"pepper-lain", &hash, "Uji-Pass-2026!"));
    assert!(!verify_password(PEPPER, &hash, "Uji-Pass-2026?"));
}

#[test]
fn each_hash_has_a_fresh_salt() {
    let a = hash_password(PEPPER, "Uji-Pass-2026!").unwrap();
    let b = hash_password(PEPPER, "Uji-Pass-2026!").unwrap();
    assert_ne!(a, b);
}

#[test]
fn verify_rejects_malformed_hashes_without_panicking() {
    for bad in ["", "argon2id$x", "$argon2id$", "bukan-hash"] {
        assert!(!verify_password(PEPPER, bad, "apa-saja-123"));
    }
}

#[test]
fn policy_requires_min_8_characters() {
    assert_eq!(check_policy("Abc1!xy"), Err(PolicyError::TooShort));
    assert_eq!(check_policy(""), Err(PolicyError::TooShort));
    assert_eq!(check_policy("Zq7!mNp2"), Ok(()));
    // dihitung per karakter, bukan per byte
    assert_eq!(check_policy("ñññññññ"), Err(PolicyError::TooShort));
    assert_eq!(check_policy("ññññññññ"), Ok(()));
}

#[test]
fn policy_rejects_common_passwords_case_insensitively() {
    for p in [
        "password",
        "Password",
        "12345678",
        "qwertyui",
        "PASSWORD123",
        "11111111",
        "iloveyou",
        "admin123",
    ] {
        assert_eq!(check_policy(p), Err(PolicyError::Common), "{p}");
    }
}

#[test]
fn policy_rejects_absurdly_long_input_to_protect_the_hasher() {
    assert_eq!(check_policy(&"a".repeat(129)), Err(PolicyError::TooLong));
    assert_eq!(check_policy(&"aB3$".repeat(32)), Ok(()));
}

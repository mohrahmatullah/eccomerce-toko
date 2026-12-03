//! Password (FRD SEC-01): argon2id m=64 MB, t=3, p=1 dengan pepper dari env; kebijakan minimal 8 karakter,
//! bukan password umum. Satu implementasi dipakai API dan CLI.

use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};

/// SEC-01: minimal 8 karakter.
pub const MIN_PASSWORD_LEN: usize = 8;
/// [DERIVED] Batas atas agar input raksasa tidak membebani hasher (DoS).
pub const MAX_PASSWORD_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyError {
    TooShort,
    TooLong,
    Common,
}

/// Password yang paling sering bocor; dibandingkan tanpa memperhatikan huruf besar/kecil.
const COMMON: &[&str] = &[
    "password",
    "password1",
    "password123",
    "passw0rd",
    "12345678",
    "123456789",
    "1234567890",
    "123123123",
    "11111111",
    "00000000",
    "88888888",
    "qwertyui",
    "qwerty123",
    "qwertyuiop",
    "asdfghjk",
    "asdfghjkl",
    "iloveyou",
    "admin123",
    "administrator",
    "welcome1",
    "letmein1",
    "abc12345",
    "abcd1234",
    "11223344",
    "12341234",
    "87654321",
    "987654321",
    "rahasia123",
    "katasandi",
    "passwordku",
    "indonesia",
    "indonesia123",
    "sayangku",
    "bismillah",
    "superman",
    "football",
    "monkey123",
    "dragon123",
    "master123",
    "login123",
];

pub fn check_policy(password: &str) -> Result<(), PolicyError> {
    let len = password.chars().count();
    if len < MIN_PASSWORD_LEN {
        return Err(PolicyError::TooShort);
    }
    if len > MAX_PASSWORD_LEN {
        return Err(PolicyError::TooLong);
    }
    let lower = password.to_lowercase();
    if COMMON.contains(&lower.as_str()) {
        return Err(PolicyError::Common);
    }
    Ok(())
}

fn hasher(pepper: &[u8]) -> Result<Argon2<'_>, String> {
    let params = Params::new(65_536, 3, 1, None).map_err(|e| e.to_string())?;
    Argon2::new_with_secret(pepper, Algorithm::Argon2id, Version::V0x13, params)
        .map_err(|e| e.to_string())
}

/// String PHC (`$argon2id$v=19$m=65536,t=3,p=1$...`) dengan salt acak.
pub fn hash_password(pepper: &[u8], password: &str) -> Result<String, String> {
    hasher(pepper)?
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

/// Salah/rusak/pepper beda -> false (tidak pernah panik).
pub fn verify_password(pepper: &[u8], hash: &str, password: &str) -> bool {
    hasher(pepper).is_ok_and(|h| h.verify_password(password.as_bytes(), hash).is_ok())
}

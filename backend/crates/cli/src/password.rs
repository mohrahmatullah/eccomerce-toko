//! Hash password: argon2id m=64MB, t=3, p=1 dengan pepper dari env (FRD SEC-01).

use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};

use crate::CliError;

/// SEC-01: minimal 8 karakter.
pub const MIN_PASSWORD_LEN: usize = 8;

fn hasher(pepper: &[u8]) -> Result<Argon2<'_>, CliError> {
    let params = Params::new(65_536, 3, 1, None).map_err(|e| CliError::Internal(e.to_string()))?;
    Argon2::new_with_secret(pepper, Algorithm::Argon2id, Version::V0x13, params)
        .map_err(|e| CliError::Internal(e.to_string()))
}

/// Mengembalikan string PHC (`$argon2id$v=19$m=65536,t=3,p=1$...`).
pub fn hash_password(pepper: &[u8], password: &str) -> Result<String, CliError> {
    hasher(pepper)?
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| CliError::Internal(e.to_string()))
}

pub fn verify_password(pepper: &[u8], hash: &str, password: &str) -> bool {
    hasher(pepper).is_ok_and(|h| h.verify_password(password.as_bytes(), hash).is_ok())
}

//! Hash password untuk CLI: delegasi ke `services::password` (satu implementasi, FRD SEC-01).

use crate::CliError;

pub use services::password::{verify_password, MIN_PASSWORD_LEN};

/// Mengembalikan string PHC (`$argon2id$v=19$m=65536,t=3,p=1$...`).
pub fn hash_password(pepper: &[u8], password: &str) -> Result<String, CliError> {
    services::password::hash_password(pepper, password).map_err(CliError::Internal)
}

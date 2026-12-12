//! Perintah operator (bukan HTTP): `admin:create` dan, nanti, `jobs:run-once` (FRD §8.1).

mod admin_create;
mod error;
mod password;
mod sessions_revoke_all;

pub use admin_create::admin_create;
pub use error::CliError;
pub use password::{hash_password, verify_password, MIN_PASSWORD_LEN};
pub use sessions_revoke_all::sessions_revoke_all;

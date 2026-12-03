use sqlx::PgPool;
use uuid::Uuid;

use crate::{hash_password, CliError, MIN_PASSWORD_LEN};

const UNIQUE_VIOLATION: &str = "23505";

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    email.len() <= 254
        && !local.is_empty()
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Membuat SUPER_ADMIN pertama: `role=ADMIN`, `admin_role=SUPER_ADMIN`, status `ACTIVE`,
/// `totp_enabled=false` (TOTP disiapkan saat login pertama). Password tidak pernah dicatat.
pub async fn admin_create(
    pool: &PgPool,
    pepper: &[u8],
    email: &str,
    full_name: &str,
    password: &str,
) -> Result<Uuid, CliError> {
    if !valid_email(email) {
        return Err(CliError::Validation("Email tidak valid.".into()));
    }
    let name_len = full_name.chars().count();
    if !(2..=60).contains(&name_len) || full_name.chars().any(char::is_control) {
        return Err(CliError::Validation(
            "Nama harus 2-60 karakter tanpa karakter kontrol.".into(),
        ));
    }
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(CliError::Validation(format!(
            "Password minimal {MIN_PASSWORD_LEN} karakter."
        )));
    }

    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1::citext)")
            .bind(email)
            .fetch_one(pool)
            .await?;
    if exists {
        return Err(CliError::AlreadyExists);
    }

    let hash = hash_password(pepper, password)?;
    let id = Uuid::new_v4();
    let res = sqlx::query(
        "INSERT INTO users (id, role, admin_role, email, password_hash, full_name, status) \
         VALUES ($1, 'ADMIN', 'SUPER_ADMIN', $2::citext, $3, $4, 'ACTIVE')",
    )
    .bind(id)
    .bind(email)
    .bind(hash)
    .bind(full_name)
    .execute(pool)
    .await;
    match res {
        Ok(_) => Ok(id),
        // balapan dua operator: indeks unik email yang memutuskan
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some(UNIQUE_VIOLATION) => {
            Err(CliError::AlreadyExists)
        }
        Err(e) => Err(e.into()),
    }
}

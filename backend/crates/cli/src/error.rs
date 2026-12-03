/// Galat CLI dengan kode stabil yang sama dengan katalog galat API (design.md).
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("ALREADY_EXISTS: Data sudah ada.")]
    AlreadyExists,
    #[error("VALIDATION_ERROR: {0}")]
    Validation(String),
    #[error("INTERNAL_ERROR: {0}")]
    Internal(String),
}

impl CliError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::AlreadyExists => "ALREADY_EXISTS",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl From<sqlx::Error> for CliError {
    fn from(e: sqlx::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

use campus_domain::DomainError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("domain error: {0}")]
    Domain(#[from] DomainError),
    #[error("data integrity error: {0}")]
    Integrity(String),
}

impl From<DbError> for DomainError {
    fn from(value: DbError) -> Self {
        match value {
            DbError::NotFound => DomainError::not_found("record"),
            DbError::Conflict(message) => DomainError::conflict(message),
            DbError::Domain(err) => err,
            other => DomainError::Internal(other.to_string()),
        }
    }
}

pub type DbResult<T> = Result<T, DbError>;

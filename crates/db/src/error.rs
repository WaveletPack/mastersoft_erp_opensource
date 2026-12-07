use campus_domain::DomainError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("record not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("domain rule failed: {0}")]
    Domain(#[from] DomainError),
    #[error("data integrity error: {0}")]
    Integrity(String),
}

impl DbError {
    /// Maps a unique-violation into a friendly conflict.
    pub fn from_sqlx(err: sqlx::Error, entity: &str) -> Self {
        if let sqlx::Error::Database(db) = &err
            && db.code().as_deref() == Some("23505")
        {
            return DbError::Conflict(format!("{entity} already exists"));
        }
        if let sqlx::Error::RowNotFound = err {
            return DbError::NotFound;
        }
        DbError::Sqlx(err)
    }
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

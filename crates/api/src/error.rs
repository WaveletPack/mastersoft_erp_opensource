//! Unified API error type.
//!
//! Compiles on client and server. Server-only conversions (database errors)
//! are gated behind the `server` feature.

use campus_domain::DomainError;
use std::collections::BTreeMap;

use crate::dto::ApiErrorBody;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("not signed in")]
    Unauthorized,
    #[error("permission denied")]
    Forbidden,
    #[error("too many attempts; try again later")]
    RateLimited,
    #[error("not found")]
    NotFound,
    #[error("validation failed: {field}: {message}")]
    Validation { field: String, message: String },
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Conflict(String),
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[cfg(feature = "server")]
    #[error("database error")]
    Database(#[from] campus_db::DbError),
    #[cfg(feature = "server")]
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl ApiError {
    pub fn validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            field: field.into(),
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }

    pub fn status_code(&self) -> u16 {
        match self {
            Self::Unauthorized => 401,
            Self::Forbidden => 403,
            Self::RateLimited => 429,
            Self::NotFound => 404,
            Self::Validation { .. } => 422,
            Self::BadRequest(_) => 400,
            Self::Conflict(_) => 409,
            Self::Domain(err) => match err {
                DomainError::Validation { .. } => 422,
                DomainError::NotFound { .. } => 404,
                DomainError::Conflict { .. } | DomainError::SyncConflict(_) => 409,
                DomainError::Forbidden(_) => 403,
                DomainError::RateLimited { .. } => 429,
                _ => 500,
            },
            #[cfg(feature = "server")]
            Self::Database(_) | Self::Sqlx(_) => 500,
            Self::Internal(_) => 500,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::RateLimited => "rate_limited",
            Self::NotFound => "not_found",
            Self::Validation { .. } => "validation_error",
            Self::BadRequest(_) => "bad_request",
            Self::Conflict(_) => "conflict",
            Self::Domain(err) => err.code(),
            #[cfg(feature = "server")]
            Self::Database(_) | Self::Sqlx(_) => "database_error",
            Self::Internal(_) => "internal",
        }
    }

    /// Message safe to show to end users.
    pub fn public_message(&self) -> String {
        match self {
            Self::Internal(_) => "Something went wrong. Please try again.".into(),
            #[cfg(feature = "server")]
            Self::Database(_) | Self::Sqlx(_) => "A storage error occurred.".into(),
            other => other.to_string(),
        }
    }

    pub fn body(&self) -> ApiErrorBody {
        let mut fields = BTreeMap::new();
        if let Self::Validation { field, message } = self {
            fields.insert(field.clone(), message.clone());
        }
        if let Self::Domain(DomainError::Validation { field, message }) = self {
            fields.insert(field.clone(), message.clone());
        }
        ApiErrorBody {
            code: self.code().to_string(),
            message: self.public_message(),
            fields,
        }
    }
}

impl From<ApiError> for dioxus::prelude::ServerFnError {
    fn from(value: ApiError) -> Self {
        dioxus::prelude::ServerFnError::ServerError {
            message: value.public_message(),
            code: value.status_code(),
            details: serde_json::to_value(value.body()).ok(),
        }
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(value: serde_json::Error) -> Self {
        Self::Internal(value.to_string())
    }
}

impl From<std::io::Error> for ApiError {
    fn from(value: std::io::Error) -> Self {
        Self::Internal(value.to_string())
    }
}

#[cfg(feature = "server")]
impl From<csv::Error> for ApiError {
    fn from(value: csv::Error) -> Self {
        Self::Internal(value.to_string())
    }
}

#[cfg(feature = "server")]
impl From<rust_xlsxwriter::XlsxError> for ApiError {
    fn from(value: rust_xlsxwriter::XlsxError) -> Self {
        Self::Internal(value.to_string())
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Parses the structured body from a server function error string.
pub fn parse_server_fn_error(error: &str) -> Option<ApiErrorBody> {
    serde_json::from_str::<ApiErrorBody>(error).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_and_codes_are_stable() {
        assert_eq!(ApiError::Unauthorized.status_code(), 401);
        assert_eq!(ApiError::Forbidden.code(), "forbidden");
        assert_eq!(ApiError::RateLimited.status_code(), 429);
        assert_eq!(ApiError::validation("email", "invalid").status_code(), 422);
    }

    #[test]
    fn body_exposes_field_errors() {
        let body = ApiError::validation("phone", "must be 10 digits").body();
        assert_eq!(body.code, "validation_error");
        assert_eq!(body.fields["phone"], "must be 10 digits");
    }

    #[test]
    fn internal_messages_are_redacted() {
        let error = ApiError::Internal("secret details".into());
        assert!(!error.public_message().contains("secret"));
    }
}

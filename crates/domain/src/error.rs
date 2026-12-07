//! Domain errors. Every variant carries a stable machine code so the API can
//! return a consistent envelope and the UI can map errors to fields.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DomainError {
    #[error("validation failed for {field}: {message}")]
    Validation { field: String, message: String },
    #[error("not found: {entity}")]
    NotFound { entity: String },
    #[error("conflict: {message}")]
    Conflict { message: String },
    #[error("invalid state transition from {from} to {to}")]
    InvalidTransition { from: String, to: String },
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("rate limited, retry after {retry_after_seconds}s")]
    RateLimited { retry_after_seconds: u64 },
    #[error("too many records: {0}")]
    TooLarge(String),
    #[error("arithmetic overflow")]
    Overflow,
    #[error("conflict detected: {0}")]
    SyncConflict(String),
    #[error("internal domain error: {0}")]
    Internal(String),
}

impl DomainError {
    /// A validation error not tied to a specific form field.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            field: "form".into(),
            message: message.into(),
        }
    }

    /// A validation error for a specific form field.
    pub fn field_validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            field: field.into(),
            message: message.into(),
        }
    }

    pub fn not_found(entity: impl Into<String>) -> Self {
        Self::NotFound {
            entity: entity.into(),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict {
            message: message.into(),
        }
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(message.into())
    }

    /// Stable machine-readable code for API clients.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation { .. } => "validation_error",
            Self::NotFound { .. } => "not_found",
            Self::Conflict { .. } => "conflict",
            Self::InvalidTransition { .. } => "invalid_transition",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::RateLimited { .. } => "rate_limited",
            Self::TooLarge(_) => "too_large",
            Self::Overflow => "overflow",
            Self::SyncConflict(_) => "sync_conflict",
            Self::Internal(_) => "internal",
        }
    }
}

impl From<uuid::Error> for DomainError {
    fn from(_: uuid::Error) -> Self {
        Self::Validation {
            field: "id".into(),
            message: "invalid identifier".into(),
        }
    }
}

impl From<std::num::ParseIntError> for DomainError {
    fn from(_: std::num::ParseIntError) -> Self {
        Self::Validation {
            field: "number".into(),
            message: "invalid number".into(),
        }
    }
}

impl From<chrono::ParseError> for DomainError {
    fn from(_: chrono::ParseError) -> Self {
        Self::Validation {
            field: "date".into(),
            message: "invalid date".into(),
        }
    }
}

/// A short user-facing message for form display.
pub fn field_messages(error: &DomainError) -> Vec<(String, String)> {
    match error {
        DomainError::Validation { field, message } => {
            vec![(field.clone(), message.clone())]
        }
        DomainError::Conflict { message } => vec![("form".into(), message.clone())],
        other => vec![("form".into(), other.to_string())],
    }
}

pub type DomainResult<T> = Result<T, DomainError>;

/// JSON error envelope shared by every server function.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl From<&DomainError> for ApiErrorBody {
    fn from(error: &DomainError) -> Self {
        Self {
            code: error.code().to_string(),
            message: error.to_string(),
            fields: field_messages(error)
                .into_iter()
                .map(|(field, message)| FieldError { field, message })
                .collect(),
        }
    }
}

impl fmt::Display for ApiErrorBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(DomainError::Unauthorized.code(), "unauthorized");
        assert_eq!(
            DomainError::field_validation("email", "invalid").code(),
            "validation_error"
        );
    }

    #[test]
    fn envelope_exposes_field_errors() {
        let err = DomainError::field_validation("phone", "must be 10 digits");
        let body = ApiErrorBody::from(&err);
        assert_eq!(body.code, "validation_error");
        assert_eq!(body.fields[0].field, "phone");
    }
}

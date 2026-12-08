//! Server functions grouped by module.

pub mod access;
pub mod accounting;
pub mod accreditation;
pub mod admissions;
pub mod auth;
pub mod data;
pub mod documents;
pub mod events;
pub mod fees;
pub mod helpdesk;
pub mod hostel;
pub mod hr;
pub mod inventory;
pub mod leaves;
pub mod library;
pub mod lms;
pub mod obe;
pub mod online_exams;
pub mod payroll;
pub mod placement;
pub mod platform;
pub mod question_papers;
pub mod reports;
pub mod setup;
pub mod teaching;
pub mod timetable;
pub mod transport;
pub mod users;

use dioxus::prelude::ServerFnError;

use crate::error::ApiError;

/// Converts any API-convertible error into a `ServerFnError` so `?` works in
/// server-function bodies.
pub(crate) fn api_err(error: impl Into<ApiError>) -> ServerFnError {
    ServerFnError::from(error.into())
}

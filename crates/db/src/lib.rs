//! SQLx persistence layer for CampusRS.
//!
//! Every repository function takes an explicit tenant id (or a tenant-scoped
//! transaction) and filters on it in SQL. Postgres row-level security is a
//! second line of defence.

#![allow(clippy::too_many_arguments)] // repository functions mirror SQL statements
#![allow(clippy::type_complexity)]

pub mod academic;
pub mod access;
pub mod accounting;
pub mod accreditation;
pub mod admissions;
pub mod attachments;
pub mod attendance;
pub mod audit;
pub mod auth;
pub mod dashboard;
pub mod directory;
pub mod error;
pub mod exams;
pub mod fees;
pub mod helpdesk;
pub mod hostel;
pub mod hr;
pub mod idempotency;
pub mod inventory;
pub mod jobs;
pub mod leaves;
pub mod library;
pub mod lms;
pub mod notifications;
pub mod obe;
pub mod offline;
pub mod online_exams;
pub mod operations;
pub mod placement;
pub mod pool;
pub mod privacy;
pub mod push;
pub mod question_papers;
pub mod reports;
pub mod seed;
pub mod students;
pub mod tenant;
pub mod timetable;
pub mod transport;
pub mod users;

pub use error::{DbError, DbResult};
pub use pool::Db;
pub use tenant::TenantTx;

/// Escapes a user-supplied search term for use inside a SQL `ILIKE` pattern.
/// The SQL must use `ESCAPE '\'`.
pub fn like_pattern(query: &str) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("50%_off"), "%50\\%\\_off%");
        assert_eq!(like_pattern("a\\b"), "%a\\\\b%");
    }
}

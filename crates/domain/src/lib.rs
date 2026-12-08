//! Pure business logic and shared types for CampusRS.
//!
//! This crate performs no I/O: no database, network, filesystem or clock
//! access. Everything that needs the outside world receives it as an argument.

pub mod admissions;
pub mod assessment;
pub mod attendance;
pub mod error;
pub mod exams;
pub mod fees;
pub mod ids;
pub mod library;
pub mod money;
pub mod obe;
pub mod pagination;
pub mod payroll;
pub mod question_papers;
pub mod rbac;
pub mod timetable;

pub use error::{DomainError, DomainResult};
pub use ids::{EntityId, TenantId, new_id};
pub use money::{BasisPoints, Money};
pub use pagination::{Page, PageRequest, SortSpec};

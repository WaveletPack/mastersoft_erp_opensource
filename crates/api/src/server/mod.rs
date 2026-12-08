//! Server-side runtime services for CampusRS.

pub mod accounting;
pub mod accreditation;
pub mod admissions;
pub mod auth;
pub mod bootstrap;
pub mod config;
pub mod crypto;
pub mod documents;
pub mod helpdesk;
pub mod hostel;
pub mod jobs;
pub mod library;
pub mod notifications;
pub mod obe;
pub mod office;
pub mod online_exams;
pub mod payments;
pub mod payroll;
pub mod placement;
pub mod reports;
pub mod request;
pub mod s3;
pub mod setup;
pub mod state;
pub mod storage;
pub mod sync;
pub mod timetable;
pub mod totp;
pub mod transport;
pub mod users;
pub mod web_push;

pub use bootstrap::bootstrap;
pub use config::Config;
pub use state::{AppState, init_state, state};

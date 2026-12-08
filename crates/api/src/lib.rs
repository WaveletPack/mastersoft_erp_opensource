//! API layer for CampusRS.
//!
//! Server functions are declared with Dioxus' `#[server]` macro so the same
//! typed signature is available to the UI on every target. The bodies are
//! compiled only for the server feature and delegate to the `server` module.

pub mod dto;
pub mod error;

#[cfg(feature = "server")]
pub mod server;

pub mod server_fns;

pub use dto::*;
pub use error::ApiError;

pub use server_fns::{
    access::*, accounting::*, accreditation::*, admissions::*, auth::*, data::*, documents::*,
    events::*, fees::*, helpdesk::*, hostel::*, hr::*, inventory::*, leaves::*, library::*, lms::*,
    obe::*, online_exams::*, payroll::*, placement::*, platform::*, question_papers::*, reports::*,
    setup::*, teaching::*, timetable::*, transport::*, users::*,
};

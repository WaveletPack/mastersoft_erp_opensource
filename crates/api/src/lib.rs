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

pub use dto::{ListResponse, SessionUser};
pub use error::ApiError;

#[cfg(feature = "server")]
pub use server_fns::*;

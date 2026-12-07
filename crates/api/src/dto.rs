//! Plain-data request/response types shared by client and server.

use serde::{Deserialize, Serialize};

/// Standard list envelope returned by server functions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    pub total: Option<i64>,
}

//! Shared request/response types. Compiled for both client and server, so
//! they must not reference server-only crates.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Signed-in user as seen by the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUser {
    pub user_id: String,
    pub institution_id: String,
    pub institution_name: String,
    pub institution_slug: String,
    pub email: String,
    pub display_name: String,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub is_super_admin: bool,
    pub must_change_password: bool,
    pub totp_enabled: bool,
    /// Present only for native clients that use bearer tokens.
    pub session_token: Option<String>,
    /// Name of the administrator impersonating this user, if any.
    pub impersonating: Option<String>,
}

impl SessionUser {
    pub fn can(&self, permission: &str) -> bool {
        self.is_super_admin || self.permissions.iter().any(|p| p == permission)
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    pub totp_code: Option<String>,
    pub remember_me: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionListEntry {
    pub id: String,
    pub kind: String,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    pub last_seen_at: String,
    pub expires_at: String,
    pub impersonated: bool,
}

/// Generic list envelope with keyset pagination.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    pub total: Option<i64>,
}

impl<T> ListResponse<T> {
    pub fn new(items: Vec<T>, next_cursor: Option<String>, total: Option<i64>) -> Self {
        Self { items, next_cursor, total }
    }
}

/// Error envelope returned through `ServerFnError::ServerError.details`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
}

/// Dashboard summary for the current role.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub students_total: i64,
    pub students_active: i64,
    pub staff_total: i64,
    pub admissions_open: i64,
    pub fee_billed_minor: i64,
    pub fee_collected_minor: i64,
    pub fee_outstanding_minor: i64,
    pub overdue_invoices: i64,
    pub attendance_today_bp: Option<i32>,
    pub library_issued: i64,
    pub open_tickets: i64,
    pub unread_notifications: i64,
    pub upcoming_exams: i64,
    pub collection_trend: Vec<TrendPoint>,
    pub admission_funnel: Vec<FunnelStage>,
    pub attendance_heatmap: Vec<HeatmapCell>,
    pub recent_activity: Vec<ActivityItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendPoint {
    pub label: String,
    pub value: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunnelStage {
    pub stage: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeatmapCell {
    pub date: String,
    pub value: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityItem {
    pub title: String,
    pub detail: String,
    pub kind: String,
    pub at: String,
}

/// Saved list filters for the report builder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavedReport {
    pub id: String,
    pub name: String,
    pub module: String,
    pub filters: serde_json::Value,
    pub columns: Vec<String>,
    pub is_shared: bool,
}

/// Result of a sync push from an offline client.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncPushResult {
    pub accepted: Vec<String>,
    pub conflicts: Vec<SyncConflict>,
    pub server_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConflict {
    pub id: String,
    pub entity: String,
    pub entity_id: String,
    pub field: String,
    pub local_value: serde_json::Value,
    pub remote_value: serde_json::Value,
    pub local_version: i64,
    pub remote_version: i64,
}

/// An outbox row from a native or web client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncOperation {
    pub id: String,
    pub entity: String,
    pub operation: String,
    pub payload: serde_json::Value,
    pub client_version: i64,
}

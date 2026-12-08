//! Shared request/response types. Compiled for client and server, so they must
//! not reference server-only crates.

use serde::{Deserialize, Serialize};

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
    /// Id of the administrator impersonating this user, if any.
    pub impersonating: Option<String>,
}

impl SessionUser {
    pub fn can(&self, permission: &str) -> bool {
        self.is_super_admin
            || self.permissions.iter().any(|p| p == permission)
            || self.permissions.iter().any(|p| p == "*")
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

/// Generic list envelope with keyset/offset pagination.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    pub total: Option<i64>,
}

impl<T> ListResponse<T> {
    pub fn new(items: Vec<T>, next_cursor: Option<String>, total: Option<i64>) -> Self {
        Self {
            items,
            next_cursor,
            total,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub fields: std::collections::BTreeMap<String, String>,
}

// ------------------------------------------------------------------ dashboard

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

// ------------------------------------------------------------------- students

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentListItem {
    pub id: String,
    pub admission_number: String,
    pub roll_number: Option<String>,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub program_name: Option<String>,
    pub section_name: Option<String>,
    pub batch_name: Option<String>,
    pub category: String,
    pub admitted_on: Option<chrono::NaiveDate>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StudentQuery {
    pub query: Option<String>,
    pub status: Option<String>,
    pub program_id: Option<String>,
    pub section_id: Option<String>,
    pub batch_id: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentDetail {
    pub id: String,
    pub admission_number: String,
    pub roll_number: Option<String>,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub date_of_birth: Option<chrono::NaiveDate>,
    pub gender: Option<String>,
    pub category: String,
    pub status: String,
    pub admitted_on: Option<chrono::NaiveDate>,
    pub program_id: Option<String>,
    pub program_name: Option<String>,
    pub batch_name: Option<String>,
    pub section_name: Option<String>,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub address: serde_json::Value,
    pub photo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewStudentInput {
    pub full_name: String,
    pub admission_number: String,
    pub roll_number: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub date_of_birth: Option<chrono::NaiveDate>,
    pub gender: Option<String>,
    pub category: Option<String>,
    pub program_id: Option<String>,
    pub batch_id: Option<String>,
    pub section_id: Option<String>,
    pub guardian_name: Option<String>,
    pub guardian_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupOption {
    pub id: String,
    pub label: String,
}

// ----------------------------------------------------------------------- fees

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvoiceListItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub invoice_number: String,
    pub installment_label: String,
    pub issued_on: chrono::NaiveDate,
    pub due_on: chrono::NaiveDate,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectPaymentInput {
    pub invoice_id: String,
    pub amount_minor: i64,
    pub method: String,
    pub reference: Option<String>,
    pub notes: Option<String>,
    /// Client-generated id for offline idempotency.
    pub client_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub payment_id: String,
    pub receipt_number: String,
    pub invoice_number: String,
    pub student_name: String,
    pub amount_minor: i64,
    pub method: String,
    pub paid_at: String,
    pub remaining_minor: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DuesSummaryView {
    pub billed_minor: i64,
    pub collected_minor: i64,
    pub outstanding_minor: i64,
    pub overdue_minor: i64,
    pub students_with_dues: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaymentListItem {
    pub id: String,
    pub receipt_number: String,
    pub student_name: String,
    pub invoice_number: Option<String>,
    pub amount_minor: i64,
    pub method: String,
    pub status: String,
    pub paid_at: String,
}

// ----------------------------------------------------------------- attendance

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSessionItem {
    pub id: String,
    pub section_id: String,
    pub section_name: String,
    pub subject_id: String,
    pub subject_name: String,
    pub faculty_name: Option<String>,
    pub session_date: chrono::NaiveDate,
    pub slot_start: i16,
    pub slot_end: i16,
    pub status: String,
    pub marked: i64,
    pub total_students: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RosterItem {
    pub student_id: String,
    pub admission_number: String,
    pub full_name: String,
    pub mark: Option<String>,
    pub remarks: Option<String>,
}

// ---------------------------------------------------------------------- exams

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamEventItem {
    pub id: String,
    pub name: String,
    pub subject_name: String,
    pub exam_date: chrono::NaiveDate,
    pub max_marks: i32,
    pub exam_type: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkRosterItem {
    pub student_id: String,
    pub admission_number: String,
    pub full_name: String,
    pub obtained: Option<f64>,
    pub moderated: Option<f64>,
    pub max_marks: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultListItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub term_name: String,
    pub sgpa_hundredths: Option<i32>,
    pub cgpa_hundredths: Option<i32>,
    pub status: String,
    pub published_at: Option<String>,
}

// ------------------------------------------------------------- notifications

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub title: String,
    pub body: String,
    pub category: String,
    pub link: Option<String>,
    pub read: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditItem {
    pub id: i64,
    pub actor_name: Option<String>,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub ip: Option<String>,
    pub occurred_at: String,
}

// ------------------------------------------------------- generic module view

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleRecord {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub status: String,
    pub meta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleOverview {
    pub module: String,
    pub title: String,
    pub count: i64,
    pub records: Vec<ModuleRecord>,
}

// ---------------------------------------------------------------- saved data

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavedReport {
    pub id: String,
    pub name: String,
    pub module: String,
    pub filters: serde_json::Value,
    pub columns: Vec<String>,
    pub is_shared: bool,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncOperation {
    pub id: String,
    pub entity: String,
    pub operation: String,
    pub payload: serde_json::Value,
    pub client_version: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncPushResult {
    pub accepted: Vec<String>,
    pub conflicts: Vec<SyncConflict>,
    pub server_time: String,
}

/// A role row for the RBAC editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleListItem {
    pub id: String,
    pub name: String,
    pub label: String,
    pub is_system: bool,
    pub permission_count: i64,
}

/// One timetable slot rendered in the weekly grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimetableItem {
    pub id: String,
    pub section_id: String,
    pub section_name: String,
    pub subject_id: String,
    pub subject_name: String,
    pub faculty_user_id: String,
    pub faculty_name: String,
    pub room_name: Option<String>,
    pub weekday: i16,
    pub start_minute: i16,
    pub end_minute: i16,
}

/// New timetable slot. The server rejects faculty/room/section clashes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TimetableInput {
    pub section_id: String,
    pub subject_id: String,
    pub faculty_user_id: String,
    pub room_id: Option<String>,
    pub term_id: Option<String>,
    pub weekday: i16,
    pub start_minute: i16,
    pub end_minute: i16,
    pub subject_name: Option<String>,
}

/// A user row in the administration screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserListItem {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub phone: Option<String>,
    pub status: String,
    pub is_super_admin: bool,
    pub roles: String,
    pub last_login_at: Option<String>,
    pub created_at: String,
}

/// Payload for creating a user from the admin screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateUserInput {
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub role_id: Option<String>,
}

/// An admission cycle shown in the admissions workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmissionCycleItem {
    pub id: String,
    pub name: String,
    pub program_name: String,
    pub academic_year: String,
    pub opens_on: chrono::NaiveDate,
    pub closes_on: chrono::NaiveDate,
    pub status: String,
    pub applicant_count: i64,
}

/// An applicant row with merit data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicantItem {
    pub id: String,
    pub application_no: String,
    pub full_name: String,
    pub email: String,
    pub category: String,
    pub status: String,
    pub academic_bp: i32,
    pub entrance_score: Option<i32>,
    pub interview_score: Option<i32>,
    pub merit_score_bp: Option<i32>,
    pub merit_rank: Option<i32>,
    /// Answers to the configurable application fields, as (key, value).
    pub custom_fields: Vec<(String, String)>,
}

/// Outcome of a bulk CSV import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub created: i64,
    pub skipped: i64,
    pub errors: Vec<String>,
}

/// One row in an academic setup table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupRow {
    pub id: String,
    pub primary: String,
    pub secondary: String,
    pub meta: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryBookItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub isbn: Option<String>,
    pub category: Option<String>,
    pub copies_total: i64,
    pub copies_available: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryCopyItem {
    pub id: String,
    pub barcode: String,
    pub accession_no: String,
    pub status: String,
    pub book_title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryLoanItem {
    pub id: String,
    pub copy_id: String,
    pub barcode: String,
    pub book_title: String,
    pub member_name: String,
    pub card_no: String,
    pub issued_on: chrono::NaiveDate,
    pub due_on: chrono::NaiveDate,
    pub returned_on: Option<chrono::NaiveDate>,
    pub fine_minor: i64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryReturn {
    pub barcode: String,
    pub fine_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostelRoomItem {
    pub id: String,
    pub building_name: String,
    pub room_number: String,
    pub room_type: String,
    pub capacity: i16,
    pub occupied: i64,
    pub fee_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostelBedItem {
    pub id: String,
    pub bed_label: String,
    pub status: String,
    pub occupant_name: Option<String>,
    pub admission_number: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostelAllotmentItem {
    pub id: String,
    pub student_name: String,
    pub admission_number: String,
    pub room_number: String,
    pub bed_label: String,
    pub allotted_on: chrono::NaiveDate,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostelVisitorItem {
    pub id: String,
    pub student_name: String,
    pub visitor_name: String,
    pub relation: Option<String>,
    pub purpose: Option<String>,
    pub in_at: String,
    pub out_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HostelVisitorInput {
    pub student_id: String,
    pub visitor_name: String,
    pub relation: Option<String>,
    pub phone: Option<String>,
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportRouteItem {
    pub id: String,
    pub name: String,
    pub code: String,
    pub start_point: Option<String>,
    pub end_point: Option<String>,
    pub fee_minor: i64,
    pub is_active: bool,
    pub stops: i64,
    pub allocated: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportStopItem {
    pub id: String,
    pub name: String,
    pub sequence: i16,
    pub pickup_time: Option<String>,
    pub drop_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportAllocationItem {
    pub id: String,
    pub student_name: String,
    pub admission_number: String,
    pub route_name: String,
    pub stop_name: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayrollRunItem {
    pub id: String,
    pub period_start: chrono::NaiveDate,
    pub period_end: chrono::NaiveDate,
    pub pay_date: chrono::NaiveDate,
    pub status: String,
    pub gross_minor: i64,
    pub net_minor: i64,
    pub employees: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayslipItem {
    pub id: String,
    pub staff_name: String,
    pub employee_no: String,
    pub gross_minor: i64,
    pub total_deductions_minor: i64,
    pub net_minor: i64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpdeskTicketItem {
    pub id: String,
    pub subject: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub requester_name: Option<String>,
    pub assignee_name: Option<String>,
    pub sla_due_at: Option<String>,
    pub sla_breached: bool,
    pub message_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpdeskTicketDetail {
    pub id: String,
    pub subject: String,
    pub description: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub requester_name: Option<String>,
    pub assignee_name: Option<String>,
    pub sla_due_at: Option<String>,
    pub created_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpdeskMessageItem {
    pub id: String,
    pub author_name: Option<String>,
    pub body: String,
    pub is_internal: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementDriveItem {
    pub id: String,
    pub title: String,
    pub company_name: String,
    pub drive_date: chrono::NaiveDate,
    pub status: String,
    pub applications: i64,
    pub offers: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementApplicationItem {
    pub id: String,
    pub student_name: String,
    pub admission_number: String,
    pub status: String,
    pub current_round: Option<String>,
    pub offer_minor: Option<i64>,
    pub applied_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccreditationFrameworkItem {
    pub id: String,
    pub name: String,
    pub version: String,
    pub is_active: bool,
    pub entries: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccreditationDataItem {
    pub id: String,
    pub section: String,
    pub metric: String,
    pub academic_year: Option<String>,
    pub value: serde_json::Value,
    pub verified: bool,
    pub collected_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObeOutcomeItem {
    pub id: String,
    pub code: String,
    pub statement: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObeOutcomeSet {
    pub program_outcomes: Vec<ObeOutcomeItem>,
    pub course_outcomes: Vec<ObeOutcomeItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObeMappingItem {
    pub course_outcome_id: String,
    pub program_outcome_id: String,
    pub level: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObeAttainmentItem {
    pub course_outcome_id: String,
    pub attainment_bp: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObePoAttainmentItem {
    pub program_outcome_id: String,
    pub program_outcome_code: String,
    pub attainment_bp: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestionBankItem {
    pub id: String,
    pub question: String,
    pub kind: String,
    pub options: serde_json::Value,
    pub answer: serde_json::Value,
    pub marks: i32,
    pub difficulty: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuestionInput {
    pub subject_id: Option<String>,
    pub question: String,
    pub kind: String,
    pub options: Vec<String>,
    pub correct: Vec<u32>,
    pub marks: i32,
    pub difficulty: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamQuestionView {
    pub id: String,
    pub question: String,
    pub kind: String,
    pub options: Vec<String>,
    pub marks: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnlineExamItem {
    pub id: String,
    pub title: String,
    pub duration_minutes: i32,
    pub opens_at: String,
    pub closes_at: String,
    pub questions: Vec<ExamQuestionView>,
    pub attempts: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OnlineExamInput {
    pub title: String,
    pub duration_minutes: i32,
    pub opens_at: String,
    pub closes_at: String,
    pub question_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttemptView {
    pub id: String,
    pub online_exam_id: String,
    pub student_name: String,
    pub questions: Vec<ExamQuestionView>,
    pub answers: std::collections::BTreeMap<String, Vec<u32>>,
    pub score: Option<i32>,
    pub status: String,
    pub started_at: String,
    pub submitted_at: Option<String>,
    pub tab_switches: i32,
}

/// An online payment order handed to the checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentOrderView {
    pub order_id: String,
    pub amount_minor: i64,
    pub gateway: String,
    pub key_id: Option<String>,
    /// Sandbox checkouts return a ready-made payment id + signature so the
    /// flow can be exercised without a real gateway.
    pub sandbox_payment_id: Option<String>,
    pub sandbox_signature: Option<String>,
}

/// Account head in the chart of accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountHeadItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
}

/// Posted voucher summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoucherItem {
    pub id: String,
    pub voucher_number: String,
    pub voucher_date: String,
    pub narration: String,
    pub total_minor: i64,
    pub status: String,
    pub lines: i64,
}

/// One line of a voucher submitted from the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoucherLineInput {
    pub account_head_id: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub narration: Option<String>,
}

/// A trial-balance line for one account head.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalanceLine {
    pub account_head_id: String,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
}

/// Trial balance plus income/expense totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalance {
    pub lines: Vec<TrialBalanceLine>,
    pub total_debit_minor: i64,
    pub total_credit_minor: i64,
    pub income_minor: i64,
    pub expense_minor: i64,
    pub net_minor: i64,
}

/// A fee refund request with its payment details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeRefundItem {
    pub id: String,
    pub payment_id: String,
    pub receipt_number: String,
    pub student_name: String,
    pub amount_minor: i64,
    pub reason: String,
    pub status: String,
    pub created_at: String,
}

/// An open admission cycle shown on the public application form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicAdmissionCycle {
    pub id: String,
    pub name: String,
    pub program_name: String,
    pub closes_on: String,
}

/// Public application submission (no account required).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicApplicationInput {
    pub institution_code: String,
    pub cycle_id: String,
    pub full_name: String,
    pub email: String,
    pub phone: Option<String>,
    pub category: String,
    pub statement: Option<String>,
    /// Random per-form key so a retried submission returns the first
    /// application number instead of creating a duplicate.
    pub idempotency_key: Option<String>,
    /// Answers to the institution's configurable fields, keyed by field key.
    pub custom_fields: Vec<(String, String)>,
}

/// A student leave request in the approval queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudentLeaveItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub leave_type: String,
    pub starts_on: String,
    pub ends_on: String,
    pub days: i32,
    pub reason: String,
    pub status: String,
    pub decided_at: Option<String>,
    pub created_at: String,
}

/// An LMS assignment with its submission count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsAssignmentItem {
    pub id: String,
    pub course_id: String,
    pub course_title: String,
    pub title: String,
    pub instructions: String,
    pub due_at: Option<String>,
    pub max_marks: i32,
    pub submissions: i64,
}

/// A student's submission to an assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsSubmissionItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub content: Option<String>,
    pub submitted_at: String,
    pub marks: Option<i32>,
    pub feedback: Option<String>,
    pub graded_at: Option<String>,
}

/// A hostel outpass request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostelOutpassItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub reason: String,
    pub from_at: String,
    pub to_at: String,
    pub status: String,
    pub decided_at: Option<String>,
}

/// A mess plan with its active subscriber count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessPlanItem {
    pub id: String,
    pub name: String,
    pub monthly_minor: i64,
    pub is_active: bool,
    pub subscribers: i64,
}

/// A student's mess subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessSubscriptionItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub plan_name: String,
    pub monthly_minor: i64,
    pub starts_on: String,
    pub ends_on: Option<String>,
    pub status: String,
}

/// A transport vehicle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportVehicleItem {
    pub id: String,
    pub registration_no: String,
    pub capacity: i32,
    pub model: Option<String>,
    pub insurance_expiry: Option<String>,
    pub fitness_expiry: Option<String>,
}

/// A transport driver.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportDriverItem {
    pub id: String,
    pub name: String,
    pub phone: Option<String>,
    pub license_no: String,
    pub license_expiry: Option<String>,
}

/// A staff leave type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffLeaveTypeItem {
    pub id: String,
    pub name: String,
    pub code: String,
    pub annual_quota: i32,
    pub is_paid: bool,
}

/// A staff leave request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffLeaveItem {
    pub id: String,
    pub staff_id: String,
    pub staff_name: String,
    pub employee_no: String,
    pub leave_type: String,
    pub from_date: String,
    pub to_date: String,
    pub days: i32,
    pub reason: String,
    pub status: String,
    pub decided_at: Option<String>,
}

/// One day of staff attendance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffAttendanceItem {
    pub id: String,
    pub staff_id: String,
    pub staff_name: String,
    pub employee_no: String,
    pub attendance_date: String,
    pub status: String,
    pub check_in: Option<String>,
    pub check_out: Option<String>,
}

/// A course discussion thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsDiscussionItem {
    pub id: String,
    pub course_id: String,
    pub course_title: String,
    pub title: String,
    pub body: String,
    pub author: Option<String>,
    pub pinned: bool,
    pub replies: i64,
    pub created_at: String,
}

/// A reply on a discussion thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsReplyItem {
    pub id: String,
    pub discussion_id: String,
    pub body: String,
    pub author: Option<String>,
    pub created_at: String,
}

/// An LMS quiz with its attempt count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsQuizItem {
    pub id: String,
    pub course_id: String,
    pub course_title: String,
    pub title: String,
    pub question_count: i64,
    pub duration_minutes: i32,
    pub max_attempts: i16,
    pub opens_at: Option<String>,
    pub closes_at: Option<String>,
    pub attempts: i64,
}

/// One question entered in the quiz builder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsQuizQuestionInput {
    pub prompt: String,
    pub options: Vec<String>,
    pub correct: u32,
    pub marks: i32,
}

/// A question as shown to a student attempting the quiz (no answer key).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsQuizQuestionView {
    pub prompt: String,
    pub options: Vec<String>,
    pub marks: i32,
}

/// An in-progress quiz attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsQuizAttemptView {
    pub attempt_id: String,
    pub quiz_id: String,
    pub title: String,
    pub duration_minutes: i32,
    pub questions: Vec<LmsQuizQuestionView>,
}

/// A fee concession with its student and status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeConcessionItem {
    pub id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub name: String,
    pub kind: String,
    pub rate_bp: Option<i32>,
    pub fixed_minor: Option<i64>,
    pub scope: Option<String>,
    pub status: String,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
    pub created_at: String,
}

/// An event registration with its event and attendee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventRegistrationItem {
    pub id: String,
    pub event_id: String,
    pub event_title: String,
    pub starts_at: String,
    pub venue: Option<String>,
    pub user_name: String,
    pub registered_at: String,
    pub attended: bool,
}

/// An LMS course material (link or text note).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LmsMaterialItem {
    pub id: String,
    pub course_id: String,
    pub course_title: String,
    pub title: String,
    pub kind: String,
    pub url: Option<String>,
    pub body: Option<String>,
    pub created_at: String,
}

/// A stock level for an inventory item at a location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryStockItem {
    pub item_id: String,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub category: Option<String>,
    pub location: String,
    pub quantity: i64,
    pub reorder_level: i32,
    pub unit_cost_minor: i64,
}

/// An inventory movement with its item and actor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryMovementItem {
    pub id: String,
    pub item_id: String,
    pub item_name: String,
    pub sku: String,
    pub kind: String,
    pub quantity: i32,
    pub reference: Option<String>,
    pub actor: Option<String>,
    pub created_at: String,
}

/// A closed cash day with its reconciliation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashClosingItem {
    pub id: String,
    pub business_date: String,
    pub opening_minor: i64,
    pub collections_minor: i64,
    pub refunds_minor: i64,
    pub closing_minor: i64,
    pub counted_minor: Option<i64>,
    pub variance_minor: Option<i64>,
    pub closed_by_name: Option<String>,
    pub closed_at: Option<String>,
    pub notes: Option<String>,
}

/// A notification template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationTemplateItem {
    pub id: String,
    pub code: String,
    pub channel: String,
    pub locale: String,
    pub subject: String,
    pub body: String,
    pub is_active: bool,
    pub updated_at: String,
}

/// A recorded report export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportRunItem {
    pub id: String,
    pub module: Option<String>,
    pub format: String,
    pub status: String,
    pub row_count: Option<i32>,
    pub created_at: String,
    pub created_by_name: Option<String>,
}

/// A fee structure with its components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeStructureItem {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub program_id: Option<String>,
    pub program_name: Option<String>,
    pub academic_year_id: Option<String>,
    pub components: Vec<FeeComponentItem>,
    pub total_minor: i64,
    pub is_active: bool,
    pub invoices: i64,
}

/// One component of a fee structure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeComponentItem {
    pub name: String,
    pub amount_minor: i64,
}

/// A line item on a generated invoice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoiceLineItem {
    pub id: String,
    pub name: String,
    pub base_minor: i64,
    pub concession_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
}

/// One band of a grading scale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeBandItem {
    pub grade: String,
    pub min_bp: i32,
    pub max_bp: i32,
}

/// A grading scale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradingScaleItem {
    pub id: String,
    pub name: String,
    pub bands: Vec<GradeBandItem>,
    pub is_default: bool,
}

/// One weighted component of an exam scheme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeComponentItem {
    pub name: String,
    pub weight_bp: i32,
}

/// An exam scheme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamSchemeItem {
    pub id: String,
    pub name: String,
    pub program_id: Option<String>,
    pub program_name: Option<String>,
    pub grading_scale_id: Option<String>,
    pub components: Vec<SchemeComponentItem>,
    pub pass_percent_bp: i32,
    pub is_active: bool,
    pub events: i64,
}

/// A result course subject entry with its marks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultCourseItem {
    pub id: String,
    pub student_id: String,
    pub subject_name: String,
    pub grade: String,
    pub points: i16,
    pub percentage_bp: i32,
    pub is_pass: bool,
}

/// A revaluation request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevaluationItem {
    pub id: String,
    pub result_course_id: String,
    pub student_id: String,
    pub student_name: String,
    pub admission_number: String,
    pub subject_name: String,
    pub state: String,
    pub fee_minor: i64,
    pub reason: Option<String>,
    pub original_bp: Option<i32>,
    pub revised_bp: Option<i32>,
    pub requested_at: String,
    pub resolved_at: Option<String>,
}

/// A stored document attached to an entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentItem {
    pub id: String,
    pub owner_entity: String,
    pub owner_id: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub uploaded_by_name: Option<String>,
    pub created_at: String,
}

/// A stored document's bytes, base64 encoded for download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentData {
    pub file_name: String,
    pub content_type: String,
    pub data_base64: String,
}

/// A document on an applicant's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicantDocumentItem {
    pub id: String,
    pub applicant_id: String,
    pub kind: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

/// Seats and offers for one reservation category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatCategoryCount {
    pub category: String,
    pub seats: u32,
    pub offered: i64,
}

/// A cycle's seat matrix with live offer counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatMatrixItem {
    pub total: u32,
    pub open_seats: u32,
    pub categories: Vec<SeatCategoryCount>,
}

/// A staff leave balance for one leave type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffLeaveBalanceItem {
    pub staff_id: String,
    pub staff_name: String,
    pub employee_no: String,
    pub leave_type_id: String,
    pub leave_type: String,
    pub annual_quota: i32,
    pub approved_days: i64,
    pub pending_days: i64,
    /// -1 means unlimited (quota 0).
    pub remaining: i64,
}

/// The latest consent state for one purpose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsentItem {
    pub id: String,
    pub purpose: String,
    pub granted: bool,
    pub notes: Option<String>,
    pub recorded_at: String,
}

/// A book in the public library catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpacBookItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub isbn: Option<String>,
    pub category: Option<String>,
    pub copies_total: i64,
    pub copies_available: i64,
}

/// A configurable field on the public application form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicationFieldItem {
    pub id: String,
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub required: bool,
    pub options: Vec<String>,
    pub sort_order: i32,
    pub active: bool,
}

/// Create or update a configurable application-form field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicationFieldInput {
    pub id: Option<String>,
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub required: bool,
    pub options: Vec<String>,
    pub sort_order: i32,
}

// ------------------------------------------------------------ question papers

/// Institution-level question paper settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpSettingsItem {
    pub current_semester: String,
    pub upload_permission: bool,
    pub updated_at: String,
}

/// A subject in the paper-allocation overview with its workflow state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpNeededSubjectItem {
    pub needed_id: Option<String>,
    pub subject_id: String,
    pub subject_code: String,
    pub subject_name: String,
    pub program_name: Option<String>,
    pub degree_level: String,
    pub department_id: Option<String>,
    pub department_name: Option<String>,
    pub needed: bool,
    pub deadline: Option<String>,
    pub selected_by: Option<String>,
    pub locked: bool,
    pub assigned_locked: bool,
    pub expert_count: i64,
    pub assigned_count: i64,
}

/// A nominated faculty expert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpExpertItem {
    pub faculty_user_id: String,
    pub name: String,
    pub email: String,
    pub slot: i16,
    pub source: String,
}

/// A faculty member available for paper assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpFacultyOption {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub department_id: Option<String>,
    pub department_name: Option<String>,
    pub employment_type: String,
    pub assignment_count: i64,
}

/// A question paper assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpPaperItem {
    pub id: String,
    pub ref_no: String,
    pub subject_id: String,
    pub subject_code: String,
    pub subject_name: String,
    pub department_id: Option<String>,
    pub department_name: Option<String>,
    pub faculty_user_id: String,
    pub faculty_name: String,
    pub faculty_email: String,
    pub deadline: String,
    pub status: String,
    pub usage_status: String,
    pub semester: String,
    pub degree_level: String,
    pub paper_type: String,
    pub review: i16,
    pub file_name: Option<String>,
    pub file_size: Option<i64>,
    pub has_file: bool,
    pub submitted_at: Option<String>,
    pub used_session: Option<String>,
    pub used_at: Option<String>,
    pub created_at: String,
}

/// A scrutiny task for a board manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpScrutinyItem {
    pub id: String,
    pub paper_id: String,
    pub ref_no: String,
    pub subject_name: String,
    pub manager_user_id: String,
    pub manager_name: String,
    pub status: String,
    pub paper_file_name: Option<String>,
    pub file_name: Option<String>,
    pub notes: Option<String>,
    pub assigned_at: String,
    pub completed_at: Option<String>,
}

/// Counts for the paper report of the current semester.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpStatusSummaryItem {
    pub assigned: i64,
    pub uploaded: i64,
    pub completed: i64,
    pub in_scrutiny: i64,
    pub changes_completed: i64,
    pub cancelled: i64,
    pub used: i64,
    pub unused: i64,
}

/// Per-faculty paper load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpFacultyLoadItem {
    pub faculty_user_id: String,
    pub faculty_name: String,
    pub department_name: Option<String>,
    pub assigned: i64,
    pub completed: i64,
    pub used: i64,
}

/// Request to assign (or re-assign) faculty to a subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpAssignInput {
    pub subject_id: String,
    pub faculty_user_ids: Vec<String>,
    pub deadline: String,
    /// Cancels the subject's outstanding assignments before inserting.
    pub is_update: bool,
    /// Allows assignment without a locked expert selection.
    pub special: bool,
}

/// Question paper report: status counts and per-faculty load.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpReportItem {
    pub summary: QpStatusSummaryItem,
    pub faculty: Vec<QpFacultyLoadItem>,
}

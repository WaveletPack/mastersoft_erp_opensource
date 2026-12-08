//! Generic read-only module directory.
//!
//! Each module maps to a fixed table and column expressions. The mapping is a
//! static match, so no user input ever reaches the SQL text; values are bound.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DirectoryRecord {
    pub id: Uuid,
    pub title: String,
    pub subtitle: String,
    pub status: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModuleOverview {
    pub module: String,
    pub title: String,
    pub count: i64,
    pub records: Vec<DirectoryRecord>,
}

struct Spec {
    title: &'static str,
    table: &'static str,
    title_expr: &'static str,
    subtitle_expr: &'static str,
    status_expr: &'static str,
    order: &'static str,
}

fn spec(module: &str) -> Option<Spec> {
    let spec = match module {
        "students" => Spec {
            title: "Students",
            table: "students",
            title_expr: "full_name",
            subtitle_expr: "admission_number",
            status_expr: "status",
            order: "created_at",
        },
        "fees" => Spec {
            title: "Fee invoices",
            table: "fee_invoices",
            title_expr: "invoice_number",
            subtitle_expr: "installment_label",
            status_expr: "status || ' · ' || total_minor::text",
            order: "created_at",
        },
        "exams" => Spec {
            title: "Exam events",
            table: "exam_events",
            title_expr: "name",
            subtitle_expr: "exam_type",
            status_expr: "status",
            order: "exam_date",
        },
        "attendance" => Spec {
            title: "Attendance sessions",
            table: "attendance_sessions",
            title_expr: "session_date::text",
            subtitle_expr: "status",
            status_expr: "status",
            order: "session_date",
        },
        "results" => Spec {
            title: "Results",
            table: "results",
            title_expr: "coalesce(sgpa_hundredths::text, 'pending')",
            subtitle_expr: "status",
            status_expr: "status",
            order: "created_at",
        },
        "admissions" => Spec {
            title: "Admissions",
            table: "applicants",
            title_expr: "full_name",
            subtitle_expr: "application_no",
            status_expr: "status",
            order: "created_at",
        },
        "timetable" => Spec {
            title: "Timetable",
            table: "timetable_entries",
            title_expr: "'Slot ' || weekday || ' · ' || to_char(make_interval(mins => start_minute), 'HH24:MI')",
            subtitle_expr: "'Room ' || coalesce(room_id::text, 'unassigned')",
            status_expr: "'scheduled'",
            order: "start_minute",
        },
        "library" => Spec {
            title: "Library",
            table: "library_books",
            title_expr: "title",
            subtitle_expr: "author",
            status_expr: "coalesce(category, 'general')",
            order: "created_at",
        },
        "hostel" => Spec {
            title: "Hostel",
            table: "hostel_rooms",
            title_expr: "'Room ' || room_number",
            subtitle_expr: "room_type || ' · capacity ' || capacity",
            status_expr: "capacity::text",
            order: "room_number",
        },
        "transport" => Spec {
            title: "Transport",
            table: "transport_routes",
            title_expr: "name",
            subtitle_expr: "code",
            status_expr: "CASE WHEN is_active THEN 'active' ELSE 'inactive' END",
            order: "name",
        },
        "lms" => Spec {
            title: "Learning",
            table: "lms_courses",
            title_expr: "title",
            subtitle_expr: "left(description, 90)",
            status_expr: "'published'",
            order: "created_at",
        },
        "placement" => Spec {
            title: "Placement",
            table: "placement_drives",
            title_expr: "title",
            subtitle_expr: "drive_date::text",
            status_expr: "status",
            order: "drive_date",
        },
        "hr" => Spec {
            title: "Human Resources",
            table: "staff",
            title_expr: "employee_no",
            subtitle_expr: "designation",
            status_expr: "status",
            order: "created_at",
        },
        "payroll" => Spec {
            title: "Payroll",
            table: "payroll_runs",
            title_expr: "'Payroll ' || period_start || ' → ' || period_end",
            subtitle_expr: "status",
            status_expr: "status",
            order: "period_start",
        },
        "obe" => Spec {
            title: "Outcome-based Education",
            table: "obe_program_outcomes",
            title_expr: "code",
            subtitle_expr: "statement",
            status_expr: "'active'",
            order: "code",
        },
        "online_exams" => Spec {
            title: "Online Exams",
            table: "online_exams",
            title_expr: "title",
            subtitle_expr: "duration_minutes || ' minutes'",
            status_expr: "CASE WHEN now() BETWEEN opens_at AND closes_at THEN 'live' ELSE 'scheduled' END",
            order: "opens_at",
        },
        "accreditation" => Spec {
            title: "Accreditation",
            table: "accreditation_frameworks",
            title_expr: "name",
            subtitle_expr: "version",
            status_expr: "CASE WHEN is_active THEN 'active' ELSE 'archived' END",
            order: "created_at",
        },
        "helpdesk" => Spec {
            title: "Helpdesk",
            table: "helpdesk_tickets",
            title_expr: "subject",
            subtitle_expr: "category",
            status_expr: "status",
            order: "created_at",
        },
        "events" => Spec {
            title: "Events",
            table: "events",
            title_expr: "title",
            subtitle_expr: "coalesce(venue, '')",
            status_expr: "to_char(starts_at, 'DD Mon HH24:MI')",
            order: "starts_at",
        },
        "alumni" => Spec {
            title: "Alumni",
            table: "alumni_records",
            title_expr: "coalesce(degree, 'Alumnus')",
            subtitle_expr: "coalesce(current_company, '')",
            status_expr: "coalesce(designation, '')",
            order: "created_at",
        },
        "inventory" => Spec {
            title: "Inventory",
            table: "inventory_items",
            title_expr: "name",
            subtitle_expr: "sku",
            status_expr: "coalesce(category, 'general')",
            order: "name",
        },
        "users" => Spec {
            title: "Users",
            table: "users",
            title_expr: "display_name",
            subtitle_expr: "email",
            status_expr: "status",
            order: "created_at",
        },
        "roles" => Spec {
            title: "Roles",
            table: "roles",
            title_expr: "label",
            subtitle_expr: "name",
            status_expr: "CASE WHEN is_system THEN 'system' ELSE 'custom' END",
            order: "label",
        },
        "notifications" => Spec {
            title: "Notifications",
            table: "notifications",
            title_expr: "title",
            subtitle_expr: "category",
            status_expr: "CASE WHEN read_at IS NULL THEN 'unread' ELSE 'read' END",
            order: "created_at",
        },
        "reports" => Spec {
            title: "Reports",
            table: "saved_reports",
            title_expr: "name",
            subtitle_expr: "module",
            status_expr: "CASE WHEN is_shared THEN 'shared' ELSE 'private' END",
            order: "created_at",
        },
        "audit" => Spec {
            title: "Audit log",
            table: "audit_log",
            title_expr: "action",
            subtitle_expr: "entity",
            status_expr: "coalesce(entity_id, '')",
            order: "occurred_at",
        },
        _ => return None,
    };
    Some(spec)
}

/// Lists recent records for a module plus its total count.
pub async fn overview(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    limit: i64,
) -> DbResult<ModuleOverview> {
    let spec = spec(module).ok_or_else(|| {
        DbError::Domain(campus_domain::DomainError::not_found(format!(
            "module directory {module}"
        )))
    })?;
    let sql = format!(
        "SELECT id, ({})::text AS title, ({})::text AS subtitle, ({})::text AS status
         FROM {} WHERE institution_id = $1 ORDER BY {} DESC NULLS LAST LIMIT $2",
        spec.title_expr, spec.subtitle_expr, spec.status_expr, spec.table, spec.order
    );
    let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(&sql)
        .bind(tenant)
        .bind(limit.clamp(1, 200))
        .fetch_all(&mut *conn)
        .await?;
    let count_sql = format!(
        "SELECT count(*) FROM {} WHERE institution_id = $1",
        spec.table
    );
    let (count,): (i64,) = sqlx::query_as(&count_sql)
        .bind(tenant)
        .fetch_one(conn)
        .await?;
    Ok(ModuleOverview {
        module: module.to_string(),
        title: spec.title.to_string(),
        count,
        records: rows
            .into_iter()
            .map(|(id, title, subtitle, status)| DirectoryRecord {
                id,
                title,
                subtitle,
                status,
            })
            .collect(),
    })
}

/// Rows for report export, capped by `limit` (up to 5,000).
pub async fn export(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    limit: i64,
) -> DbResult<Vec<DirectoryRecord>> {
    let spec = spec(module).ok_or_else(|| {
        DbError::Domain(campus_domain::DomainError::not_found(format!(
            "module directory {module}"
        )))
    })?;
    let sql = format!(
        "SELECT id, ({})::text AS title, ({})::text AS subtitle, ({})::text AS status
         FROM {} WHERE institution_id = $1 ORDER BY {} DESC NULLS LAST LIMIT $2",
        spec.title_expr, spec.subtitle_expr, spec.status_expr, spec.table, spec.order
    );
    let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(&sql)
        .bind(tenant)
        .bind(limit.clamp(1, 5_000))
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, subtitle, status)| DirectoryRecord {
            id,
            title,
            subtitle,
            status,
        })
        .collect())
}

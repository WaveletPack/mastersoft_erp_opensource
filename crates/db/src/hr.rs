//! Staff, salary structures and payroll runs.

use chrono::NaiveDate;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StaffRow {
    pub id: Uuid,
    pub employee_no: String,
    pub designation: String,
    pub department_name: Option<String>,
    pub status: String,
    pub user_name: Option<String>,
}

pub async fn list_staff(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<StaffRow>> {
    sqlx::query_as::<_, StaffRow>(
        "SELECT s.id, s.employee_no, s.designation, d.name AS department_name, s.status,
                u.display_name AS user_name
         FROM staff s
         LEFT JOIN departments d ON d.id = s.department_id
         LEFT JOIN users u ON u.id = s.user_id
         WHERE s.institution_id = $1
         ORDER BY s.employee_no LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SalaryRow {
    pub staff_id: Uuid,
    pub staff_name: String,
    pub employee_no: String,
    pub earnings: Value,
    pub deductions: Value,
}

pub async fn active_salaries(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<SalaryRow>> {
    sqlx::query_as::<_, SalaryRow>(
        "SELECT ss.staff_id, coalesce(u.display_name, s.employee_no) AS staff_name,
                s.employee_no, ss.earnings, ss.deductions
         FROM salary_structures ss
         JOIN staff s ON s.id = ss.staff_id
         LEFT JOIN users u ON u.id = s.user_id
         WHERE ss.institution_id = $1 AND ss.is_active AND s.status = 'active'
         ORDER BY s.employee_no",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn latest_statutory(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Option<Value>> {
    let row: Option<(Value,)> = sqlx::query_as(
        "SELECT config FROM statutory_rules WHERE institution_id = $1
         ORDER BY effective_from DESC LIMIT 1",
    )
    .bind(tenant)
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|r| r.0))
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct PayrollRunRow {
    pub id: Uuid,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub pay_date: NaiveDate,
    pub status: String,
    pub totals: Value,
}

pub async fn list_runs(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<PayrollRunRow>> {
    sqlx::query_as::<_, PayrollRunRow>(
        "SELECT id, period_start, period_end, pay_date, status, totals
         FROM payroll_runs WHERE institution_id = $1
         ORDER BY period_start DESC LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 100))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn create_run(
    conn: &mut PgConnection,
    tenant: Uuid,
    period_start: NaiveDate,
    period_end: NaiveDate,
    pay_date: NaiveDate,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    if period_end < period_start {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "period_end",
                "must be after period_start",
            ),
        ));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO payroll_runs (institution_id, period_start, period_end, pay_date, processed_by)
         VALUES ($1,$2,$3,$4,$5) RETURNING id",
    )
    .bind(tenant)
    .bind(period_start)
    .bind(period_end)
    .bind(pay_date)
    .bind(actor)
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "payroll run"))?;
    Ok(id)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_payslip(
    conn: &mut PgConnection,
    tenant: Uuid,
    run_id: Uuid,
    staff_id: Uuid,
    gross_minor: i64,
    total_deductions_minor: i64,
    net_minor: i64,
    breakdown: &Value,
) -> DbResult<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO payslips
           (institution_id, payroll_run_id, staff_id, gross_minor, total_deductions_minor,
            net_minor, breakdown)
         VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(tenant)
    .bind(run_id)
    .bind(staff_id)
    .bind(gross_minor)
    .bind(total_deductions_minor)
    .bind(net_minor)
    .bind(breakdown)
    .fetch_one(conn)
    .await?;
    Ok(id)
}

pub async fn update_run(
    conn: &mut PgConnection,
    tenant: Uuid,
    run_id: Uuid,
    totals: &Value,
    status: &str,
) -> DbResult<()> {
    sqlx::query(
        "UPDATE payroll_runs SET totals = $3, status = $4, processed_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(run_id)
    .bind(totals)
    .bind(status)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn set_run_status(
    conn: &mut PgConnection,
    tenant: Uuid,
    run_id: Uuid,
    status: &str,
) -> DbResult<bool> {
    if !matches!(status, "approved" | "paid" | "cancelled") {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "status",
                "must be approved, paid or cancelled",
            ),
        ));
    }
    let result =
        sqlx::query("UPDATE payroll_runs SET status = $3 WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(run_id)
            .bind(status)
            .execute(conn)
            .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct PayslipRow {
    pub id: Uuid,
    pub staff_name: String,
    pub employee_no: String,
    pub gross_minor: i64,
    pub total_deductions_minor: i64,
    pub net_minor: i64,
    pub status: String,
}

pub async fn list_payslips(
    conn: &mut PgConnection,
    tenant: Uuid,
    run_id: Uuid,
) -> DbResult<Vec<PayslipRow>> {
    sqlx::query_as::<_, PayslipRow>(
        "SELECT p.id, coalesce(u.display_name, s.employee_no) AS staff_name, s.employee_no,
                p.gross_minor, p.total_deductions_minor, p.net_minor, p.status
         FROM payslips p
         JOIN staff s ON s.id = p.staff_id
         LEFT JOIN users u ON u.id = s.user_id
         WHERE p.institution_id = $1 AND p.payroll_run_id = $2
         ORDER BY s.employee_no",
    )
    .bind(tenant)
    .bind(run_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct LeaveTypeRow {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub annual_quota: i32,
    pub is_paid: bool,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StaffLeaveRow {
    pub id: Uuid,
    pub staff_id: Uuid,
    pub staff_name: String,
    pub employee_no: String,
    pub leave_type: String,
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    pub days: i32,
    pub reason: String,
    pub status: String,
    pub decided_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StaffAttendanceRow {
    pub id: Uuid,
    pub staff_id: Uuid,
    pub staff_name: String,
    pub employee_no: String,
    pub attendance_date: NaiveDate,
    pub status: String,
    pub check_in: Option<chrono::NaiveTime>,
    pub check_out: Option<chrono::NaiveTime>,
}

pub async fn list_leave_types(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<LeaveTypeRow>> {
    Ok(sqlx::query_as::<_, LeaveTypeRow>(
        "SELECT id, name, code, annual_quota, is_paid
         FROM leave_types
         WHERE institution_id = $1
         ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_leave_type(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    code: &str,
    annual_quota: i32,
    is_paid: bool,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() || code.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a leave type needs a name and a code",
        )));
    }
    if annual_quota < 0 {
        return Err(DbError::Domain(DomainError::validation(
            "the annual quota cannot be negative",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO leave_types (institution_id, name, code, annual_quota, is_paid)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(tenant)
    .bind(name.trim())
    .bind(code.trim().to_uppercase())
    .bind(annual_quota)
    .bind(is_paid)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "leave type"))?;
    Ok(id)
}

pub async fn list_staff_leaves(
    conn: &mut PgConnection,
    tenant: Uuid,
    status: Option<&str>,
    limit: i64,
) -> DbResult<Vec<StaffLeaveRow>> {
    Ok(sqlx::query_as::<_, StaffLeaveRow>(
        "SELECT r.id, r.staff_id, coalesce(u.display_name, s.employee_no) AS staff_name,
                s.employee_no, lt.name AS leave_type, r.from_date, r.to_date, r.days,
                r.reason, r.status, r.decided_at
         FROM leave_requests r
         JOIN staff s ON s.id = r.staff_id
         LEFT JOIN users u ON u.id = s.user_id
         JOIN leave_types lt ON lt.id = r.leave_type_id
         WHERE r.institution_id = $1 AND ($2::text IS NULL OR r.status = $2)
         ORDER BY r.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn request_staff_leave(
    conn: &mut PgConnection,
    tenant: Uuid,
    staff_id: Uuid,
    leave_type_id: Uuid,
    from_date: NaiveDate,
    to_date: NaiveDate,
    reason: &str,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if to_date < from_date {
        return Err(DbError::Domain(DomainError::validation(
            "the leave ends before it starts",
        )));
    }
    if reason.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a leave needs a reason",
        )));
    }
    let staff: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM staff WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(staff_id)
            .fetch_optional(&mut *conn)
            .await?;
    if staff.is_none() {
        return Err(DbError::Domain(DomainError::not_found("staff member")));
    }
    let leave_type: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM leave_types WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(leave_type_id)
            .fetch_optional(&mut *conn)
            .await?;
    if leave_type.is_none() {
        return Err(DbError::Domain(DomainError::not_found("leave type")));
    }
    let overlapping: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM leave_requests
         WHERE institution_id = $1 AND staff_id = $2
           AND status IN ('pending','approved')
           AND daterange(from_date, to_date, '[]') && daterange($3::date, $4::date, '[]')",
    )
    .bind(tenant)
    .bind(staff_id)
    .bind(from_date)
    .bind(to_date)
    .fetch_optional(&mut *conn)
    .await?;
    if overlapping.is_some() {
        return Err(DbError::Domain(DomainError::conflict(
            "an overlapping leave request already exists",
        )));
    }
    let days = (to_date - from_date).num_days() as i32 + 1;
    // Annual quota check for the calendar year (quota 0 = unlimited).
    let (quota,): (i32,) = sqlx::query_as(
        "SELECT annual_quota FROM leave_types
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(leave_type_id)
    .fetch_one(&mut *conn)
    .await?;
    if quota > 0 {
        let (used,): (i64,) = sqlx::query_as(
            "SELECT coalesce(sum(days), 0)::bigint FROM leave_requests
             WHERE institution_id = $1 AND staff_id = $2 AND leave_type_id = $3
               AND status IN ('approved','pending')
               AND extract(year from from_date) = extract(year from $4::date)",
        )
        .bind(tenant)
        .bind(staff_id)
        .bind(leave_type_id)
        .bind(from_date)
        .fetch_one(&mut *conn)
        .await?;
        if used + i64::from(days) > i64::from(quota) {
            return Err(DbError::Domain(DomainError::conflict(format!(
                "the annual quota of {quota} days would be exceeded ({used} used)"
            ))));
        }
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO leave_requests
           (institution_id, staff_id, leave_type_id, from_date, to_date, days, reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(tenant)
    .bind(staff_id)
    .bind(leave_type_id)
    .bind(from_date)
    .bind(to_date)
    .bind(days)
    .bind(reason.trim())
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn decide_staff_leave(
    conn: &mut PgConnection,
    tenant: Uuid,
    leave_id: Uuid,
    approve: bool,
    approved_by: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE leave_requests
         SET status = CASE WHEN $3 THEN 'approved' ELSE 'rejected' END,
             approved_by = $4,
             decided_at = now(),
             updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'pending'",
    )
    .bind(tenant)
    .bind(leave_id)
    .bind(approve)
    .bind(approved_by)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn list_staff_attendance(
    conn: &mut PgConnection,
    tenant: Uuid,
    date: NaiveDate,
) -> DbResult<Vec<StaffAttendanceRow>> {
    Ok(sqlx::query_as::<_, StaffAttendanceRow>(
        "SELECT a.id, a.staff_id, coalesce(u.display_name, s.employee_no) AS staff_name,
                s.employee_no, a.attendance_date, a.status, a.check_in, a.check_out
         FROM staff_attendance a
         JOIN staff s ON s.id = a.staff_id
         LEFT JOIN users u ON u.id = s.user_id
         WHERE a.institution_id = $1 AND a.attendance_date = $2
         ORDER BY s.employee_no",
    )
    .bind(tenant)
    .bind(date)
    .fetch_all(conn)
    .await?)
}

/// Records (or replaces) a staff member's attendance for one day.
pub async fn mark_staff_attendance(
    conn: &mut PgConnection,
    tenant: Uuid,
    staff_id: Uuid,
    date: NaiveDate,
    status: &str,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    const STATUSES: [&str; 6] = ["present", "absent", "half_day", "leave", "holiday", "od"];
    if !STATUSES.contains(&status) {
        return Err(DbError::Domain(DomainError::validation(
            "unknown attendance status",
        )));
    }
    let staff: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM staff WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(staff_id)
            .fetch_optional(&mut *conn)
            .await?;
    if staff.is_none() {
        return Err(DbError::Domain(DomainError::not_found("staff member")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO staff_attendance
           (institution_id, staff_id, attendance_date, status, source)
         VALUES ($1, $2, $3, $4, 'manual')
         ON CONFLICT (staff_id, attendance_date)
         DO UPDATE SET status = excluded.status, source = 'manual'
         RETURNING id",
    )
    .bind(tenant)
    .bind(staff_id)
    .bind(date)
    .bind(status)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct LeaveBalanceRow {
    pub staff_id: Uuid,
    pub staff_name: String,
    pub employee_no: String,
    pub leave_type_id: Uuid,
    pub leave_type: String,
    pub annual_quota: i32,
    pub approved_days: i64,
    pub pending_days: i64,
    pub remaining: i64,
}

/// Per staff member and leave type balances for the current calendar year.
/// A quota of zero means unlimited leave.
pub async fn leave_balances(
    conn: &mut PgConnection,
    tenant: Uuid,
    staff_id: Option<Uuid>,
) -> DbResult<Vec<LeaveBalanceRow>> {
    let rows = sqlx::query_as::<_, LeaveBalanceRow>(
        "SELECT s.id AS staff_id, coalesce(u.display_name, s.employee_no) AS staff_name,
                s.employee_no, lt.id AS leave_type_id, lt.name AS leave_type,
                lt.annual_quota,
                coalesce(sum(r.days) FILTER (WHERE r.status = 'approved'), 0)::bigint AS approved_days,
                coalesce(sum(r.days) FILTER (WHERE r.status = 'pending'), 0)::bigint AS pending_days,
                CASE WHEN lt.annual_quota = 0 THEN -1
                     ELSE lt.annual_quota - coalesce(sum(r.days) FILTER (
                         WHERE r.status IN ('approved','pending')), 0)
                END::bigint AS remaining
         FROM staff s
         CROSS JOIN leave_types lt
         LEFT JOIN users u ON u.id = s.user_id
         LEFT JOIN leave_requests r
           ON r.staff_id = s.id AND r.leave_type_id = lt.id
          AND r.status IN ('approved','pending')
          AND extract(year from r.from_date) = extract(year from now())
         WHERE s.institution_id = $1 AND lt.institution_id = $1
           AND ($2::uuid IS NULL OR s.id = $2)
           AND s.status IN ('probation','active','on_leave')
         GROUP BY s.id, u.display_name, s.employee_no, lt.id, lt.name, lt.annual_quota
         ORDER BY s.employee_no, lt.name
         LIMIT 500",
    )
    .bind(tenant)
    .bind(staff_id)
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

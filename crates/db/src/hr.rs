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

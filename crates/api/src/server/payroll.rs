//! Payroll runs: computes payslips with the domain payroll engine.

use chrono::NaiveDate;
use serde_json::json;
use uuid::Uuid;

use campus_db::hr as repo;
use campus_domain::payroll::{StatutoryConfig, TaxSlab, compute_payroll};
use campus_domain::rbac::{Action, Module, Permission};
use campus_domain::{BasisPoints, Money};

use crate::dto::{PayrollRunItem, PayslipItem};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_date(value: &str, field: &str) -> ApiResult<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| ApiError::validation(field, "use YYYY-MM-DD"))
}

fn default_statutory() -> StatutoryConfig {
    StatutoryConfig {
        pf_rate: BasisPoints::new(1_200),
        pf_wage_cap: Money::from_minor(1_500_000),
        esi_rate: BasisPoints::new(75),
        esi_gross_limit: Money::from_minor(2_100_000),
        professional_tax: Money::from_minor(20_000),
        standard_deduction: Money::from_minor(5_000_000),
        tds_slabs: vec![
            TaxSlab {
                up_to: Some(Money::from_minor(30_000_000)),
                rate: BasisPoints::ZERO,
            },
            TaxSlab {
                up_to: Some(Money::from_minor(60_000_000)),
                rate: BasisPoints::new(500),
            },
            TaxSlab {
                up_to: Some(Money::from_minor(90_000_000)),
                rate: BasisPoints::new(1_000),
            },
            TaxSlab {
                up_to: None,
                rate: BasisPoints::new(2_000),
            },
        ],
    }
}

fn statutory_from_json(value: Option<serde_json::Value>) -> ApiResult<StatutoryConfig> {
    match value {
        Some(value) => serde_json::from_value(value)
            .map_err(|e| ApiError::internal(format!("invalid statutory configuration: {e}"))),
        None => Ok(default_statutory()),
    }
}

pub async fn runs() -> ApiResult<Vec<PayrollRunItem>> {
    let mut scope = request::scope(Permission::view(Module::Payroll)).await?;
    let rows = repo::list_runs(&mut scope.tx, scope.ctx.institution.id, 50).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| PayrollRunItem {
            id: r.id.to_string(),
            period_start: r.period_start,
            period_end: r.period_end,
            pay_date: r.pay_date,
            status: r.status,
            gross_minor: r.totals.get("gross").and_then(|v| v.as_i64()).unwrap_or(0),
            net_minor: r.totals.get("net").and_then(|v| v.as_i64()).unwrap_or(0),
            employees: r
                .totals
                .get("employees")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
        })
        .collect())
}

/// Creates a run and computes a payslip for every active salary structure.
pub async fn generate(
    period_start: String,
    period_end: String,
    pay_date: String,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Payroll, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let start = parse_date(&period_start, "period_start")?;
    let end = parse_date(&period_end, "period_end")?;
    let pay = parse_date(&pay_date, "pay_date")?;
    if end < start {
        return Err(ApiError::validation(
            "period_end",
            "must be after the start",
        ));
    }
    let month_days = u32::try_from((end - start).num_days() + 1)
        .map_err(|_| ApiError::validation("period", "invalid range"))?;

    let run = repo::create_run(
        &mut scope.tx,
        tenant,
        start,
        end,
        pay,
        Some(scope.ctx.user.id),
    )
    .await?;
    let statutory = statutory_from_json(repo::latest_statutory(&mut scope.tx, tenant).await?)?;
    let salaries = repo::active_salaries(&mut scope.tx, tenant).await?;
    if salaries.is_empty() {
        return Err(ApiError::validation(
            "payroll",
            "no active salary structures",
        ));
    }
    let mut gross_total = 0i64;
    let mut deduction_total = 0i64;
    let mut net_total = 0i64;
    let mut employees = 0i64;
    for salary in salaries {
        let structure = campus_domain::payroll::SalaryStructure {
            earnings: serde_json::from_value(salary.earnings)
                .map_err(|e| ApiError::internal(format!("invalid earnings: {e}")))?,
            deductions: serde_json::from_value(salary.deductions)
                .map_err(|e| ApiError::internal(format!("invalid deductions: {e}")))?,
        };
        let slip = compute_payroll(&structure, &statutory, month_days, month_days)?;
        let breakdown = serde_json::to_value(&slip)?;
        repo::insert_payslip(
            &mut scope.tx,
            tenant,
            run,
            salary.staff_id,
            slip.gross.minor(),
            slip.total_deductions.minor(),
            slip.net.minor(),
            &breakdown,
        )
        .await?;
        gross_total += slip.gross.minor();
        deduction_total += slip.total_deductions.minor();
        net_total += slip.net.minor();
        employees += 1;
    }
    let totals = json!({
        "gross": gross_total,
        "deductions": deduction_total,
        "net": net_total,
        "employees": employees,
    });
    repo::update_run(&mut scope.tx, tenant, run, &totals, "processing").await?;
    scope.commit().await?;
    Ok(run.to_string())
}

pub async fn payslips(run_id: &str) -> ApiResult<Vec<PayslipItem>> {
    let mut scope = request::scope(Permission::view(Module::Payroll)).await?;
    let run = Uuid::parse_str(run_id).map_err(|_| ApiError::validation("run_id", "invalid id"))?;
    let rows = repo::list_payslips(&mut scope.tx, scope.ctx.institution.id, run).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|p| PayslipItem {
            id: p.id.to_string(),
            staff_name: p.staff_name,
            employee_no: p.employee_no,
            gross_minor: p.gross_minor,
            total_deductions_minor: p.total_deductions_minor,
            net_minor: p.net_minor,
            status: p.status,
        })
        .collect())
}

pub async fn set_status(run_id: &str, status: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Payroll, Action::Approve)).await?;
    let run = Uuid::parse_str(run_id).map_err(|_| ApiError::validation("run_id", "invalid id"))?;
    let changed =
        repo::set_run_status(&mut scope.tx, scope.ctx.institution.id, run, status).await?;
    scope.commit().await?;
    Ok(changed)
}

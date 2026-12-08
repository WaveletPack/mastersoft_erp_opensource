//! Accounting service: chart of accounts, vouchers and the trial balance.

use uuid::Uuid;

use campus_db::accounting as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{AccountHeadItem, TrialBalance, TrialBalanceLine, VoucherItem, VoucherLineInput};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

const KINDS: [&str; 5] = ["asset", "liability", "income", "expense", "equity"];

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

pub async fn heads() -> ApiResult<Vec<AccountHeadItem>> {
    let mut scope = request::scope(Permission::view(Module::Accounting)).await?;
    let rows = repo::list_heads(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|h| AccountHeadItem {
            id: h.id.to_string(),
            code: h.code,
            name: h.name,
            kind: h.kind,
            is_active: h.is_active,
        })
        .collect())
}

pub async fn create_head(code: String, name: String, kind: String) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Accounting, Action::Create)).await?;
    if code.trim().is_empty() {
        return Err(ApiError::validation("code", "cannot be empty"));
    }
    if name.trim().is_empty() {
        return Err(ApiError::validation("name", "cannot be empty"));
    }
    if !KINDS.contains(&kind.as_str()) {
        return Err(ApiError::validation("kind", "unknown account kind"));
    }
    let tenant = scope.ctx.institution.id;
    let id = repo::create_head(&mut scope.tx, tenant, &code, &name, &kind).await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "account_head",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "code": code, "name": name, "kind": kind })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn vouchers(limit: Option<i64>) -> ApiResult<Vec<VoucherItem>> {
    let mut scope = request::scope(Permission::view(Module::Accounting)).await?;
    let rows =
        repo::list_vouchers(&mut scope.tx, scope.ctx.institution.id, limit.unwrap_or(50)).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|v| VoucherItem {
            id: v.id.to_string(),
            voucher_number: v.voucher_number,
            voucher_date: v.voucher_date.to_string(),
            narration: v.narration,
            total_minor: v.total_minor,
            status: v.status,
            lines: v.lines,
        })
        .collect())
}

pub async fn post_voucher(
    voucher_date: String,
    narration: String,
    lines: Vec<VoucherLineInput>,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Accounting, Action::Create)).await?;
    let date = chrono::NaiveDate::parse_from_str(&voucher_date, "%Y-%m-%d")
        .map_err(|_| ApiError::validation("voucher_date", "expected YYYY-MM-DD"))?;
    let parsed = lines
        .into_iter()
        .map(|line| {
            Ok(repo::NewVoucherLine {
                account_head_id: parse_id(&line.account_head_id, "account_head_id")?,
                debit_minor: line.debit_minor,
                credit_minor: line.credit_minor,
                narration: line.narration,
            })
        })
        .collect::<ApiResult<Vec<_>>>()?;
    let tenant = scope.ctx.institution.id;
    let id = repo::post_voucher(
        &mut scope.tx,
        tenant,
        date,
        &narration,
        scope.ctx.user.id,
        &parsed,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "voucher",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "date": voucher_date, "narration": narration })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn trial_balance() -> ApiResult<TrialBalance> {
    let mut scope = request::scope(Permission::view(Module::Accounting)).await?;
    let rows = repo::trial_balance(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    let lines: Vec<TrialBalanceLine> = rows
        .into_iter()
        .map(|row| TrialBalanceLine {
            account_head_id: row.account_head_id.to_string(),
            code: row.code,
            name: row.name,
            kind: row.kind,
            debit_minor: row.debit_minor,
            credit_minor: row.credit_minor,
        })
        .collect();
    let total_debit_minor = lines.iter().map(|l| l.debit_minor).sum();
    let total_credit_minor = lines.iter().map(|l| l.credit_minor).sum();
    let income_minor = lines
        .iter()
        .filter(|l| l.kind == "income")
        .map(|l| l.credit_minor - l.debit_minor)
        .sum();
    let expense_minor = lines
        .iter()
        .filter(|l| l.kind == "expense")
        .map(|l| l.debit_minor - l.credit_minor)
        .sum();
    Ok(TrialBalance {
        lines,
        total_debit_minor,
        total_credit_minor,
        income_minor,
        expense_minor,
        net_minor: income_minor - expense_minor,
    })
}

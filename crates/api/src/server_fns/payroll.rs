//! Payroll server functions.

use dioxus::prelude::*;

use crate::dto::{PayrollRunItem, PayslipItem};

#[server]
pub async fn payroll_runs() -> Result<Vec<PayrollRunItem>, ServerFnError> {
    crate::server::payroll::runs().await.map_err(Into::into)
}

#[server]
pub async fn payroll_generate(
    period_start: String,
    period_end: String,
    pay_date: String,
) -> Result<String, ServerFnError> {
    crate::server::payroll::generate(period_start, period_end, pay_date)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn payroll_payslips(run_id: String) -> Result<Vec<PayslipItem>, ServerFnError> {
    crate::server::payroll::payslips(&run_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn payroll_set_status(run_id: String, status: String) -> Result<bool, ServerFnError> {
    crate::server::payroll::set_status(&run_id, &status)
        .await
        .map_err(Into::into)
}

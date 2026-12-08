//! Accounting server functions.

use dioxus::prelude::*;

use crate::dto::{AccountHeadItem, TrialBalance, VoucherItem, VoucherLineInput};

#[server]
pub async fn accounting_heads() -> Result<Vec<AccountHeadItem>, ServerFnError> {
    crate::server::accounting::heads().await.map_err(Into::into)
}

#[server]
pub async fn accounting_create_head(
    code: String,
    name: String,
    kind: String,
) -> Result<String, ServerFnError> {
    crate::server::accounting::create_head(code, name, kind)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accounting_vouchers(limit: Option<i64>) -> Result<Vec<VoucherItem>, ServerFnError> {
    crate::server::accounting::vouchers(limit)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accounting_post_voucher(
    voucher_date: String,
    narration: String,
    lines: Vec<VoucherLineInput>,
) -> Result<String, ServerFnError> {
    crate::server::accounting::post_voucher(voucher_date, narration, lines)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accounting_trial_balance() -> Result<TrialBalance, ServerFnError> {
    crate::server::accounting::trial_balance()
        .await
        .map_err(Into::into)
}

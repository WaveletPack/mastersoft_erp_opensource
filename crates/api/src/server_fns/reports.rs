//! Report builder server functions.

use dioxus::prelude::*;

use crate::dto::{ReportRunItem, SavedReport};

#[server]
pub async fn reports_saved() -> Result<Vec<SavedReport>, ServerFnError> {
    crate::server::reports::saved().await.map_err(Into::into)
}

#[server]
pub async fn report_save(
    name: String,
    module: String,
    filters: serde_json::Value,
) -> Result<String, ServerFnError> {
    crate::server::reports::save(name, module, filters)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn report_delete(id: String) -> Result<bool, ServerFnError> {
    crate::server::reports::delete(id).await.map_err(Into::into)
}

/// Returns base64-encoded CSV rows for the module.
#[server]
pub async fn report_run_csv(
    module: String,
    query: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::reports::run_csv(module, query)
        .await
        .map_err(Into::into)
}

/// Excel export of a module report (base64).
#[server]
pub async fn report_run_xlsx(
    module: String,
    query: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::reports::run_xlsx(module, query)
        .await
        .map_err(Into::into)
}

/// PDF export of a module report (base64, first 45 rows).
#[server]
pub async fn report_run_pdf(
    module: String,
    query: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::reports::run_pdf(module, query)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn report_runs(limit: Option<i64>) -> Result<Vec<ReportRunItem>, ServerFnError> {
    crate::server::reports::report_runs(limit)
        .await
        .map_err(Into::into)
}

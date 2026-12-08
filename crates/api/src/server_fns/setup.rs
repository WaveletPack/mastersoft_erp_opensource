//! Academic setup server functions.

use dioxus::prelude::*;

use crate::dto::{LookupOption, SetupRow};

#[server]
pub async fn setup_rows(kind: String) -> Result<Vec<SetupRow>, ServerFnError> {
    crate::server::setup::rows(&kind).await.map_err(Into::into)
}

#[server]
pub async fn setup_create(
    kind: String,
    values: Vec<(String, String)>,
) -> Result<String, ServerFnError> {
    crate::server::setup::create(&kind, values)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn master_departments() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::setup::departments()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn master_batches() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::setup::batches().await.map_err(Into::into)
}

//! Accreditation server functions.

use dioxus::prelude::*;

use crate::dto::{AccreditationDataItem, AccreditationFrameworkItem};

#[server]
pub async fn accreditation_frameworks() -> Result<Vec<AccreditationFrameworkItem>, ServerFnError> {
    crate::server::accreditation::frameworks()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accreditation_data(
    framework_id: String,
) -> Result<Vec<AccreditationDataItem>, ServerFnError> {
    crate::server::accreditation::data(&framework_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accreditation_save(
    framework_id: String,
    section: String,
    metric: String,
    academic_year_id: Option<String>,
    value: String,
) -> Result<String, ServerFnError> {
    crate::server::accreditation::save(framework_id, section, metric, academic_year_id, value)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accreditation_delete(id: String) -> Result<bool, ServerFnError> {
    crate::server::accreditation::delete(&id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn accreditation_verify(id: String, verified: bool) -> Result<bool, ServerFnError> {
    crate::server::accreditation::verify(&id, verified)
        .await
        .map_err(Into::into)
}

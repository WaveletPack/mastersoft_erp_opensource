//! Admissions server functions.

use dioxus::prelude::*;

use crate::dto::{AdmissionCycleItem, ApplicantItem, ListResponse};

#[server]
pub async fn admission_cycles() -> Result<Vec<AdmissionCycleItem>, ServerFnError> {
    crate::server::admissions::cycles()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_applicants(
    cycle_id: String,
    query: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<ApplicantItem>, ServerFnError> {
    crate::server::admissions::applicants(&cycle_id, query, status, limit, offset)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_generate_merit(cycle_id: String) -> Result<i64, ServerFnError> {
    crate::server::admissions::generate_merit(&cycle_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_set_status(
    applicant_id: String,
    status: String,
) -> Result<bool, ServerFnError> {
    crate::server::admissions::set_status(&applicant_id, &status)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_offer(applicant_id: String) -> Result<String, ServerFnError> {
    crate::server::admissions::offer(&applicant_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_admit(
    applicant_id: String,
    section_id: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::admissions::admit(&applicant_id, section_id)
        .await
        .map_err(Into::into)
}

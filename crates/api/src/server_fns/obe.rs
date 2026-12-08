//! OBE server functions.

use dioxus::prelude::*;

use crate::dto::{ObeAttainmentItem, ObeMappingItem, ObeOutcomeSet, ObePoAttainmentItem};

#[server]
pub async fn obe_outcomes(
    program_id: Option<String>,
    subject_id: Option<String>,
) -> Result<ObeOutcomeSet, ServerFnError> {
    crate::server::obe::outcomes(program_id, subject_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn obe_mappings(subject_id: String) -> Result<Vec<ObeMappingItem>, ServerFnError> {
    crate::server::obe::mappings(&subject_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn obe_set_mapping(
    co_id: String,
    po_id: String,
    level: i16,
) -> Result<bool, ServerFnError> {
    crate::server::obe::set_mapping(&co_id, &po_id, level)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn obe_attainment(
    subject_id: String,
    term_id: Option<String>,
) -> Result<Vec<ObeAttainmentItem>, ServerFnError> {
    crate::server::obe::attainment(&subject_id, term_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn obe_save_attainment(
    term_id: String,
    co_id: String,
    attainment_bp: i32,
) -> Result<String, ServerFnError> {
    crate::server::obe::save_attainment(&term_id, &co_id, attainment_bp)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn obe_po_summary(
    subject_id: String,
    term_id: Option<String>,
) -> Result<Vec<ObePoAttainmentItem>, ServerFnError> {
    crate::server::obe::po_summary(&subject_id, term_id)
        .await
        .map_err(Into::into)
}

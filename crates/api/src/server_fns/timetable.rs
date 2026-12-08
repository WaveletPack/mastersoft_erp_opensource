//! Timetable server functions.

use dioxus::prelude::*;

use crate::dto::{LookupOption, TimetableInput, TimetableItem};

#[server]
pub async fn timetable_list(
    section_id: Option<String>,
    term_id: Option<String>,
) -> Result<Vec<TimetableItem>, ServerFnError> {
    crate::server::timetable::list(section_id, term_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn timetable_save(input: TimetableInput) -> Result<String, ServerFnError> {
    crate::server::timetable::save(input)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn timetable_delete(id: String) -> Result<bool, ServerFnError> {
    crate::server::timetable::remove(&id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn timetable_faculty() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::timetable::faculty()
        .await
        .map_err(Into::into)
}

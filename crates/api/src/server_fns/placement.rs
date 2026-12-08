//! Placement server functions.

use dioxus::prelude::*;

use crate::dto::{PlacementApplicationItem, PlacementDriveItem};

#[server]
pub async fn placement_drives() -> Result<Vec<PlacementDriveItem>, ServerFnError> {
    crate::server::placement::drives().await.map_err(Into::into)
}

#[server]
pub async fn placement_applications(
    drive_id: String,
) -> Result<Vec<PlacementApplicationItem>, ServerFnError> {
    crate::server::placement::applications(&drive_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn placement_update_application(
    id: String,
    status: String,
    round: Option<String>,
    offer_minor: Option<i64>,
) -> Result<bool, ServerFnError> {
    crate::server::placement::update_application(&id, &status, round, offer_minor)
        .await
        .map_err(Into::into)
}

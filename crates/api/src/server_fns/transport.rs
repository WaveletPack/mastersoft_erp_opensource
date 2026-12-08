//! Transport server functions.

use dioxus::prelude::*;

use crate::dto::{LookupOption, TransportAllocationItem, TransportRouteItem, TransportStopItem};

#[server]
pub async fn transport_routes() -> Result<Vec<TransportRouteItem>, ServerFnError> {
    crate::server::transport::routes().await.map_err(Into::into)
}

#[server]
pub async fn transport_stops(route_id: String) -> Result<Vec<TransportStopItem>, ServerFnError> {
    crate::server::transport::stops(&route_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_allocations(
    active_only: bool,
) -> Result<Vec<TransportAllocationItem>, ServerFnError> {
    crate::server::transport::allocations(active_only)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_allocate(
    student_id: String,
    route_id: String,
    stop_id: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::transport::allocate(student_id, route_id, stop_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_cancel(allocation_id: String) -> Result<bool, ServerFnError> {
    crate::server::transport::cancel(&allocation_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_stop_options(route_id: String) -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::transport::stop_options(&route_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_student_options() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::transport::student_options()
        .await
        .map_err(Into::into)
}

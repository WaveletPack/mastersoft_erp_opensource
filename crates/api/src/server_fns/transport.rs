//! Transport server functions.

use dioxus::prelude::*;

use crate::dto::{
    LookupOption, TransportAllocationItem, TransportDriverItem, TransportRouteItem,
    TransportStopItem, TransportVehicleItem,
};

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

#[server]
pub async fn transport_vehicles() -> Result<Vec<TransportVehicleItem>, ServerFnError> {
    crate::server::transport::vehicles()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_vehicle_create(
    registration_no: String,
    capacity: i32,
    model: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::transport::create_vehicle(registration_no, capacity, model)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_drivers() -> Result<Vec<TransportDriverItem>, ServerFnError> {
    crate::server::transport::drivers()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn transport_driver_create(
    name: String,
    phone: Option<String>,
    license_no: String,
) -> Result<String, ServerFnError> {
    crate::server::transport::create_driver(name, phone, license_no)
        .await
        .map_err(Into::into)
}

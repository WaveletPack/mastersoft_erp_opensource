//! Hostel server functions.

use dioxus::prelude::*;

use crate::dto::{
    HostelAllotmentItem, HostelBedItem, HostelOutpassItem, HostelRoomItem, HostelVisitorInput,
    HostelVisitorItem, LookupOption, MessPlanItem, MessSubscriptionItem,
};

#[server]
pub async fn hostel_rooms() -> Result<Vec<HostelRoomItem>, ServerFnError> {
    crate::server::hostel::rooms().await.map_err(Into::into)
}

#[server]
pub async fn hostel_beds(room_id: String) -> Result<Vec<HostelBedItem>, ServerFnError> {
    crate::server::hostel::beds(&room_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_allot(bed_id: String, student_id: String) -> Result<String, ServerFnError> {
    crate::server::hostel::allot(&bed_id, &student_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_vacate(allotment_id: String) -> Result<bool, ServerFnError> {
    crate::server::hostel::vacate(&allotment_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_allotments(
    active_only: bool,
) -> Result<Vec<HostelAllotmentItem>, ServerFnError> {
    crate::server::hostel::allotments(active_only)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_visitors() -> Result<Vec<HostelVisitorItem>, ServerFnError> {
    crate::server::hostel::visitors().await.map_err(Into::into)
}

#[server]
pub async fn hostel_log_visitor(input: HostelVisitorInput) -> Result<String, ServerFnError> {
    crate::server::hostel::log_visitor(input)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_checkout_visitor(visitor_id: String) -> Result<bool, ServerFnError> {
    crate::server::hostel::checkout_visitor(&visitor_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_student_options() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::hostel::student_options()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_outpasses(
    status: Option<String>,
) -> Result<Vec<HostelOutpassItem>, ServerFnError> {
    crate::server::hostel::outpasses(status)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_outpass_request(
    student_id: Option<String>,
    reason: String,
    from_at: String,
    to_at: String,
) -> Result<String, ServerFnError> {
    crate::server::hostel::request_outpass(student_id, reason, from_at, to_at)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_outpass_decide(id: String, approve: bool) -> Result<bool, ServerFnError> {
    crate::server::hostel::decide_outpass(&id, approve)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_mess_plans() -> Result<Vec<MessPlanItem>, ServerFnError> {
    crate::server::hostel::mess_plans()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_mess_plan_create(
    name: String,
    monthly_minor: i64,
) -> Result<String, ServerFnError> {
    crate::server::hostel::create_mess_plan(name, monthly_minor)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_mess_subscriptions(
    limit: Option<i64>,
) -> Result<Vec<MessSubscriptionItem>, ServerFnError> {
    crate::server::hostel::mess_subscriptions(limit)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_mess_subscribe(
    student_id: String,
    mess_plan_id: String,
    starts_on: String,
) -> Result<String, ServerFnError> {
    crate::server::hostel::subscribe_mess(student_id, mess_plan_id, starts_on)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn hostel_mess_cancel(subscription_id: String) -> Result<bool, ServerFnError> {
    crate::server::hostel::cancel_mess_subscription(subscription_id)
        .await
        .map_err(Into::into)
}

//! Helpdesk server functions.

use dioxus::prelude::*;

use crate::dto::{HelpdeskMessageItem, HelpdeskTicketDetail, HelpdeskTicketItem, LookupOption};

#[server]
pub async fn helpdesk_tickets(
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<HelpdeskTicketItem>, ServerFnError> {
    crate::server::helpdesk::tickets(status, limit, offset)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn helpdesk_ticket(id: String) -> Result<Option<HelpdeskTicketDetail>, ServerFnError> {
    crate::server::helpdesk::ticket(&id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn helpdesk_messages(
    ticket_id: String,
) -> Result<Vec<HelpdeskMessageItem>, ServerFnError> {
    crate::server::helpdesk::messages(&ticket_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn helpdesk_reply(
    ticket_id: String,
    body: String,
    internal: bool,
) -> Result<String, ServerFnError> {
    crate::server::helpdesk::reply(&ticket_id, body, internal)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn helpdesk_update(
    ticket_id: String,
    status: Option<String>,
    priority: Option<String>,
    assignee: Option<String>,
) -> Result<bool, ServerFnError> {
    crate::server::helpdesk::update(&ticket_id, status, priority, assignee)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn helpdesk_assignees() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::helpdesk::assignees()
        .await
        .map_err(Into::into)
}

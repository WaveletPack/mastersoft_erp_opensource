//! Helpdesk service.

use uuid::Uuid;

use campus_db::helpdesk as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{HelpdeskMessageItem, HelpdeskTicketDetail, HelpdeskTicketItem, LookupOption};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation("id", "invalid id"))
}

pub async fn tickets(
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> ApiResult<Vec<HelpdeskTicketItem>> {
    let mut scope = request::scope(Permission::view(Module::Helpdesk)).await?;
    let rows = repo::list_tickets(
        &mut scope.tx,
        scope.ctx.institution.id,
        status.as_deref(),
        limit.unwrap_or(100),
        offset.unwrap_or(0),
    )
    .await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|t| HelpdeskTicketItem {
            id: t.id.to_string(),
            subject: t.subject,
            category: t.category,
            priority: t.priority,
            status: t.status,
            requester_name: t.requester_name,
            assignee_name: t.assignee_name,
            sla_due_at: t.sla_due_at.map(|d| d.to_rfc3339()),
            sla_breached: t.sla_breached,
            message_count: t.message_count,
            created_at: t.created_at.to_rfc3339(),
        })
        .collect())
}

pub async fn ticket(id: &str) -> ApiResult<Option<HelpdeskTicketDetail>> {
    let mut scope = request::scope(Permission::view(Module::Helpdesk)).await?;
    let ticket_id = parse_id(id)?;
    let row = repo::get_ticket(&mut scope.tx, scope.ctx.institution.id, ticket_id).await?;
    scope.commit().await?;
    Ok(row.map(|t| HelpdeskTicketDetail {
        id: t.id.to_string(),
        subject: t.subject,
        description: t.description,
        category: t.category,
        priority: t.priority,
        status: t.status,
        requester_name: t.requester_name,
        assignee_name: t.assignee_name,
        sla_due_at: t.sla_due_at.map(|d| d.to_rfc3339()),
        created_at: t.created_at.to_rfc3339(),
        resolved_at: t.resolved_at.map(|d| d.to_rfc3339()),
    }))
}

pub async fn messages(ticket_id: &str) -> ApiResult<Vec<HelpdeskMessageItem>> {
    let mut scope = request::scope(Permission::view(Module::Helpdesk)).await?;
    let id = parse_id(ticket_id)?;
    let rows = repo::list_messages(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|m| HelpdeskMessageItem {
            id: m.id.to_string(),
            author_name: m.author_name,
            body: m.body,
            is_internal: m.is_internal,
            created_at: m.created_at.to_rfc3339(),
        })
        .collect())
}

pub async fn reply(ticket_id: &str, body: String, internal: bool) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Helpdesk, Action::Create)).await?;
    let id = parse_id(ticket_id)?;
    let message = repo::add_message(
        &mut scope.tx,
        scope.ctx.institution.id,
        id,
        Some(scope.ctx.user.id),
        &body,
        internal,
    )
    .await?;
    // A staff reply moves an open ticket into progress.
    let _ = repo::update_ticket(
        &mut scope.tx,
        scope.ctx.institution.id,
        id,
        Some("in_progress"),
        None,
        Some(scope.ctx.user.id),
    )
    .await?;
    scope.commit().await?;
    Ok(message.to_string())
}

pub async fn update(
    ticket_id: &str,
    status: Option<String>,
    priority: Option<String>,
    assignee: Option<String>,
) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Helpdesk, Action::Update)).await?;
    let id = parse_id(ticket_id)?;
    let assignee = assignee
        .as_deref()
        .map(|v| Uuid::parse_str(v).map_err(|_| ApiError::validation("assignee", "invalid id")))
        .transpose()?;
    let changed = repo::update_ticket(
        &mut scope.tx,
        scope.ctx.institution.id,
        id,
        status.as_deref(),
        priority.as_deref(),
        assignee,
    )
    .await?;
    scope.commit().await?;
    Ok(changed)
}

pub async fn assignees() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Helpdesk)).await?;
    let rows = repo::assignee_options(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|u| LookupOption {
            id: u.id.to_string(),
            label: u.label,
        })
        .collect())
}

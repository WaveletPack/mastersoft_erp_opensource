//! Helpdesk tickets and messages with SLA tracking.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct TicketRow {
    pub id: Uuid,
    pub subject: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub requester_name: Option<String>,
    pub assignee_name: Option<String>,
    pub sla_due_at: Option<DateTime<Utc>>,
    pub sla_breached: bool,
    pub message_count: i64,
    pub created_at: DateTime<Utc>,
}

pub async fn list_tickets(
    conn: &mut PgConnection,
    tenant: Uuid,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<Vec<TicketRow>> {
    sqlx::query_as::<_, TicketRow>(
        r#"SELECT t.id, t.subject, t.category, t.priority, t.status,
                  requester.display_name AS requester_name,
                  assignee.display_name AS assignee_name,
                  t.sla_due_at,
                  (t.sla_due_at IS NOT NULL AND t.sla_due_at < now()
                     AND t.status NOT IN ('resolved','closed')) AS sla_breached,
                  (SELECT count(*) FROM helpdesk_messages m WHERE m.ticket_id = t.id)::bigint AS message_count,
                  t.created_at
           FROM helpdesk_tickets t
           LEFT JOIN users requester ON requester.id = t.requester_user_id
           LEFT JOIN users assignee ON assignee.id = t.assignee_user_id
           WHERE t.institution_id = $1 AND ($2::text IS NULL OR t.status = $2)
           ORDER BY
             CASE t.priority WHEN 'urgent' THEN 0 WHEN 'high' THEN 1 WHEN 'normal' THEN 2 ELSE 3 END,
             t.created_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(tenant)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct TicketDetail {
    pub id: Uuid,
    pub subject: String,
    pub description: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub requester_name: Option<String>,
    pub assignee_name: Option<String>,
    pub sla_due_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

pub async fn get_ticket(
    conn: &mut PgConnection,
    tenant: Uuid,
    id: Uuid,
) -> DbResult<Option<TicketDetail>> {
    sqlx::query_as::<_, TicketDetail>(
        r#"SELECT t.id, t.subject, t.description, t.category, t.priority, t.status,
                  requester.display_name AS requester_name,
                  assignee.display_name AS assignee_name,
                  t.sla_due_at, t.created_at, t.resolved_at
           FROM helpdesk_tickets t
           LEFT JOIN users requester ON requester.id = t.requester_user_id
           LEFT JOIN users assignee ON assignee.id = t.assignee_user_id
           WHERE t.institution_id = $1 AND t.id = $2"#,
    )
    .bind(tenant)
    .bind(id)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MessageRow {
    pub id: Uuid,
    pub author_name: Option<String>,
    pub body: String,
    pub is_internal: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list_messages(
    conn: &mut PgConnection,
    tenant: Uuid,
    ticket_id: Uuid,
) -> DbResult<Vec<MessageRow>> {
    sqlx::query_as::<_, MessageRow>(
        "SELECT m.id, u.display_name AS author_name, m.body, m.is_internal, m.created_at
         FROM helpdesk_messages m
         LEFT JOIN users u ON u.id = m.author_user_id
         WHERE m.institution_id = $1 AND m.ticket_id = $2
         ORDER BY m.created_at",
    )
    .bind(tenant)
    .bind(ticket_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn add_message(
    conn: &mut PgConnection,
    tenant: Uuid,
    ticket_id: Uuid,
    author: Option<Uuid>,
    body: &str,
    internal: bool,
) -> DbResult<Uuid> {
    if body.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("body", "message cannot be empty"),
        ));
    }
    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM helpdesk_tickets WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(ticket_id)
            .fetch_optional(&mut *conn)
            .await?;
    if exists.is_none() {
        return Err(DbError::NotFound);
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO helpdesk_messages (institution_id, ticket_id, author_user_id, body, is_internal)
         VALUES ($1,$2,$3,$4,$5) RETURNING id",
    )
    .bind(tenant)
    .bind(ticket_id)
    .bind(author)
    .bind(body.trim())
    .bind(internal)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn update_ticket(
    conn: &mut PgConnection,
    tenant: Uuid,
    ticket_id: Uuid,
    status: Option<&str>,
    priority: Option<&str>,
    assignee: Option<Uuid>,
) -> DbResult<bool> {
    if let Some(status) = status
        && !["open", "in_progress", "waiting", "resolved", "closed"].contains(&status)
    {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("status", "invalid ticket status"),
        ));
    }
    if let Some(priority) = priority
        && !["low", "normal", "high", "urgent"].contains(&priority)
    {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("priority", "invalid priority"),
        ));
    }
    let result = sqlx::query(
        "UPDATE helpdesk_tickets
         SET status = coalesce($3, status),
             priority = coalesce($4, priority),
             assignee_user_id = coalesce($5, assignee_user_id),
             resolved_at = CASE WHEN $3 IN ('resolved','closed') THEN now() ELSE resolved_at END,
             updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(ticket_id)
    .bind(status)
    .bind(priority)
    .bind(assignee)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Users who can be assigned tickets (staff with a portal account).
pub async fn assignee_options(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<crate::academic::Lookup>> {
    sqlx::query_as::<_, crate::academic::Lookup>(
        "SELECT u.id, u.display_name AS label
         FROM users u
         WHERE u.institution_id = $1 AND u.deleted_at IS NULL AND u.status = 'active'
         ORDER BY u.display_name LIMIT 200",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

//! Append-only audit trail.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// One auditable mutation. `before`/`after` hold the changed record snapshot.
#[derive(Debug, Clone)]
pub struct AuditEntry<'a> {
    pub institution_id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub impersonator_id: Option<Uuid>,
    pub action: &'a str,
    pub entity: &'a str,
    pub entity_id: Option<&'a str>,
    pub before: Option<&'a Value>,
    pub after: Option<&'a Value>,
    pub ip: Option<&'a str>,
    pub user_agent: Option<&'a str>,
}

pub async fn record(conn: &mut PgConnection, entry: AuditEntry<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_log
            (institution_id, actor_user_id, impersonator_id, action, entity, entity_id,
             before, after, ip, user_agent)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9::inet,$10)",
    )
    .bind(entry.institution_id)
    .bind(entry.actor_user_id)
    .bind(entry.impersonator_id)
    .bind(entry.action)
    .bind(entry.entity)
    .bind(entry.entity_id)
    .bind(entry.before)
    .bind(entry.after)
    .bind(entry.ip)
    .bind(entry.user_agent)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub actor_user_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub impersonator_id: Option<Uuid>,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

/// Lists the most recent entries for a tenant, newest first.
pub async fn list_recent(
    conn: &mut PgConnection,
    institution_id: Uuid,
    limit: i64,
) -> Result<Vec<AuditRow>, sqlx::Error> {
    sqlx::query_as::<_, AuditRow>(
        "SELECT a.id, a.actor_user_id, u.display_name AS actor_name, a.impersonator_id,
                a.action, a.entity, a.entity_id, a.before, a.after, host(a.ip) AS ip,
                a.user_agent, a.occurred_at
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.actor_user_id
         WHERE a.institution_id = $1
         ORDER BY a.occurred_at DESC
         LIMIT $2",
    )
    .bind(institution_id)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await
}

/// Lists entries for one entity, e.g. one student's unified timeline.
pub async fn list_for_entity(
    conn: &mut PgConnection,
    institution_id: Uuid,
    entity: &str,
    entity_id: &str,
    limit: i64,
) -> Result<Vec<AuditRow>, sqlx::Error> {
    sqlx::query_as::<_, AuditRow>(
        "SELECT a.id, a.actor_user_id, u.display_name AS actor_name, a.impersonator_id,
                a.action, a.entity, a.entity_id, a.before, a.after, host(a.ip) AS ip,
                a.user_agent, a.occurred_at
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.actor_user_id
         WHERE a.institution_id = $1 AND a.entity = $2 AND a.entity_id = $3
         ORDER BY a.occurred_at DESC
         LIMIT $4",
    )
    .bind(institution_id)
    .bind(entity)
    .bind(entity_id)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await
}

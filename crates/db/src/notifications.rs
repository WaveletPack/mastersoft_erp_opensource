//! In-app notifications and announcements.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct NotificationRow {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub category: String,
    pub link: Option<String>,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_for_user(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    limit: i64,
) -> DbResult<Vec<NotificationRow>> {
    sqlx::query_as::<_, NotificationRow>(
        "SELECT id, title, body, category, link, read_at, created_at
         FROM notifications
         WHERE institution_id = $1 AND recipient_user_id = $2
         ORDER BY created_at DESC LIMIT $3",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn mark_read(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    notification_id: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE notifications SET read_at = now()
         WHERE institution_id = $1 AND recipient_user_id = $2 AND id = $3 AND read_at IS NULL",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(notification_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn mark_all_read(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
) -> DbResult<u64> {
    let result = sqlx::query(
        "UPDATE notifications SET read_at = now()
         WHERE institution_id = $1 AND recipient_user_id = $2 AND read_at IS NULL",
    )
    .bind(tenant)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

pub async fn create(
    conn: &mut PgConnection,
    tenant: Uuid,
    recipient: Uuid,
    title: &str,
    body: &str,
    category: &str,
    link: Option<&str>,
) -> DbResult<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO notifications (institution_id, recipient_user_id, title, body, category, link)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(tenant)
    .bind(recipient)
    .bind(title)
    .bind(body)
    .bind(category)
    .bind(link)
    .fetch_one(conn)
    .await?;
    Ok(id)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AnnouncementRow {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub audience: serde_json::Value,
    pub publish_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

pub async fn list_announcements(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<AnnouncementRow>> {
    sqlx::query_as::<_, AnnouncementRow>(
        "SELECT id, title, body, audience, publish_at, expires_at
         FROM announcements
         WHERE institution_id = $1 AND publish_at <= now()
           AND (expires_at IS NULL OR expires_at > now())
         ORDER BY publish_at DESC LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 100))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

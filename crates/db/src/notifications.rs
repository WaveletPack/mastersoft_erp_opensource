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

pub async fn mark_all_read(conn: &mut PgConnection, tenant: Uuid, user_id: Uuid) -> DbResult<u64> {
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

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct TemplateRow {
    pub id: Uuid,
    pub code: String,
    pub channel: String,
    pub locale: String,
    pub subject: String,
    pub body: String,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

pub async fn list_templates(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<TemplateRow>> {
    Ok(sqlx::query_as::<_, TemplateRow>(
        "SELECT id, code, channel, locale, subject, body, is_active, updated_at
         FROM notification_templates
         WHERE institution_id = $1
         ORDER BY code, channel, locale
         LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn create_template(
    conn: &mut PgConnection,
    tenant: Uuid,
    code: &str,
    channel: &str,
    locale: &str,
    subject: &str,
    body: &str,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    const CHANNELS: [&str; 5] = ["in_app", "email", "sms", "whatsapp", "push"];
    if code.trim().is_empty() || body.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a template needs a code and a body",
        )));
    }
    if !CHANNELS.contains(&channel) {
        return Err(DbError::Domain(DomainError::validation("unknown channel")));
    }
    let locale = if locale.trim().is_empty() {
        "en"
    } else {
        locale.trim()
    };
    if locale.len() > 10 {
        return Err(DbError::Domain(DomainError::validation("unknown locale")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO notification_templates
           (institution_id, code, channel, locale, subject, body)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant)
    .bind(code.trim())
    .bind(channel)
    .bind(locale)
    .bind(subject.trim())
    .bind(body.trim())
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "notification template"))?;
    Ok(id)
}

pub async fn set_template_active(
    conn: &mut PgConnection,
    tenant: Uuid,
    template_id: Uuid,
    active: bool,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE notification_templates
         SET is_active = $3, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(template_id)
    .bind(active)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_template(
    conn: &mut PgConnection,
    tenant: Uuid,
    template_id: Uuid,
) -> DbResult<bool> {
    let result =
        sqlx::query("DELETE FROM notification_templates WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(template_id)
            .execute(conn)
            .await?;
    Ok(result.rows_affected() > 0)
}

/// Renders an active template's subject and body, replacing `{{key}}`
/// placeholders. Unknown placeholders are left untouched.
pub async fn render_template(
    conn: &mut PgConnection,
    tenant: Uuid,
    template_id: Uuid,
    vars: &std::collections::BTreeMap<String, String>,
) -> DbResult<(String, String, String)> {
    use campus_domain::DomainError;
    let row: Option<(String, String, String, bool)> = sqlx::query_as(
        "SELECT channel, subject, body, is_active
         FROM notification_templates
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(template_id)
    .fetch_optional(conn)
    .await?;
    let Some((channel, subject, body, active)) = row else {
        return Err(DbError::NotFound);
    };
    if !active {
        return Err(DbError::Domain(DomainError::conflict(
            "the template is inactive",
        )));
    }
    let render = |text: &str| {
        let mut rendered = text.to_string();
        for (key, value) in vars {
            rendered = rendered.replace(&format!("{{{{{key}}}}}"), value);
        }
        rendered
    };
    Ok((channel, render(&subject), render(&body)))
}

//! Documents stored against an owning entity (students, applicants, ...).

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::DbResult;

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AttachmentRow {
    pub id: Uuid,
    pub owner_entity: String,
    pub owner_id: Uuid,
    pub file_name: String,
    pub storage_key: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub checksum: Option<String>,
    pub uploaded_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn insert_attachment(
    conn: &mut PgConnection,
    tenant: Uuid,
    owner_entity: &str,
    owner_id: Uuid,
    file_name: &str,
    storage_key: &str,
    content_type: &str,
    size_bytes: i64,
    checksum: Option<&str>,
    uploaded_by: Uuid,
) -> DbResult<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO attachments
           (institution_id, owner_entity, owner_id, file_name, storage_key,
            content_type, size_bytes, checksum, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id",
    )
    .bind(tenant)
    .bind(owner_entity)
    .bind(owner_id)
    .bind(file_name)
    .bind(storage_key)
    .bind(content_type)
    .bind(size_bytes)
    .bind(checksum)
    .bind(uploaded_by)
    .fetch_one(conn)
    .await?;
    Ok(id)
}

pub async fn list_attachments(
    conn: &mut PgConnection,
    tenant: Uuid,
    owner_entity: &str,
    owner_id: Uuid,
) -> DbResult<Vec<AttachmentRow>> {
    Ok(sqlx::query_as::<_, AttachmentRow>(
        "SELECT a.id, a.owner_entity, a.owner_id, a.file_name, a.storage_key,
                a.content_type, a.size_bytes, a.checksum,
                u.display_name AS uploaded_by_name, a.created_at
         FROM attachments a
         LEFT JOIN users u ON u.id = a.uploaded_by
         WHERE a.institution_id = $1 AND a.owner_entity = $2 AND a.owner_id = $3
         ORDER BY a.created_at DESC",
    )
    .bind(tenant)
    .bind(owner_entity)
    .bind(owner_id)
    .fetch_all(conn)
    .await?)
}

pub async fn get_attachment(
    conn: &mut PgConnection,
    tenant: Uuid,
    attachment_id: Uuid,
) -> DbResult<Option<AttachmentRow>> {
    Ok(sqlx::query_as::<_, AttachmentRow>(
        "SELECT a.id, a.owner_entity, a.owner_id, a.file_name, a.storage_key,
                a.content_type, a.size_bytes, a.checksum,
                u.display_name AS uploaded_by_name, a.created_at
         FROM attachments a
         LEFT JOIN users u ON u.id = a.uploaded_by
         WHERE a.institution_id = $1 AND a.id = $2",
    )
    .bind(tenant)
    .bind(attachment_id)
    .fetch_optional(conn)
    .await?)
}

//! Device push tokens.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct PushTokenRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub platform: String,
    pub token: String,
}

/// Registers (or refreshes) a device token for a user.
pub async fn register(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    platform: &str,
    token: &str,
) -> DbResult<Uuid> {
    if !matches!(platform, "android" | "ios" | "web") {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("platform", "must be android, ios or web"),
        ));
    }
    if token.trim().len() < 8 {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("token", "token is too short"),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO push_tokens (institution_id, user_id, platform, token)
         VALUES ($1,$2,$3,$4)
         ON CONFLICT (token) DO UPDATE
           SET user_id = EXCLUDED.user_id, last_seen_at = now()
         RETURNING id",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(platform)
    .bind(token.trim())
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

pub async fn list_for_user(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
) -> DbResult<Vec<PushTokenRow>> {
    sqlx::query_as::<_, PushTokenRow>(
        "SELECT id, user_id, platform, token FROM push_tokens
         WHERE institution_id = $1 AND user_id = $2 ORDER BY last_seen_at DESC",
    )
    .bind(tenant)
    .bind(user_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn remove(conn: &mut PgConnection, tenant: Uuid, token: &str) -> DbResult<bool> {
    let result = sqlx::query("DELETE FROM push_tokens WHERE institution_id = $1 AND token = $2")
        .bind(tenant)
        .bind(token)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

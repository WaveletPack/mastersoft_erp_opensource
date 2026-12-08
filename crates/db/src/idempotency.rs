//! Generic idempotency keys for retryable operations.
//!
//! A caller claims a key before doing the work and completes it with the
//! response. A retry with the same key replays the stored response instead of
//! repeating side effects. Rows are cleaned up after 24 hours.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

/// Outcome of claiming a key.
#[derive(Debug, Clone, PartialEq)]
pub enum Claim {
    /// The key is new; run the operation and then complete it.
    Fresh,
    /// The operation already ran; return this stored response.
    Replay(Value),
    /// Another request holds the key and has not finished yet.
    InFlight,
}

/// Claims `key` for this institution and user.
pub async fn claim(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Option<Uuid>,
    key: &str,
) -> DbResult<Claim> {
    use campus_domain::DomainError;
    if key.trim().len() < 8 || key.len() > 200 {
        return Err(DbError::Domain(DomainError::validation(
            "idempotency keys are 8 to 200 characters",
        )));
    }
    sqlx::query("DELETE FROM idempotency_keys WHERE key = $1 AND expires_at < now()")
        .bind(key)
        .execute(&mut *conn)
        .await?;
    let inserted: Option<(String,)> = sqlx::query_as(
        "INSERT INTO idempotency_keys (key, institution_id, user_id)
         VALUES ($1, $2, $3)
         ON CONFLICT (key) DO NOTHING
         RETURNING key",
    )
    .bind(key)
    .bind(tenant)
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    if inserted.is_some() {
        return Ok(Claim::Fresh);
    }
    let existing: Option<(Uuid, Option<Value>)> =
        sqlx::query_as("SELECT institution_id, response FROM idempotency_keys WHERE key = $1")
            .bind(key)
            .fetch_optional(&mut *conn)
            .await?;
    match existing {
        Some((owner, Some(response))) if owner == tenant => Ok(Claim::Replay(response)),
        Some((owner, None)) if owner == tenant => Ok(Claim::InFlight),
        Some(_) => Err(DbError::Domain(DomainError::conflict(
            "this idempotency key belongs to another institution",
        ))),
        None => Err(DbError::Conflict(
            "the idempotency key expired while in use; retry".into(),
        )),
    }
}

/// Stores the response for a claimed key.
pub async fn complete(
    conn: &mut PgConnection,
    tenant: Uuid,
    key: &str,
    response: &Value,
) -> DbResult<()> {
    sqlx::query(
        "UPDATE idempotency_keys SET response = $3
         WHERE key = $1 AND institution_id = $2",
    )
    .bind(key)
    .bind(tenant)
    .bind(response)
    .execute(conn)
    .await?;
    Ok(())
}

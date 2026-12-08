//! Postgres-backed job queue.
//!
//! Claiming uses `FOR UPDATE SKIP LOCKED`, so any number of workers can run
//! safely. Failed jobs retry with linear backoff until `max_attempts`.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct JobRow {
    pub id: Uuid,
    pub institution_id: Option<Uuid>,
    pub kind: String,
    pub payload: Value,
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
}

pub async fn enqueue(
    conn: &mut PgConnection,
    tenant: Option<Uuid>,
    kind: &str,
    payload: &Value,
    priority: i16,
) -> DbResult<Uuid> {
    if kind.trim().is_empty() {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "job kind is required",
        )));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO jobs (institution_id, kind, payload, priority)
         VALUES ($1,$2,$3,$4) RETURNING id",
    )
    .bind(tenant)
    .bind(kind)
    .bind(payload)
    .bind(priority)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

/// Claims up to `limit` ready jobs for a worker. `attempts` is incremented at
/// claim time so a crashed worker still counts as a failed attempt.
pub async fn claim(conn: &mut PgConnection, worker_id: &str, limit: i64) -> DbResult<Vec<JobRow>> {
    let rows = sqlx::query_as::<_, JobRow>(
        r#"UPDATE jobs
           SET status = 'running', locked_by = $1, locked_at = now(), attempts = attempts + 1
           WHERE id IN (
               SELECT id FROM jobs
               WHERE status IN ('queued','retry') AND run_at <= now()
               ORDER BY priority, run_at
               FOR UPDATE SKIP LOCKED
               LIMIT $2
           )
           RETURNING id, institution_id, kind, payload, status, attempts, max_attempts"#,
    )
    .bind(worker_id)
    .bind(limit.clamp(1, 100))
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

pub async fn mark_succeeded(conn: &mut PgConnection, id: Uuid) -> DbResult<()> {
    sqlx::query(
        "UPDATE jobs SET status = 'succeeded', locked_by = NULL, locked_at = NULL, last_error = NULL
         WHERE id = $1",
    )
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Marks a job failed. Retries with linear backoff while attempts remain.
pub async fn mark_failed(conn: &mut PgConnection, id: Uuid, error: &str) -> DbResult<String> {
    let row: (String,) = sqlx::query_as(
        r#"UPDATE jobs
           SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'retry' END,
               last_error = $2,
               run_at = CASE WHEN attempts >= max_attempts THEN run_at
                             ELSE now() + make_interval(mins => attempts) END,
               locked_by = NULL, locked_at = NULL
           WHERE id = $1
           RETURNING status"#,
    )
    .bind(id)
    .bind(error.chars().take(2000).collect::<String>())
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct QueueDepth {
    pub queued: i64,
    pub running: i64,
    pub retry: i64,
    pub failed: i64,
    pub succeeded: i64,
}

pub async fn queue_depth(conn: &mut PgConnection) -> DbResult<QueueDepth> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT status, count(*)::bigint FROM jobs GROUP BY status")
            .fetch_all(conn)
            .await?;
    let mut depth = QueueDepth::default();
    for (status, count) in rows {
        match status.as_str() {
            "queued" => depth.queued = count,
            "running" => depth.running = count,
            "retry" => depth.retry = count,
            "failed" => depth.failed = count,
            "succeeded" => depth.succeeded = count,
            _ => {}
        }
    }
    Ok(depth)
}

/// Convenience for scheduled work: a job's next run time.
pub fn backoff_minutes(attempts: i32) -> i64 {
    i64::from(attempts.max(1))
}

/// Timestamps are exposed for admin views.
#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct JobSummary {
    pub id: Uuid,
    pub kind: String,
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn recent(conn: &mut PgConnection, limit: i64) -> DbResult<Vec<JobSummary>> {
    sqlx::query_as::<_, JobSummary>(
        "SELECT id, kind, status, attempts, max_attempts, last_error, created_at
         FROM jobs ORDER BY created_at DESC LIMIT $1",
    )
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

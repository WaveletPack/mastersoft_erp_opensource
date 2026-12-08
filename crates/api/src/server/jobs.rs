//! Background job worker: claims Postgres jobs and dispatches them to
//! handlers. Runs as a tokio task inside the web server.

use std::sync::OnceLock;
use std::time::Duration;

use campus_domain::Money;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::error::ApiResult;
use crate::server::notifications::{OutboundMessage, ProviderRegistry};
use crate::server::state;

/// Runs one claim/execute cycle. Returns the number of jobs processed.
pub async fn run_once(worker_id: &str) -> ApiResult<usize> {
    let app = state().await?;
    let mut conn = app.db.pool().acquire().await?;
    let jobs = campus_db::jobs::claim(&mut conn, worker_id, 5).await?;
    let mut processed = 0usize;
    for job in jobs {
        match process(&job).await {
            Ok(()) => {
                campus_db::jobs::mark_succeeded(&mut conn, job.id).await?;
                processed += 1;
            }
            Err(error) => {
                tracing::warn!(job_id = %job.id, kind = %job.kind, %error, "job failed");
                campus_db::jobs::mark_failed(&mut conn, job.id, &error).await?;
            }
        }
    }
    Ok(processed)
}

async fn process(job: &campus_db::jobs::JobRow) -> Result<(), String> {
    let tenant = job
        .institution_id
        .ok_or_else(|| "job has no institution".to_string())?;
    let app = state().await.map_err(|e| e.to_string())?;
    let mut tx = app
        .db
        .begin_tenant(tenant)
        .await
        .map_err(|e| e.to_string())?;

    match job.kind.as_str() {
        "notification" => {
            let message: OutboundMessage =
                serde_json::from_value(job.payload.clone()).map_err(|e| e.to_string())?;
            let registry = ProviderRegistry::development();
            let provider_ref = registry.send(&message).await?;
            sqlx::query(
                "INSERT INTO notification_deliveries
                   (institution_id, channel, recipient, payload, status, sent_at, provider_ref)
                 VALUES ($1,$2,$3,$4,'sent',now(),$5)",
            )
            .bind(tenant)
            .bind(&message.channel)
            .bind(&message.recipient)
            .bind(&job.payload)
            .bind(&provider_ref)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        }
        "fee_reminder" => {
            let rows: Vec<(Uuid, String, i64)> = sqlx::query_as(
                r#"SELECT DISTINCT ON (s.id) s.id, s.full_name, (i.total_minor - i.paid_minor)
                   FROM fee_invoices i JOIN students s ON s.id = i.student_id
                   WHERE i.institution_id = $1 AND i.due_on < CURRENT_DATE
                     AND i.total_minor > i.paid_minor
                   ORDER BY s.id, i.due_on
                   LIMIT 100"#,
            )
            .bind(tenant)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
            for (student_id, name, balance) in rows {
                let user: Option<(Uuid,)> = sqlx::query_as(
                    "SELECT user_id FROM students WHERE id = $1 AND user_id IS NOT NULL",
                )
                .bind(student_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
                if let Some((user_id,)) = user {
                    campus_db::notifications::create(
                        &mut tx,
                        tenant,
                        user_id,
                        "Fee payment reminder",
                        &format!(
                            "{name}: {} outstanding",
                            Money::from_minor(balance).format_inr()
                        ),
                        "fees",
                        Some("/fees"),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                }
            }
        }
        "attendance_shortage" => {
            let rows: Vec<(Uuid, String, i64, i64)> = sqlx::query_as(
                r#"SELECT s.id, s.full_name,
                          count(*) FILTER (WHERE r.mark IN ('present','late'))::bigint AS attended,
                          count(*) FILTER (WHERE r.mark <> 'excused')::bigint AS held
                   FROM attendance_records r
                   JOIN students s ON s.id = r.student_id
                   WHERE r.institution_id = $1
                   GROUP BY s.id, s.full_name
                   HAVING count(*) FILTER (WHERE r.mark <> 'excused') > 0
                      AND 100.0 * count(*) FILTER (WHERE r.mark IN ('present','late'))
                          / count(*) FILTER (WHERE r.mark <> 'excused') < 75"#,
            )
            .bind(tenant)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
            for (student_id, name, attended, held) in rows {
                let user: Option<(Uuid,)> = sqlx::query_as(
                    "SELECT user_id FROM students WHERE id = $1 AND user_id IS NOT NULL",
                )
                .bind(student_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
                if let Some((user_id,)) = user {
                    campus_db::notifications::create(
                        &mut tx,
                        tenant,
                        user_id,
                        "Attendance shortage",
                        &format!("{name}: {attended}/{held} classes attended (below 75%)"),
                        "attendance",
                        Some("/attendance"),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                }
            }
        }
        "push" => {
            use crate::server::notifications::{LogOnlyPushProvider, PushMessage, PushProvider};
            let token = job
                .payload
                .get("token")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "push job needs a token".to_string())?;
            let message = PushMessage {
                title: job
                    .payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("CampusRS")
                    .to_string(),
                body: job
                    .payload
                    .get("body")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                url: job
                    .payload
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            };
            let reference = LogOnlyPushProvider.send(token, &message).await?;
            sqlx::query(
                "INSERT INTO notification_deliveries
                   (institution_id, channel, recipient, payload, status, sent_at, provider_ref)
                 VALUES ($1,'push',$2,$3,'sent',now(),$4)",
            )
            .bind(tenant)
            .bind(token)
            .bind(&job.payload)
            .bind(reference)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        }
        other => return Err(format!("unknown job kind: {other}")),
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

fn worker_handle() -> &'static OnceLock<JoinHandle<()>> {
    static HANDLE: OnceLock<JoinHandle<()>> = OnceLock::new();
    &HANDLE
}

/// Starts the polling worker exactly once per process.
pub fn start() -> bool {
    let cell = worker_handle();
    if cell.get().is_some() {
        return false;
    }
    let handle = tokio::spawn(async move {
        let worker_id = format!("worker-{}", Uuid::new_v4().simple());
        loop {
            if let Err(error) = run_once(&worker_id).await {
                tracing::warn!(%error, "job worker cycle failed");
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
    cell.set(handle).is_ok()
}

/// Enqueues a notification delivery.
pub async fn enqueue_notification(
    conn: &mut sqlx::PgConnection,
    tenant: Uuid,
    message: &OutboundMessage,
) -> ApiResult<Uuid> {
    let payload = serde_json::to_value(message)?;
    Ok(campus_db::jobs::enqueue(conn, Some(tenant), "notification", &payload, 100).await?)
}

//! Saved report filters and CSV execution.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::directory::{self, DirectoryRecord};
use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SavedReportRow {
    pub id: Uuid,
    pub name: String,
    pub module: String,
    pub filters: Value,
    pub columns: Value,
    pub is_shared: bool,
}

pub async fn list(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<SavedReportRow>> {
    sqlx::query_as::<_, SavedReportRow>(
        "SELECT id, name, module, filters, columns, is_shared
         FROM saved_reports WHERE institution_id = $1
         ORDER BY updated_at DESC LIMIT 100",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn save(
    conn: &mut PgConnection,
    tenant: Uuid,
    owner: Uuid,
    name: &str,
    module: &str,
    filters: &Value,
) -> DbResult<Uuid> {
    if name.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("name", "report name is required"),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO saved_reports (institution_id, owner_user_id, name, module, filters)
         VALUES ($1,$2,$3,$4,$5) RETURNING id",
    )
    .bind(tenant)
    .bind(owner)
    .bind(name.trim())
    .bind(module)
    .bind(filters)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

pub async fn delete(conn: &mut PgConnection, tenant: Uuid, id: Uuid) -> DbResult<bool> {
    let result = sqlx::query("DELETE FROM saved_reports WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Runs a module directory query and returns CSV text. `query` filters rows
/// case-insensitively on title/subtitle/status.
pub async fn run_csv(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    query: Option<&str>,
) -> DbResult<String> {
    let records: Vec<DirectoryRecord> = directory::export(conn, tenant, module, 5_000).await?;
    let needle = query.map(|q| q.to_lowercase()).filter(|q| !q.is_empty());
    fn field(value: &str) -> String {
        if value.contains([',', '"', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    }
    let mut out = String::from("id,title,subtitle,status\n");
    for record in records {
        if let Some(needle) = &needle {
            let haystack = format!(
                "{} {} {}",
                record.title.to_lowercase(),
                record.subtitle.to_lowercase(),
                record.status.to_lowercase()
            );
            if !haystack.contains(needle) {
                continue;
            }
        }
        out.push_str(
            &[
                field(&record.id.to_string()),
                field(&record.title),
                field(&record.subtitle),
                field(&record.status),
            ]
            .join(","),
        );
        out.push('\n');
    }
    Ok(out)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ReportRunRow {
    pub id: Uuid,
    pub module: Option<String>,
    pub format: String,
    pub status: String,
    pub row_count: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub created_by_name: Option<String>,
}

/// Records a finished export so the Reports screen can show its history.
pub async fn record_run(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    format: &str,
    row_count: usize,
    created_by: Uuid,
) -> DbResult<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO report_runs
           (institution_id, module, format, status, row_count, created_by, completed_at)
         VALUES ($1, $2, $3, 'ready', $4, $5, now())
         RETURNING id",
    )
    .bind(tenant)
    .bind(module)
    .bind(format)
    .bind(row_count.min(i32::MAX as usize) as i32)
    .bind(created_by)
    .fetch_one(conn)
    .await?;
    Ok(id)
}

pub async fn list_runs(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<ReportRunRow>> {
    Ok(sqlx::query_as::<_, ReportRunRow>(
        "SELECT r.id, r.module, r.format, r.status, r.row_count, r.created_at,
                u.display_name AS created_by_name
         FROM report_runs r
         LEFT JOIN users u ON u.id = r.created_by
         WHERE r.institution_id = $1
         ORDER BY r.created_at DESC
         LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

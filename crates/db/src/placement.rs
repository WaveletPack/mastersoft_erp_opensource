//! Placement drives and application pipeline.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DriveRow {
    pub id: Uuid,
    pub title: String,
    pub company_name: String,
    pub drive_date: NaiveDate,
    pub status: String,
    pub positions: Value,
    pub applications: i64,
    pub offers: i64,
}

pub async fn list_drives(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<DriveRow>> {
    sqlx::query_as::<_, DriveRow>(
        r#"SELECT d.id, d.title, c.name AS company_name, d.drive_date, d.status, d.positions,
                  (SELECT count(*) FROM placement_applications a WHERE a.drive_id = d.id)::bigint AS applications,
                  (SELECT count(*) FROM placement_applications a WHERE a.drive_id = d.id AND a.status = 'offered')::bigint AS offers
           FROM placement_drives d JOIN placement_companies c ON c.id = d.company_id
           WHERE d.institution_id = $1
           ORDER BY d.drive_date DESC LIMIT $2"#,
    )
    .bind(tenant)
    .bind(limit.clamp(1, 100))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ApplicationRow {
    pub id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub status: String,
    pub current_round: Option<String>,
    pub offer_minor: Option<i64>,
    pub applied_at: DateTime<Utc>,
}

pub async fn list_applications(
    conn: &mut PgConnection,
    tenant: Uuid,
    drive_id: Uuid,
) -> DbResult<Vec<ApplicationRow>> {
    sqlx::query_as::<_, ApplicationRow>(
        "SELECT a.id, s.full_name AS student_name, s.admission_number, a.status,
                a.current_round, a.offer_minor, a.applied_at
         FROM placement_applications a JOIN students s ON s.id = a.student_id
         WHERE a.institution_id = $1 AND a.drive_id = $2
         ORDER BY a.applied_at",
    )
    .bind(tenant)
    .bind(drive_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub const PIPELINE: [&str; 6] = [
    "applied",
    "shortlisted",
    "interviewed",
    "offered",
    "rejected",
    "withdrawn",
];

pub async fn update_application(
    conn: &mut PgConnection,
    tenant: Uuid,
    application_id: Uuid,
    status: &str,
    current_round: Option<&str>,
    offer_minor: Option<i64>,
) -> DbResult<bool> {
    if !PIPELINE.contains(&status) {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("status", "invalid pipeline status"),
        ));
    }
    if let Some(offer) = offer_minor
        && offer < 0
    {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("offer_minor", "cannot be negative"),
        ));
    }
    let result = sqlx::query(
        "UPDATE placement_applications
         SET status = $3, current_round = coalesce($4, current_round),
             offer_minor = coalesce($5, offer_minor), updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(application_id)
    .bind(status)
    .bind(current_round)
    .bind(offer_minor)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

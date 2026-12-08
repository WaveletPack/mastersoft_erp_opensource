//! Accreditation frameworks and collected data.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct FrameworkRow {
    pub id: Uuid,
    pub name: String,
    pub version: String,
    pub is_active: bool,
    pub entries: i64,
}

pub async fn list_frameworks(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<FrameworkRow>> {
    sqlx::query_as::<_, FrameworkRow>(
        "SELECT f.id, f.name, f.version, f.is_active,
                (SELECT count(*) FROM accreditation_data d WHERE d.framework_id = f.id)::bigint AS entries
         FROM accreditation_frameworks f
         WHERE f.institution_id = $1
         ORDER BY f.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DataRow {
    pub id: Uuid,
    pub section: String,
    pub metric: String,
    pub academic_year: Option<String>,
    pub value: Value,
    pub verified: bool,
    pub collected_at: DateTime<Utc>,
}

pub async fn list_data(
    conn: &mut PgConnection,
    tenant: Uuid,
    framework_id: Uuid,
) -> DbResult<Vec<DataRow>> {
    sqlx::query_as::<_, DataRow>(
        "SELECT d.id, d.section, d.metric, y.label AS academic_year, d.value, d.verified, d.collected_at
         FROM accreditation_data d
         LEFT JOIN academic_years y ON y.id = d.academic_year_id
         WHERE d.institution_id = $1 AND d.framework_id = $2
         ORDER BY d.section, d.metric",
    )
    .bind(tenant)
    .bind(framework_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Inserts or updates one metric for a framework/year.
pub async fn upsert_data(
    conn: &mut PgConnection,
    tenant: Uuid,
    framework_id: Uuid,
    section: &str,
    metric: &str,
    academic_year_id: Option<Uuid>,
    value: &Value,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    if section.trim().is_empty() || metric.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "metric",
                "section and metric are required",
            ),
        ));
    }
    let framework: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM accreditation_frameworks WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(framework_id)
    .fetch_optional(&mut *conn)
    .await?;
    if framework.is_none() {
        return Err(DbError::NotFound);
    }
    let row: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO accreditation_data
             (institution_id, framework_id, section, metric, academic_year_id, value, collected_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7)
           ON CONFLICT (framework_id, section, metric, academic_year_id)
           DO UPDATE SET value = EXCLUDED.value, collected_by = EXCLUDED.collected_by,
                         collected_at = now(), verified = false
           RETURNING id"#,
    )
    .bind(tenant)
    .bind(framework_id)
    .bind(section.trim())
    .bind(metric.trim())
    .bind(academic_year_id)
    .bind(value)
    .bind(actor)
    .fetch_one(&mut *conn)
    .await?;
    Ok(row.0)
}

pub async fn delete_data(conn: &mut PgConnection, tenant: Uuid, id: Uuid) -> DbResult<bool> {
    let result =
        sqlx::query("DELETE FROM accreditation_data WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(id)
            .execute(conn)
            .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn set_verified(
    conn: &mut PgConnection,
    tenant: Uuid,
    id: Uuid,
    verified: bool,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE accreditation_data SET verified = $3 WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(id)
    .bind(verified)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

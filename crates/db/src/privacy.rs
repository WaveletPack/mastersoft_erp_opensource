//! Consent records, personal-data export and retention.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ConsentRow {
    pub id: Uuid,
    pub purpose: String,
    pub granted: bool,
    pub notes: Option<String>,
    pub recorded_at: DateTime<Utc>,
}

/// The latest consent per purpose for a student.
pub async fn list_consents(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
) -> DbResult<Vec<ConsentRow>> {
    Ok(sqlx::query_as::<_, ConsentRow>(
        "SELECT DISTINCT ON (purpose) id, purpose, granted, notes, recorded_at
         FROM consent_records
         WHERE institution_id = $1 AND student_id = $2
         ORDER BY purpose, recorded_at DESC",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(conn)
    .await?)
}

pub async fn record_consent(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    purpose: &str,
    granted: bool,
    notes: Option<&str>,
    recorded_by: Uuid,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if purpose.trim().is_empty() || purpose.len() > 60 {
        return Err(DbError::Domain(DomainError::validation(
            "unknown consent purpose",
        )));
    }
    let student: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM students
         WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if student.is_none() {
        return Err(DbError::Domain(DomainError::not_found("student")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        // clock_timestamp(), not now(), so several consents recorded in one
        // transaction still have a strict order.
        "INSERT INTO consent_records
           (institution_id, student_id, purpose, granted, notes, recorded_by, recorded_at)
         VALUES ($1, $2, $3, $4, $5, $6, clock_timestamp())
         RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(purpose.trim())
    .bind(granted)
    .bind(notes.map(str::trim).filter(|v| !v.is_empty()))
    .bind(recorded_by)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Everything personal held about one student, as a portable JSON document.
pub async fn export_student_data(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
) -> DbResult<serde_json::Value> {
    let profile: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT to_jsonb(s) - 'institution_id'
         FROM students s WHERE s.institution_id = $1 AND s.id = $2",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(profile) = profile else {
        return Err(crate::error::DbError::NotFound);
    };
    let guardians: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT to_jsonb(g) - 'institution_id' FROM student_guardians g
         WHERE g.institution_id = $1 AND g.student_id = $2 ORDER BY g.name",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let documents: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('kind', kind, 'file_name', file_name,
                                  'status', status, 'created_at', created_at)
         FROM student_documents
         WHERE institution_id = $1 AND student_id = $2 ORDER BY created_at",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let invoices: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('invoice_number', invoice_number, 'issued_on', issued_on,
                                  'due_on', due_on, 'total_minor', total_minor,
                                  'paid_minor', paid_minor, 'status', status)
         FROM fee_invoices
         WHERE institution_id = $1 AND student_id = $2 ORDER BY due_on",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let payments: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('receipt_number', receipt_number, 'amount_minor', amount_minor,
                                  'method', method, 'paid_at', paid_at, 'status', status)
         FROM fee_payments
         WHERE institution_id = $1 AND student_id = $2 ORDER BY paid_at",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let results: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('term', t.name, 'sgpa_hundredths', r.sgpa_hundredths,
                                  'cgpa_hundredths', r.cgpa_hundredths, 'status', r.status)
         FROM results r JOIN terms t ON t.id = r.term_id
         WHERE r.institution_id = $1 AND r.student_id = $2 ORDER BY t.sequence",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let leaves: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('leave_type', leave_type, 'starts_on', starts_on,
                                  'ends_on', ends_on, 'status', status)
         FROM student_leaves
         WHERE institution_id = $1 AND student_id = $2 ORDER BY starts_on",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let consents = list_consents(&mut *conn, tenant, student_id).await?;
    Ok(serde_json::json!({
        "exported_at": Utc::now().to_rfc3339(),
        "student": profile,
        "guardians": guardians,
        "documents": documents,
        "fee_invoices": invoices,
        "fee_payments": payments,
        "results": results,
        "leaves": leaves,
        "consents": consents,
    }))
}

/// Hard-deletes students soft-deleted more than `older_than_days` ago and
/// returns how many were purged. Related rows cascade; stored documents remain
/// in the object store for the operator to prune with the RUNBOOK procedure.
pub async fn purge_soft_deleted_students(
    conn: &mut PgConnection,
    tenant: Uuid,
    older_than_days: i32,
) -> DbResult<u64> {
    use campus_domain::DomainError;
    if older_than_days < 30 {
        return Err(DbError::Domain(DomainError::validation(
            "retention is at least 30 days",
        )));
    }
    let result = sqlx::query(
        "DELETE FROM students
         WHERE institution_id = $1 AND deleted_at IS NOT NULL
           AND deleted_at < now() - make_interval(days => $2)",
    )
    .bind(tenant)
    .bind(older_than_days)
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

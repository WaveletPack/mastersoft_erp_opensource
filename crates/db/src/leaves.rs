//! Student leave requests and their approval.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StudentLeaveRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub leave_type: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub days: i32,
    pub reason: String,
    pub status: String,
    pub decided_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_student_leaves(
    conn: &mut PgConnection,
    tenant: Uuid,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<Vec<StudentLeaveRow>> {
    Ok(sqlx::query_as::<_, StudentLeaveRow>(
        "SELECT l.id, l.student_id, s.full_name AS student_name, s.admission_number,
                l.leave_type, l.starts_on, l.ends_on, l.days, l.reason, l.status,
                l.decided_at, l.created_at
         FROM student_leaves l
         JOIN students s ON s.id = l.student_id
         WHERE l.institution_id = $1 AND ($2::text IS NULL OR l.status = $2)
         ORDER BY l.created_at DESC
         LIMIT $3 OFFSET $4",
    )
    .bind(tenant)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(conn)
    .await?)
}

/// The student record linked to a user account, if any.
pub async fn own_student_id(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
) -> DbResult<Option<Uuid>> {
    Ok(sqlx::query_as::<_, (Uuid,)>(
        "SELECT id FROM students WHERE institution_id = $1 AND user_id = $2 LIMIT 1",
    )
    .bind(tenant)
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|(id,)| id))
}

pub async fn request_student_leave(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    leave_type: &str,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    reason: &str,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if ends_on < starts_on {
        return Err(DbError::Domain(DomainError::validation(
            "the leave ends before it starts",
        )));
    }
    if reason.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a leave needs a reason",
        )));
    }
    let leave_type = if leave_type.trim().is_empty() {
        "medical"
    } else {
        leave_type.trim()
    };
    if leave_type.len() > 40 {
        return Err(DbError::Domain(DomainError::validation(
            "unknown leave type",
        )));
    }
    let exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM students
         WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if exists.is_none() {
        return Err(DbError::Domain(DomainError::not_found("student")));
    }
    let days = (ends_on - starts_on).num_days() as i32 + 1;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO student_leaves
           (institution_id, student_id, leave_type, starts_on, ends_on, days, reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(leave_type)
    .bind(starts_on)
    .bind(ends_on)
    .bind(days)
    .bind(reason.trim())
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Approves or rejects a pending leave. Returns false when it was not pending.
pub async fn decide_student_leave(
    conn: &mut PgConnection,
    tenant: Uuid,
    leave_id: Uuid,
    approve: bool,
    approved_by: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE student_leaves
         SET status = CASE WHEN $3 THEN 'approved' ELSE 'rejected' END,
             approved_by = $4,
             decided_at = now(),
             updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'pending'",
    )
    .bind(tenant)
    .bind(leave_id)
    .bind(approve)
    .bind(approved_by)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

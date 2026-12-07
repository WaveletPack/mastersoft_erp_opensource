//! Examinations, marks entry and result publication.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct EventRow {
    pub id: Uuid,
    pub name: String,
    pub subject_name: String,
    pub exam_date: NaiveDate,
    pub max_marks: i32,
    pub exam_type: String,
    pub status: String,
}

pub async fn list_events(
    conn: &mut PgConnection,
    tenant: Uuid,
    _term_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<EventRow>> {
    sqlx::query_as::<_, EventRow>(
        r#"SELECT e.id, e.name, sub.name AS subject_name, e.exam_date, e.max_marks, e.exam_type, e.status
           FROM exam_events e
           JOIN subjects sub ON sub.id = e.subject_id
           WHERE e.institution_id = $1
           ORDER BY e.exam_date DESC
           LIMIT $2"#,
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MarkRosterRow {
    pub student_id: Uuid,
    pub admission_number: String,
    pub full_name: String,
    pub obtained: Option<f64>,
    pub moderated: Option<f64>,
    pub max_marks: f64,
}

/// Roster for one exam event: students in the programme, with existing marks.
pub async fn mark_roster(
    conn: &mut PgConnection,
    tenant: Uuid,
    event_id: Uuid,
) -> DbResult<Vec<MarkRosterRow>> {
    sqlx::query_as::<_, MarkRosterRow>(
        r#"SELECT st.id AS student_id, st.admission_number, st.full_name,
                  m.obtained::float8 AS obtained, m.moderated::float8 AS moderated,
                  e.max_marks::float8 AS max_marks
           FROM exam_events e
           JOIN subjects sub ON sub.id = e.subject_id
           JOIN students st ON st.institution_id = $1 AND st.deleted_at IS NULL
                AND (sub.program_id IS NULL OR st.program_id = sub.program_id)
           LEFT JOIN marks m ON m.exam_event_id = e.id AND m.student_id = st.id
                AND m.component = 'theory'
           WHERE e.institution_id = $1 AND e.id = $2
           ORDER BY st.admission_number
           LIMIT 200"#,
    )
    .bind(tenant)
    .bind(event_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Saves marks for an event. `entries` is (student_id, obtained).
pub async fn save_marks(
    conn: &mut PgConnection,
    tenant: Uuid,
    event_id: Uuid,
    entries: &[(Uuid, Option<f64>)],
    actor: Uuid,
) -> DbResult<u64> {
    let (max_marks,): (i32,) =
        sqlx::query_as("SELECT max_marks FROM exam_events WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(DbError::NotFound)?;
    let mut written = 0u64;
    for (student_id, obtained) in entries {
        if let Some(value) = obtained
            && (*value < 0.0 || *value > f64::from(max_marks))
        {
            return Err(DbError::Domain(
                campus_domain::DomainError::field_validation(
                    "obtained",
                    "marks must be between 0 and the maximum",
                ),
            ));
        }
        let result = sqlx::query(
            r#"INSERT INTO marks (institution_id, exam_event_id, student_id, component, obtained, max_marks, entered_by)
               VALUES ($1,$2,$3,'theory',$4::float8::numeric,$5,$6)
               ON CONFLICT (exam_event_id, student_id, component)
               DO UPDATE SET obtained = EXCLUDED.obtained, entered_by = EXCLUDED.entered_by,
                             updated_at = now(), version = marks.version + 1"#,
        )
        .bind(tenant)
        .bind(event_id)
        .bind(student_id)
        .bind(obtained)
        .bind(f64::from(max_marks))
        .bind(actor)
        .execute(&mut *conn)
        .await?;
        written += result.rows_affected();
    }
    Ok(written)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ResultRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub term_name: String,
    pub sgpa_hundredths: Option<i32>,
    pub cgpa_hundredths: Option<i32>,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
}

pub async fn list_results(
    conn: &mut PgConnection,
    tenant: Uuid,
    term_id: Option<Uuid>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<Vec<ResultRow>> {
    sqlx::query_as::<_, ResultRow>(
        r#"SELECT r.id, r.student_id, st.full_name AS student_name, st.admission_number,
                  t.name AS term_name, r.sgpa_hundredths, r.cgpa_hundredths, r.status, r.published_at
           FROM results r
           JOIN students st ON st.id = r.student_id
           JOIN terms t ON t.id = r.term_id
           WHERE r.institution_id = $1
             AND ($2::uuid IS NULL OR r.term_id = $2)
             AND ($3::text IS NULL OR r.status = $3)
           ORDER BY st.admission_number
           LIMIT $4 OFFSET $5"#,
    )
    .bind(tenant)
    .bind(term_id)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Publishes every approved result for a term whose embargo has lifted.
pub async fn publish_results(
    conn: &mut PgConnection,
    tenant: Uuid,
    term_id: Uuid,
    actor: Uuid,
) -> DbResult<u64> {
    let result = sqlx::query(
        r#"UPDATE results
           SET status = 'published', published_at = now(), published_by = $3
           WHERE institution_id = $1 AND term_id = $2 AND status = 'approved'
             AND (embargo_until IS NULL OR embargo_until <= now())"#,
    )
    .bind(tenant)
    .bind(term_id)
    .bind(actor)
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

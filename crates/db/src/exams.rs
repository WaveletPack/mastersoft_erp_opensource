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

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct GradingScaleRow {
    pub id: Uuid,
    pub name: String,
    pub bands: serde_json::Value,
    pub is_default: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GradeBand {
    pub grade: String,
    pub min_bp: i32,
    pub max_bp: i32,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ExamSchemeRow {
    pub id: Uuid,
    pub name: String,
    pub program_id: Option<Uuid>,
    pub program_name: Option<String>,
    pub term_id: Option<Uuid>,
    pub components: serde_json::Value,
    pub grading_scale_id: Option<Uuid>,
    pub pass_percent_bp: i32,
    pub is_active: bool,
    pub events: i64,
}

pub async fn list_grading_scales(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<GradingScaleRow>> {
    Ok(sqlx::query_as::<_, GradingScaleRow>(
        "SELECT id, name, bands, is_default
         FROM grading_scales
         WHERE institution_id = $1
         ORDER BY is_default DESC, name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_grading_scale(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    bands: &[GradeBand],
    make_default: bool,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a grading scale needs a name",
        )));
    }
    if bands.is_empty() || bands.len() > 30 {
        return Err(DbError::Domain(DomainError::validation(
            "a grading scale needs between 1 and 30 bands",
        )));
    }
    let mut sorted = bands.to_vec();
    sorted.sort_by_key(|band| band.min_bp);
    let mut previous_max: Option<i32> = None;
    for band in &sorted {
        if band.grade.trim().is_empty() {
            return Err(DbError::Domain(DomainError::validation(
                "every band needs a grade",
            )));
        }
        if band.min_bp < 0 || band.max_bp > 10_000 || band.min_bp > band.max_bp {
            return Err(DbError::Domain(DomainError::validation(
                "band percentages must be between 0 and 100%",
            )));
        }
        if previous_max.is_some_and(|max| band.min_bp <= max) {
            return Err(DbError::Domain(DomainError::validation(
                "grade bands cannot overlap",
            )));
        }
        previous_max = Some(band.max_bp);
    }
    let payload = serde_json::to_value(&sorted).map_err(|e| DbError::Integrity(e.to_string()))?;
    if make_default {
        sqlx::query(
            "UPDATE grading_scales SET is_default = false
             WHERE institution_id = $1 AND is_default",
        )
        .bind(tenant)
        .execute(&mut *conn)
        .await?;
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO grading_scales (institution_id, name, bands, is_default)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(name.trim())
    .bind(&payload)
    .bind(make_default)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "grading scale"))?;
    Ok(id)
}

pub async fn set_default_grading_scale(
    conn: &mut PgConnection,
    tenant: Uuid,
    scale_id: Uuid,
) -> DbResult<bool> {
    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM grading_scales WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(scale_id)
            .fetch_optional(&mut *conn)
            .await?;
    if exists.is_none() {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE grading_scales SET is_default = (id = $2), updated_at = now()
         WHERE institution_id = $1",
    )
    .bind(tenant)
    .bind(scale_id)
    .execute(&mut *conn)
    .await?;
    Ok(true)
}

pub async fn list_exam_schemes(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<ExamSchemeRow>> {
    Ok(sqlx::query_as::<_, ExamSchemeRow>(
        "SELECT s.id, s.name, s.program_id, p.name AS program_name, s.term_id,
                s.components, s.grading_scale_id, s.pass_percent_bp, s.is_active,
                (SELECT count(*) FROM exam_events e WHERE e.scheme_id = s.id)::bigint AS events
         FROM exam_schemes s
         LEFT JOIN programs p ON p.id = s.program_id
         WHERE s.institution_id = $1
         ORDER BY s.is_active DESC, s.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_exam_scheme(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    program_id: Option<Uuid>,
    term_id: Option<Uuid>,
    components: &[serde_json::Value],
    grading_scale_id: Option<Uuid>,
    pass_percent_bp: i32,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "an exam scheme needs a name",
        )));
    }
    if !(0..=10_000).contains(&pass_percent_bp) {
        return Err(DbError::Domain(DomainError::validation(
            "the pass percentage must be between 0 and 100%",
        )));
    }
    let mut weight = 0i32;
    for component in components {
        let name = component.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let weight_bp = component
            .get("weight_bp")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if name.trim().is_empty() || weight_bp <= 0 || weight_bp > 10_000 {
            return Err(DbError::Domain(DomainError::validation(
                "every component needs a name and a weight between 0 and 100%",
            )));
        }
        weight += weight_bp as i32;
    }
    if !components.is_empty() && weight != 10_000 {
        return Err(DbError::Domain(DomainError::validation(
            "component weights must add up to 100%",
        )));
    }
    if let Some(scale) = grading_scale_id {
        let exists: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM grading_scales WHERE institution_id = $1 AND id = $2")
                .bind(tenant)
                .bind(scale)
                .fetch_optional(&mut *conn)
                .await?;
        if exists.is_none() {
            return Err(DbError::Domain(DomainError::not_found("grading scale")));
        }
    }
    let payload =
        serde_json::to_value(components).map_err(|e| DbError::Integrity(e.to_string()))?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO exam_schemes
           (institution_id, program_id, term_id, name, components, grading_scale_id, pass_percent_bp)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(tenant)
    .bind(program_id)
    .bind(term_id)
    .bind(name.trim())
    .bind(&payload)
    .bind(grading_scale_id)
    .bind(pass_percent_bp)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn set_exam_scheme_active(
    conn: &mut PgConnection,
    tenant: Uuid,
    scheme_id: Uuid,
    active: bool,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE exam_schemes SET is_active = $3, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(scheme_id)
    .bind(active)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

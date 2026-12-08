//! OBE outcomes, mappings and attainment.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ProgramOutcomeRow {
    pub id: Uuid,
    pub code: String,
    pub statement: String,
    pub program_id: Uuid,
}

pub async fn list_program_outcomes(
    conn: &mut PgConnection,
    tenant: Uuid,
    program_id: Option<Uuid>,
) -> DbResult<Vec<ProgramOutcomeRow>> {
    sqlx::query_as::<_, ProgramOutcomeRow>(
        "SELECT id, code, statement, program_id FROM obe_program_outcomes
         WHERE institution_id = $1 AND ($2::uuid IS NULL OR program_id = $2)
         ORDER BY code",
    )
    .bind(tenant)
    .bind(program_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct CourseOutcomeRow {
    pub id: Uuid,
    pub code: String,
    pub statement: String,
    pub subject_id: Uuid,
}

pub async fn list_course_outcomes(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Option<Uuid>,
) -> DbResult<Vec<CourseOutcomeRow>> {
    sqlx::query_as::<_, CourseOutcomeRow>(
        "SELECT id, code, statement, subject_id FROM obe_course_outcomes
         WHERE institution_id = $1 AND ($2::uuid IS NULL OR subject_id = $2)
         ORDER BY code",
    )
    .bind(tenant)
    .bind(subject_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MappingRow {
    pub course_outcome_id: Uuid,
    pub program_outcome_id: Uuid,
    pub level: i16,
}

pub async fn list_mappings(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Uuid,
) -> DbResult<Vec<MappingRow>> {
    sqlx::query_as::<_, MappingRow>(
        "SELECT m.course_outcome_id, m.program_outcome_id, m.level
         FROM obe_co_po_mappings m
         JOIN obe_course_outcomes co ON co.id = m.course_outcome_id
         WHERE m.institution_id = $1 AND co.subject_id = $2
         ORDER BY m.course_outcome_id, m.program_outcome_id",
    )
    .bind(tenant)
    .bind(subject_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Sets a mapping level (0 removes it).
pub async fn set_mapping(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_outcome: Uuid,
    program_outcome: Uuid,
    level: i16,
) -> DbResult<bool> {
    if !(0..=3).contains(&level) {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("level", "must be 0-3"),
        ));
    }
    if level == 0 {
        let result = sqlx::query(
            "DELETE FROM obe_co_po_mappings
             WHERE institution_id = $1 AND course_outcome_id = $2 AND program_outcome_id = $3",
        )
        .bind(tenant)
        .bind(course_outcome)
        .bind(program_outcome)
        .execute(conn)
        .await?;
        return Ok(result.rows_affected() > 0);
    }
    sqlx::query(
        "INSERT INTO obe_co_po_mappings
           (institution_id, course_outcome_id, program_outcome_id, level)
         VALUES ($1,$2,$3,$4)
         ON CONFLICT (course_outcome_id, program_outcome_id)
         DO UPDATE SET level = EXCLUDED.level",
    )
    .bind(tenant)
    .bind(course_outcome)
    .bind(program_outcome)
    .bind(level)
    .execute(conn)
    .await?;
    Ok(true)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AttainmentRow {
    pub course_outcome_id: Uuid,
    pub attainment_bp: i32,
}

pub async fn list_attainment(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Uuid,
    term_id: Option<Uuid>,
) -> DbResult<Vec<AttainmentRow>> {
    sqlx::query_as::<_, AttainmentRow>(
        "SELECT course_outcome_id, attainment_bp FROM obe_attainment
         WHERE institution_id = $1 AND subject_id = $2
           AND ($3::uuid IS NULL OR term_id = $3)
         ORDER BY course_outcome_id",
    )
    .bind(tenant)
    .bind(subject_id)
    .bind(term_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn upsert_attainment(
    conn: &mut PgConnection,
    tenant: Uuid,
    term_id: Uuid,
    subject_id: Uuid,
    course_outcome: Uuid,
    attainment_bp: i32,
) -> DbResult<Uuid> {
    if !(0..=10_000).contains(&attainment_bp) {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("attainment_bp", "must be 0-10000"),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO obe_attainment
           (institution_id, term_id, subject_id, course_outcome_id, attainment_bp)
         VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (term_id, course_outcome_id)
         DO UPDATE SET attainment_bp = EXCLUDED.attainment_bp, subject_id = EXCLUDED.subject_id,
                       computed_at = now()
         RETURNING id",
    )
    .bind(tenant)
    .bind(term_id)
    .bind(subject_id)
    .bind(course_outcome)
    .bind(attainment_bp)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

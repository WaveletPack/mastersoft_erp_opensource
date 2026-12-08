//! Student information system queries.

use chrono::NaiveDate;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

/// One row of the student directory (list view).
#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StudentListRow {
    pub id: Uuid,
    pub admission_number: String,
    pub roll_number: Option<String>,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub program_name: Option<String>,
    pub section_name: Option<String>,
    pub batch_name: Option<String>,
    pub category: String,
    pub admitted_on: Option<NaiveDate>,
    /// Populated only by list queries that request a total.
    #[sqlx(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_count: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct StudentFilter {
    pub query: Option<String>,
    pub status: Option<String>,
    pub program_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub batch_id: Option<Uuid>,
}

/// Page of students plus total count. The total is computed in the same
/// statement with a window function when requested, avoiding a second scan.
pub async fn list_students(
    conn: &mut PgConnection,
    tenant: Uuid,
    filter: &StudentFilter,
    limit: i64,
    offset: i64,
    with_total: bool,
) -> DbResult<(Vec<StudentListRow>, Option<i64>)> {
    const COLUMNS: &str = "s.id, s.admission_number, s.roll_number, s.full_name, s.email, s.phone,
              s.status, p.name AS program_name, sec.name AS section_name,
              b.name AS batch_name, s.category, s.admitted_on";
    const REST: &str = "FROM students s
           LEFT JOIN programs p ON p.id = s.program_id
           LEFT JOIN sections sec ON sec.id = s.section_id
           LEFT JOIN batches b ON b.id = s.batch_id
           WHERE s.institution_id = $1 AND s.deleted_at IS NULL
             AND ($2::text IS NULL OR s.full_name ILIKE $2
                  OR s.admission_number ILIKE $2
                  OR coalesce(s.roll_number, '') ILIKE $2
                  OR coalesce(s.email, '') ILIKE $2)
             AND ($3::text IS NULL OR s.status = $3)
             AND ($4::uuid IS NULL OR s.program_id = $4)
             AND ($5::uuid IS NULL OR s.section_id = $5)
             AND ($6::uuid IS NULL OR s.batch_id = $6)
           ORDER BY s.full_name, s.id
           LIMIT $7 OFFSET $8";
    let search = filter.query.as_ref().map(|q| crate::like_pattern(q));
    let sql = if with_total {
        format!("SELECT {COLUMNS}, count(*) OVER () AS total_count {REST}")
    } else {
        format!("SELECT {COLUMNS} {REST}")
    };
    let rows = sqlx::query_as::<_, StudentListRow>(&sql)
        .bind(tenant)
        .bind(search.as_deref())
        .bind(filter.status.as_deref())
        .bind(filter.program_id)
        .bind(filter.section_id)
        .bind(filter.batch_id)
        .bind(limit.clamp(1, 200))
        .bind(offset.max(0))
        .fetch_all(&mut *conn)
        .await?;
    let total = if with_total {
        Some(rows.first().and_then(|row| row.total_count).unwrap_or(0))
    } else {
        None
    };
    Ok((rows, total))
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StudentDetail {
    pub id: Uuid,
    pub admission_number: String,
    pub roll_number: Option<String>,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub gender: Option<String>,
    pub category: String,
    pub status: String,
    pub admitted_on: Option<NaiveDate>,
    pub program_id: Option<Uuid>,
    pub program_name: Option<String>,
    pub batch_id: Option<Uuid>,
    pub batch_name: Option<String>,
    pub section_id: Option<Uuid>,
    pub section_name: Option<String>,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub address: Value,
    pub photo_url: Option<String>,
}

pub async fn get_student(
    conn: &mut PgConnection,
    tenant: Uuid,
    id: Uuid,
) -> DbResult<Option<StudentDetail>> {
    sqlx::query_as::<_, StudentDetail>(
        r#"SELECT s.id, s.admission_number, s.roll_number, s.full_name, s.email, s.phone,
                  s.date_of_birth, s.gender, s.category, s.status, s.admitted_on,
                  s.program_id, p.name AS program_name,
                  s.batch_id, b.name AS batch_name,
                  s.section_id, sec.name AS section_name,
                  coalesce((SELECT g.name FROM student_guardians g
                            WHERE g.student_id = s.id
                            ORDER BY g.is_primary DESC, g.name LIMIT 1), '') AS guardian_name,
                  coalesce((SELECT g.phone FROM student_guardians g
                            WHERE g.student_id = s.id
                            ORDER BY g.is_primary DESC, g.name LIMIT 1), '') AS guardian_phone,
                  s.address, s.photo_url
           FROM students s
           LEFT JOIN programs p ON p.id = s.program_id
           LEFT JOIN batches b ON b.id = s.batch_id
           LEFT JOIN sections sec ON sec.id = s.section_id
           WHERE s.institution_id = $1 AND s.id = $2 AND s.deleted_at IS NULL"#,
    )
    .bind(tenant)
    .bind(id)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone)]
pub struct NewStudent<'a> {
    pub full_name: &'a str,
    pub admission_number: &'a str,
    pub roll_number: Option<&'a str>,
    pub email: Option<&'a str>,
    pub phone: Option<&'a str>,
    pub date_of_birth: Option<NaiveDate>,
    pub gender: Option<&'a str>,
    pub category: &'a str,
    pub program_id: Option<Uuid>,
    pub batch_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub admitted_on: NaiveDate,
    pub guardian_name: &'a str,
    pub guardian_phone: &'a str,
}

pub async fn create_student(
    conn: &mut PgConnection,
    tenant: Uuid,
    input: &NewStudent<'_>,
) -> DbResult<Uuid> {
    if input.full_name.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("full_name", "name is required"),
        ));
    }
    if input.admission_number.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "admission_number",
                "admission number is required",
            ),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO students
             (institution_id, full_name, admission_number, roll_number, email, phone,
              date_of_birth, gender, category, program_id, batch_id, section_id, admitted_on)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
           RETURNING id"#,
    )
    .bind(tenant)
    .bind(input.full_name.trim())
    .bind(input.admission_number.trim())
    .bind(input.roll_number)
    .bind(input.email)
    .bind(input.phone)
    .bind(input.date_of_birth)
    .bind(input.gender)
    .bind(input.category)
    .bind(input.program_id)
    .bind(input.batch_id)
    .bind(input.section_id)
    .bind(input.admitted_on)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "student"))?;
    let student_id = row.0;
    if !input.guardian_name.trim().is_empty() {
        sqlx::query(
            "INSERT INTO student_guardians (institution_id, student_id, name, relation, phone, is_primary)
             VALUES ($1,$2,$3,'guardian',$4,true)",
        )
        .bind(tenant)
        .bind(student_id)
        .bind(input.guardian_name)
        .bind(if input.guardian_phone.trim().is_empty() { None } else { Some(input.guardian_phone) })
        .execute(&mut *conn)
        .await?;
    }
    Ok(student_id)
}

pub async fn update_student_status(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    to_status: &str,
    reason: &str,
    effective_on: NaiveDate,
    actor: Option<Uuid>,
) -> DbResult<()> {
    let current: Option<(String,)> = sqlx::query_as(
        "UPDATE students SET status = $3
         WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL
         RETURNING status",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(to_status)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((new_status,)) = current else {
        return Err(DbError::NotFound);
    };
    sqlx::query(
        r#"INSERT INTO student_status_history
             (institution_id, student_id, to_status, reason, effective_on, actor_user_id)
           VALUES ($1,$2,$3,$4,$5,$6)"#,
    )
    .bind(tenant)
    .bind(student_id)
    .bind(&new_status)
    .bind(reason)
    .bind(effective_on)
    .bind(actor)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn soft_delete_student(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE students SET deleted_at = now() WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct GuardianRow {
    pub id: Uuid,
    pub name: String,
    pub relation: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub occupation: Option<String>,
    pub is_primary: bool,
}

pub async fn list_guardians(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
) -> DbResult<Vec<GuardianRow>> {
    sqlx::query_as::<_, GuardianRow>(
        "SELECT id, name, relation, phone, email, occupation, is_primary
         FROM student_guardians WHERE institution_id = $1 AND student_id = $2
         ORDER BY is_primary DESC, name",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DocumentRow {
    pub id: Uuid,
    pub kind: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn list_documents(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
) -> DbResult<Vec<DocumentRow>> {
    sqlx::query_as::<_, DocumentRow>(
        "SELECT id, kind, file_name, content_type, size_bytes, status, notes, created_at
         FROM student_documents WHERE institution_id = $1 AND student_id = $2
         ORDER BY created_at DESC",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Headcount grouped by status for the dashboard.
pub async fn count_by_status(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<(String, i64)>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT status, count(*)::bigint FROM students
         WHERE institution_id = $1 AND deleted_at IS NULL GROUP BY status ORDER BY status",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StudentOption {
    pub id: Uuid,
    pub label: String,
}

/// Lightweight student picker used by fees, attendance, exams and hostel.
pub async fn student_lookup(
    conn: &mut PgConnection,
    tenant: Uuid,
    query: Option<&str>,
    limit: i64,
) -> DbResult<Vec<StudentOption>> {
    let search = query.map(crate::like_pattern);
    sqlx::query_as::<_, StudentOption>(
        r#"SELECT id, full_name || ' · ' || admission_number AS label
           FROM students
           WHERE institution_id = $1 AND deleted_at IS NULL
             AND ($2::text IS NULL OR full_name ILIKE $2 OR admission_number ILIKE $2)
           ORDER BY full_name LIMIT $3"#,
    )
    .bind(tenant)
    .bind(&search)
    .bind(limit.clamp(1, 100))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Moves students into another section (a promotion or re-shuffle) and
/// returns how many records changed.
pub async fn promote_students(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_ids: &[Uuid],
    section_id: Uuid,
) -> DbResult<u64> {
    use campus_domain::DomainError;
    if student_ids.is_empty() || student_ids.len() > 200 {
        return Err(DbError::Domain(DomainError::validation(
            "select between 1 and 200 students",
        )));
    }
    let section: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM sections WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(section_id)
            .fetch_optional(&mut *conn)
            .await?;
    if section.is_none() {
        return Err(DbError::Domain(DomainError::not_found("section")));
    }
    let mut changed = 0u64;
    for id in student_ids {
        let result = sqlx::query(
            "UPDATE students
             SET section_id = $3,
                 batch_id = coalesce((SELECT batch_id FROM sections WHERE id = $3), batch_id),
                 updated_at = now()
             WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
        )
        .bind(tenant)
        .bind(id)
        .bind(section_id)
        .execute(&mut *conn)
        .await?;
        changed += result.rows_affected();
    }
    Ok(changed)
}

/// Transfers a student to another programme and/or section.
pub async fn transfer_student(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    program_id: Option<Uuid>,
    section_id: Option<Uuid>,
) -> DbResult<()> {
    use campus_domain::DomainError;
    if program_id.is_none() && section_id.is_none() {
        return Err(DbError::Domain(DomainError::validation(
            "choose a programme or a section",
        )));
    }
    if let Some(program) = program_id {
        let exists: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM programs WHERE institution_id = $1 AND id = $2")
                .bind(tenant)
                .bind(program)
                .fetch_optional(&mut *conn)
                .await?;
        if exists.is_none() {
            return Err(DbError::Domain(DomainError::not_found("programme")));
        }
    }
    if let Some(section) = section_id {
        let exists: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM sections WHERE institution_id = $1 AND id = $2")
                .bind(tenant)
                .bind(section)
                .fetch_optional(&mut *conn)
                .await?;
        if exists.is_none() {
            return Err(DbError::Domain(DomainError::not_found("section")));
        }
    }
    let result = sqlx::query(
        "UPDATE students
         SET program_id = coalesce($3, program_id),
             section_id = coalesce($4, section_id),
             updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(program_id)
    .bind(section_id)
    .execute(&mut *conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

//! Question paper management: settings, needed subjects, expert selection,
//! faculty assignments, scrutiny and exam-session usage.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct QpSettingsRow {
    pub current_semester: String,
    pub upload_permission: bool,
    pub updated_at: DateTime<Utc>,
}

/// Reads the settings, creating the row with defaults on first use.
pub async fn settings(conn: &mut PgConnection, tenant: Uuid) -> DbResult<QpSettingsRow> {
    sqlx::query("INSERT INTO qp_settings (institution_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(tenant)
        .execute(&mut *conn)
        .await?;
    let row = sqlx::query_as::<_, QpSettingsRow>(
        "SELECT current_semester, upload_permission, updated_at
         FROM qp_settings WHERE institution_id = $1",
    )
    .bind(tenant)
    .fetch_one(conn)
    .await?;
    Ok(row)
}

pub async fn update_settings(
    conn: &mut PgConnection,
    tenant: Uuid,
    semester: &str,
    upload_permission: bool,
    updated_by: Uuid,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE qp_settings
         SET current_semester = $2, upload_permission = $3, updated_by = $4, updated_at = now()
         WHERE institution_id = $1",
    )
    .bind(tenant)
    .bind(semester)
    .bind(upload_permission)
    .bind(updated_by)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct NeededSubjectRow {
    pub needed_id: Option<Uuid>,
    pub subject_id: Uuid,
    pub subject_code: String,
    pub subject_name: String,
    pub program_name: Option<String>,
    pub degree_level: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub needed: bool,
    pub deadline: Option<NaiveDate>,
    pub selected_by: Option<String>,
    pub locked: bool,
    pub assigned_locked: bool,
    pub expert_count: i64,
    pub assigned_count: i64,
}

pub async fn list_needed(
    conn: &mut PgConnection,
    tenant: Uuid,
    department_id: Option<Uuid>,
    only_needed: bool,
) -> DbResult<Vec<NeededSubjectRow>> {
    Ok(sqlx::query_as::<_, NeededSubjectRow>(
        r#"SELECT n.id AS needed_id, s.id AS subject_id, s.code AS subject_code,
                  s.name AS subject_name, p.name AS program_name,
                  CASE WHEN p.level IN ('postgraduate','doctorate') THEN 'pg' ELSE 'ug' END AS degree_level,
                  p.department_id, d.name AS department_name,
                  coalesce(n.needed, false) AS needed, n.deadline, n.selected_by,
                  coalesce(n.locked, false) AS locked,
                  coalesce(n.assigned_locked, false) AS assigned_locked,
                  (SELECT count(*) FROM qp_needed_experts e WHERE e.needed_id = n.id)::bigint AS expert_count,
                  (SELECT count(*) FROM question_papers qp
                    WHERE qp.institution_id = s.institution_id AND qp.subject_id = s.id
                      AND qp.status <> 'cancelled')::bigint AS assigned_count
           FROM subjects s
           LEFT JOIN programs p ON p.id = s.program_id
           LEFT JOIN departments d ON d.id = p.department_id
           LEFT JOIN qp_needed_subjects n
             ON n.subject_id = s.id AND n.institution_id = s.institution_id
           WHERE s.institution_id = $1
             AND ($2::uuid IS NULL OR p.department_id = $2)
             AND (NOT $3 OR coalesce(n.needed, false))
           ORDER BY d.name NULLS LAST, s.code
           LIMIT 500"#,
    )
    .bind(tenant)
    .bind(department_id)
    .bind(only_needed)
    .fetch_all(conn)
    .await?)
}

/// Marks a subject as needing papers (or not) and returns the needed row id.
pub async fn upsert_needed(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Uuid,
    needed: bool,
    deadline: Option<NaiveDate>,
) -> DbResult<Uuid> {
    let id: Option<(Uuid,)> = sqlx::query_as(
        r#"INSERT INTO qp_needed_subjects (institution_id, subject_id, department_id, needed, deadline)
           SELECT $1, s.id, p.department_id, $3, $4::date
           FROM subjects s LEFT JOIN programs p ON p.id = s.program_id
           WHERE s.institution_id = $1 AND s.id = $2
           ON CONFLICT (institution_id, subject_id)
           DO UPDATE SET needed = EXCLUDED.needed, deadline = EXCLUDED.deadline, updated_at = now()
           RETURNING id"#,
    )
    .bind(tenant)
    .bind(subject_id)
    .bind(needed)
    .bind(deadline)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((id,)) = id else {
        return Err(DbError::NotFound);
    };
    if !needed {
        // A subject that no longer needs papers drops its expert nominations.
        sqlx::query("DELETE FROM qp_needed_experts WHERE institution_id = $1 AND needed_id = $2")
            .bind(tenant)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        sqlx::query(
            "UPDATE qp_needed_subjects
             SET locked = false, locked_at = NULL, selected_by = NULL, updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(id)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ExpertRow {
    pub needed_id: Uuid,
    pub faculty_user_id: Uuid,
    pub faculty_name: String,
    pub faculty_email: String,
    pub slot: i16,
    pub source: String,
}

pub async fn list_experts(
    conn: &mut PgConnection,
    tenant: Uuid,
    needed_id: Uuid,
) -> DbResult<Vec<ExpertRow>> {
    Ok(sqlx::query_as::<_, ExpertRow>(
        "SELECT e.needed_id, e.faculty_user_id, u.display_name AS faculty_name,
                u.email AS faculty_email, e.slot, e.source
         FROM qp_needed_experts e JOIN users u ON u.id = e.faculty_user_id
         WHERE e.institution_id = $1 AND e.needed_id = $2
         ORDER BY e.slot",
    )
    .bind(tenant)
    .bind(needed_id)
    .fetch_all(conn)
    .await?)
}

/// Replaces the expert list for a subject (at most three, in order).
pub async fn set_experts(
    conn: &mut PgConnection,
    tenant: Uuid,
    needed_id: Uuid,
    faculty_ids: &[Uuid],
    source: &str,
) -> DbResult<()> {
    if faculty_ids.len() > campus_domain::question_papers::MAX_EXPERTS {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "at most three experts can be nominated",
        )));
    }
    let needed: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM qp_needed_subjects WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(needed_id)
            .fetch_optional(&mut *conn)
            .await?;
    if needed.is_none() {
        return Err(DbError::NotFound);
    }
    sqlx::query("DELETE FROM qp_needed_experts WHERE institution_id = $1 AND needed_id = $2")
        .bind(tenant)
        .bind(needed_id)
        .execute(&mut *conn)
        .await?;
    for (index, faculty) in faculty_ids.iter().enumerate() {
        sqlx::query(
            "INSERT INTO qp_needed_experts (institution_id, needed_id, faculty_user_id, slot, source)
             SELECT $1, $2, u.id, $4, $5 FROM users u
             WHERE u.institution_id = $1 AND u.id = $3 AND u.deleted_at IS NULL",
        )
        .bind(tenant)
        .bind(needed_id)
        .bind(faculty)
        .bind(index as i16 + 1)
        .bind(source)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn lock_experts(
    conn: &mut PgConnection,
    tenant: Uuid,
    needed_id: Uuid,
    selected_by: &str,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE qp_needed_subjects
         SET locked = true, locked_at = now(), selected_by = $3, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(needed_id)
    .bind(selected_by)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

pub async fn unlock_experts(
    conn: &mut PgConnection,
    tenant: Uuid,
    needed_id: Uuid,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE qp_needed_subjects
         SET locked = false, locked_at = NULL, selected_by = NULL, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(needed_id)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct FacultyOptionRow {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub employment_type: String,
    pub assignment_count: i64,
}

pub async fn faculty_options(
    conn: &mut PgConnection,
    tenant: Uuid,
    department_id: Option<Uuid>,
) -> DbResult<Vec<FacultyOptionRow>> {
    Ok(sqlx::query_as::<_, FacultyOptionRow>(
        r#"SELECT DISTINCT ON (u.id) u.id AS user_id, u.display_name AS name, u.email,
                  s.department_id, d.name AS department_name,
                  coalesce(s.employment_type, 'full_time') AS employment_type,
                  (SELECT count(*) FROM question_papers qp
                    WHERE qp.institution_id = u.institution_id
                      AND qp.faculty_user_id = u.id
                      AND qp.usage_status = 'unused'
                      AND qp.status <> 'cancelled')::bigint AS assignment_count
           FROM users u
           JOIN user_roles ur ON ur.user_id = u.id
           JOIN roles r ON r.id = ur.role_id AND r.name = 'faculty'
           LEFT JOIN staff s ON s.user_id = u.id
           LEFT JOIN departments d ON d.id = s.department_id
           WHERE u.institution_id = $1 AND u.deleted_at IS NULL AND u.status = 'active'
             AND ($2::uuid IS NULL OR s.department_id = $2)
           ORDER BY u.id, d.name
           LIMIT 500"#,
    )
    .bind(tenant)
    .bind(department_id)
    .fetch_all(conn)
    .await?)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct PaperRow {
    pub id: Uuid,
    pub ref_no: String,
    pub subject_id: Uuid,
    pub subject_code: String,
    pub subject_name: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub faculty_user_id: Uuid,
    pub faculty_name: String,
    pub faculty_email: String,
    pub deadline: NaiveDate,
    pub status: String,
    pub usage_status: String,
    pub semester: String,
    pub degree_level: String,
    pub paper_type: String,
    pub review: i16,
    pub file_name: Option<String>,
    pub file_size: Option<i64>,
    pub has_file: bool,
    pub submitted_at: Option<DateTime<Utc>>,
    pub used_session: Option<String>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const PAPER_COLUMNS: &str = r#"qp.id, qp.ref_no, qp.subject_id, s.code AS subject_code,
    s.name AS subject_name, qp.department_id, d.name AS department_name,
    qp.faculty_user_id, u.display_name AS faculty_name, u.email AS faculty_email,
    qp.deadline, qp.status, qp.usage_status, qp.semester, qp.degree_level,
    qp.paper_type, qp.review, qp.file_name, qp.file_size,
    (qp.file_key IS NOT NULL) AS has_file, qp.submitted_at, qp.used_session,
    qp.used_at, qp.created_at"#;

const PAPER_JOINS: &str = r#"FROM question_papers qp
    JOIN subjects s ON s.id = qp.subject_id
    JOIN users u ON u.id = qp.faculty_user_id
    LEFT JOIN departments d ON d.id = qp.department_id"#;

#[allow(clippy::too_many_arguments)]
pub async fn list_papers(
    conn: &mut PgConnection,
    tenant: Uuid,
    faculty_user_id: Option<Uuid>,
    subject_id: Option<Uuid>,
    status: Option<&str>,
    semester: Option<&str>,
    usage_status: Option<&str>,
    query: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<(Vec<PaperRow>, i64)> {
    let search = query.map(crate::like_pattern);
    let filter = "WHERE qp.institution_id = $1
          AND ($2::uuid IS NULL OR qp.faculty_user_id = $2)
          AND ($3::uuid IS NULL OR qp.subject_id = $3)
          AND ($4::text IS NULL OR qp.status = $4)
          AND ($5::text IS NULL OR qp.semester = $5)
          AND ($6::text IS NULL OR qp.usage_status = $6)
          AND ($7::text IS NULL OR qp.ref_no ILIKE $7 ESCAPE '\\'
               OR s.name ILIKE $7 ESCAPE '\\' OR u.display_name ILIKE $7 ESCAPE '\\')";
    let rows_sql = format!(
        "SELECT {PAPER_COLUMNS} {PAPER_JOINS} {filter}
         ORDER BY qp.created_at DESC, qp.ref_no
         LIMIT $8 OFFSET $9"
    );
    let rows = sqlx::query_as::<_, PaperRow>(&rows_sql)
        .bind(tenant)
        .bind(faculty_user_id)
        .bind(subject_id)
        .bind(status)
        .bind(semester)
        .bind(usage_status)
        .bind(search.as_deref())
        .bind(limit.clamp(1, 200))
        .bind(offset.max(0))
        .fetch_all(&mut *conn)
        .await?;
    let count_sql = format!("SELECT count(*) {PAPER_JOINS} {filter}");
    let (total,): (i64,) = sqlx::query_as(&count_sql)
        .bind(tenant)
        .bind(faculty_user_id)
        .bind(subject_id)
        .bind(status)
        .bind(semester)
        .bind(usage_status)
        .bind(search.as_deref())
        .fetch_one(&mut *conn)
        .await?;
    Ok((rows, total))
}

pub async fn get_paper(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
) -> DbResult<PaperRow> {
    let sql =
        format!("SELECT {PAPER_COLUMNS} {PAPER_JOINS} WHERE qp.institution_id = $1 AND qp.id = $2");
    sqlx::query_as::<_, PaperRow>(&sql)
        .bind(tenant)
        .bind(paper_id)
        .fetch_optional(conn)
        .await?
        .ok_or(DbError::NotFound)
}

/// Highest existing sequence for a reference prefix.
pub async fn max_ref_sequence(
    conn: &mut PgConnection,
    tenant: Uuid,
    prefix: &str,
) -> DbResult<u32> {
    let refs: Vec<(String,)> = sqlx::query_as(
        "SELECT ref_no FROM question_papers
         WHERE institution_id = $1 AND ref_no LIKE $2 || '%'",
    )
    .bind(tenant)
    .bind(prefix)
    .fetch_all(conn)
    .await?;
    let refs = refs
        .into_iter()
        .map(|(reference,)| reference)
        .collect::<Vec<_>>();
    Ok(campus_domain::question_papers::next_reference_sequence(&refs, prefix) - 1)
}

#[derive(Debug, Clone)]
pub struct NewPaper {
    pub ref_no: String,
    pub subject_id: Uuid,
    pub department_id: Option<Uuid>,
    pub faculty_user_id: Uuid,
    pub deadline: NaiveDate,
    pub semester: String,
    pub degree_level: String,
    pub paper_type: String,
}

pub async fn insert_assignments(
    conn: &mut PgConnection,
    tenant: Uuid,
    papers: &[NewPaper],
) -> DbResult<u64> {
    let mut inserted = 0u64;
    for paper in papers {
        let result = sqlx::query(
            r#"INSERT INTO question_papers
                 (institution_id, ref_no, subject_id, department_id, faculty_user_id,
                  deadline, semester, degree_level, paper_type)
               SELECT $1, $2, s.id, $4, u.id, $5, $6, $7, $8
               FROM subjects s, users u
               WHERE s.institution_id = $1 AND s.id = $3
                 AND u.institution_id = $1 AND u.id = $9 AND u.deleted_at IS NULL"#,
        )
        .bind(tenant)
        .bind(&paper.ref_no)
        .bind(paper.subject_id)
        .bind(paper.department_id)
        .bind(paper.deadline)
        .bind(&paper.semester)
        .bind(&paper.degree_level)
        .bind(&paper.paper_type)
        .bind(paper.faculty_user_id)
        .execute(&mut *conn)
        .await?;
        if result.rows_affected() == 0 {
            return Err(DbError::Domain(campus_domain::DomainError::not_found(
                "subject or faculty",
            )));
        }
        inserted += result.rows_affected();
    }
    Ok(inserted)
}

/// Cancels still-uncollected assignments for a subject before a re-assign.
pub async fn cancel_assignments(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Uuid,
) -> DbResult<u64> {
    let result = sqlx::query(
        "UPDATE question_papers SET status = 'cancelled', updated_at = now()
         WHERE institution_id = $1 AND subject_id = $2 AND status = 'assigned'",
    )
    .bind(tenant)
    .bind(subject_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_assigned_locked(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Uuid,
    locked: bool,
    experts: &[Uuid],
) -> DbResult<()> {
    sqlx::query(
        "UPDATE qp_needed_subjects
         SET assigned_locked = $3, updated_at = now()
         WHERE institution_id = $1 AND subject_id = $2",
    )
    .bind(tenant)
    .bind(subject_id)
    .bind(locked)
    .execute(&mut *conn)
    .await?;
    if locked && !experts.is_empty() {
        let needed: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM qp_needed_subjects WHERE institution_id = $1 AND subject_id = $2",
        )
        .bind(tenant)
        .bind(subject_id)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some((needed_id,)) = needed {
            set_experts(&mut *conn, tenant, needed_id, experts, "coe").await?;
        }
    }
    Ok(())
}

/// Records a faculty upload. Only the assignee can upload, and only while the
/// paper is assigned or already uploaded (a re-upload replaces the file).
pub async fn save_paper_file(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
    faculty_user_id: Uuid,
    file_key: &str,
    file_name: &str,
    content_type: &str,
    file_size: i64,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE question_papers
         SET file_key = $4, file_name = $5, content_type = $6, file_size = $7,
             status = 'uploaded', submitted_at = now(), updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND faculty_user_id = $3
           AND status IN ('assigned','uploaded') AND usage_status = 'unused'",
    )
    .bind(tenant)
    .bind(paper_id)
    .bind(faculty_user_id)
    .bind(file_key)
    .bind(file_name)
    .bind(content_type)
    .bind(file_size)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::Domain(campus_domain::DomainError::conflict(
            "this paper cannot be uploaded (not yours, already completed or cancelled)",
        )));
    }
    Ok(())
}

pub async fn mark_completed(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
    faculty_user_id: Uuid,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE question_papers
         SET status = 'completed', locked_at = now(), updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND faculty_user_id = $3
           AND status = 'uploaded' AND usage_status = 'unused'",
    )
    .bind(tenant)
    .bind(paper_id)
    .bind(faculty_user_id)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::Domain(campus_domain::DomainError::conflict(
            "upload the paper before marking it complete",
        )));
    }
    Ok(())
}

/// The stored file for a paper, if any.
pub async fn paper_file(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
) -> DbResult<Option<(String, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT file_key, coalesce(file_name, 'question-paper'), coalesce(content_type, 'application/octet-stream')
         FROM question_papers
         WHERE institution_id = $1 AND id = $2 AND file_key IS NOT NULL",
    )
    .bind(tenant)
    .bind(paper_id)
    .fetch_optional(conn)
    .await?)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ScrutinyRow {
    pub id: Uuid,
    pub paper_id: Uuid,
    pub ref_no: String,
    pub subject_name: String,
    pub manager_user_id: Uuid,
    pub manager_name: String,
    pub status: String,
    pub paper_file_name: Option<String>,
    pub file_name: Option<String>,
    pub notes: Option<String>,
    pub assigned_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

pub async fn list_scrutiny(
    conn: &mut PgConnection,
    tenant: Uuid,
    manager_user_id: Option<Uuid>,
    status: Option<&str>,
) -> DbResult<Vec<ScrutinyRow>> {
    Ok(sqlx::query_as::<_, ScrutinyRow>(
        "SELECT sc.id, sc.paper_id, qp.ref_no, s.name AS subject_name,
                sc.manager_user_id, m.display_name AS manager_name, sc.status,
                qp.file_name AS paper_file_name, sc.file_name, sc.notes,
                sc.assigned_at, sc.completed_at
         FROM qp_scrutiny sc
         JOIN question_papers qp ON qp.id = sc.paper_id
         JOIN subjects s ON s.id = qp.subject_id
         JOIN users m ON m.id = sc.manager_user_id
         WHERE sc.institution_id = $1
           AND ($2::uuid IS NULL OR sc.manager_user_id = $2)
           AND ($3::text IS NULL OR sc.status = $3)
         ORDER BY sc.assigned_at DESC
         LIMIT 200",
    )
    .bind(tenant)
    .bind(manager_user_id)
    .bind(status)
    .fetch_all(conn)
    .await?)
}

/// Assigns a completed paper to a board manager for scrutiny.
pub async fn assign_scrutiny(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
    manager_user_id: Uuid,
    assigned_by: Uuid,
    notes: Option<&str>,
) -> DbResult<Uuid> {
    let paper: Option<(String,)> = sqlx::query_as(
        "SELECT file_key FROM question_papers
         WHERE institution_id = $1 AND id = $2 AND status = 'completed' AND file_key IS NOT NULL",
    )
    .bind(tenant)
    .bind(paper_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((original_key,)) = paper else {
        return Err(DbError::Domain(campus_domain::DomainError::conflict(
            "only a completed paper with a file can be sent for scrutiny",
        )));
    };
    let manager: Option<(Uuid,)> = sqlx::query_as(
        "SELECT u.id FROM users u WHERE u.institution_id = $1 AND u.id = $2
           AND u.deleted_at IS NULL AND u.status = 'active'",
    )
    .bind(tenant)
    .bind(manager_user_id)
    .fetch_optional(&mut *conn)
    .await?;
    if manager.is_none() {
        return Err(DbError::Domain(campus_domain::DomainError::not_found(
            "board manager",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO qp_scrutiny
           (institution_id, paper_id, manager_user_id, original_key, notes, assigned_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant)
    .bind(paper_id)
    .bind(manager_user_id)
    .bind(original_key)
    .bind(notes)
    .bind(assigned_by)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE question_papers SET status = 'in_scrutiny', review = 1, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(paper_id)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

/// Records the scrutinized revision. Only the assigned manager may upload.
pub async fn save_scrutiny_file(
    conn: &mut PgConnection,
    tenant: Uuid,
    scrutiny_id: Uuid,
    manager_user_id: Uuid,
    file_key: &str,
    file_name: &str,
    content_type: &str,
    file_size: i64,
    notes: Option<&str>,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE qp_scrutiny
         SET file_key = $4, file_name = $5, content_type = $6, file_size = $7,
             notes = coalesce($8, notes)
         WHERE institution_id = $1 AND id = $2 AND manager_user_id = $3 AND status = 'assigned'",
    )
    .bind(tenant)
    .bind(scrutiny_id)
    .bind(manager_user_id)
    .bind(file_key)
    .bind(file_name)
    .bind(content_type)
    .bind(file_size)
    .bind(notes)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::Domain(campus_domain::DomainError::conflict(
            "this scrutiny task is not yours or is already completed",
        )));
    }
    Ok(())
}

/// The scrutiny revision's stored file, if the manager uploaded one.
pub async fn scrutiny_file(
    conn: &mut PgConnection,
    tenant: Uuid,
    scrutiny_id: Uuid,
) -> DbResult<Option<(String, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT coalesce(file_key, original_key), coalesce(file_name, 'question-paper'),
                coalesce(content_type, 'application/octet-stream')
         FROM qp_scrutiny
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(scrutiny_id)
    .fetch_optional(conn)
    .await?)
}

/// Completes scrutiny: the revised file (when present) replaces the paper's
/// file and the paper is marked changes-completed.
pub async fn complete_scrutiny(
    conn: &mut PgConnection,
    tenant: Uuid,
    scrutiny_id: Uuid,
    manager_user_id: Uuid,
) -> DbResult<()> {
    let row: Option<(Uuid, Option<String>, Option<String>, Option<String>, Option<i64>)> =
        sqlx::query_as(
            "SELECT paper_id, file_key, file_name, content_type, file_size
             FROM qp_scrutiny
             WHERE institution_id = $1 AND id = $2 AND manager_user_id = $3 AND status = 'assigned'",
        )
        .bind(tenant)
        .bind(scrutiny_id)
        .bind(manager_user_id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some((paper_id, file_key, file_name, content_type, file_size)) = row else {
        return Err(DbError::Domain(campus_domain::DomainError::conflict(
            "this scrutiny task is not yours or is already completed",
        )));
    };
    if let Some(file_key) = file_key {
        sqlx::query(
            "UPDATE question_papers
             SET file_key = $3, file_name = coalesce($4, file_name),
                 content_type = coalesce($5, content_type), file_size = coalesce($6, file_size),
                 status = 'changes_completed', review = 2, updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(paper_id)
        .bind(file_key)
        .bind(file_name)
        .bind(content_type)
        .bind(file_size)
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query(
            "UPDATE question_papers
             SET status = 'changes_completed', review = 2, updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(paper_id)
        .execute(&mut *conn)
        .await?;
    }
    sqlx::query(
        "UPDATE qp_scrutiny SET status = 'completed', completed_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(scrutiny_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn scrutiny_managers(
    conn: &mut PgConnection,
    tenant: Uuid,
    department_id: Option<Uuid>,
) -> DbResult<Vec<(Uuid, String)>> {
    Ok(sqlx::query_as(
        "SELECT DISTINCT u.id, u.display_name
         FROM users u
         JOIN user_roles ur ON ur.user_id = u.id
         JOIN roles r ON r.id = ur.role_id AND r.name = 'hod'
         LEFT JOIN staff s ON s.user_id = u.id
         WHERE u.institution_id = $1 AND u.deleted_at IS NULL AND u.status = 'active'
           AND ($2::uuid IS NULL OR s.department_id = $2)
         ORDER BY u.display_name",
    )
    .bind(tenant)
    .bind(department_id)
    .fetch_all(conn)
    .await?)
}

/// Marks a paper used in an exam session. Usage is one-way.
pub async fn mark_used(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
    session: &str,
    semester: &str,
    degree: &str,
    regulation: &str,
    used_by: Uuid,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE question_papers
         SET usage_status = 'used', used_session = $3, used_semester = $4,
             used_degree = $5, regulation_used = $6, used_at = now(), used_by = $7,
             updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND usage_status = 'unused'
           AND status IN ('completed','changes_completed')",
    )
    .bind(tenant)
    .bind(paper_id)
    .bind(session)
    .bind(semester)
    .bind(degree)
    .bind(regulation)
    .bind(used_by)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::Domain(campus_domain::DomainError::conflict(
            "only a completed, unused paper can be marked used",
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Default, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StatusSummary {
    pub assigned: i64,
    pub uploaded: i64,
    pub completed: i64,
    pub in_scrutiny: i64,
    pub changes_completed: i64,
    pub cancelled: i64,
    pub used: i64,
    pub unused: i64,
}

pub async fn status_summary(
    conn: &mut PgConnection,
    tenant: Uuid,
    semester: &str,
) -> DbResult<StatusSummary> {
    Ok(sqlx::query_as::<_, StatusSummary>(
        "SELECT count(*) FILTER (WHERE status = 'assigned') AS assigned,
                count(*) FILTER (WHERE status = 'uploaded') AS uploaded,
                count(*) FILTER (WHERE status = 'completed') AS completed,
                count(*) FILTER (WHERE status = 'in_scrutiny') AS in_scrutiny,
                count(*) FILTER (WHERE status = 'changes_completed') AS changes_completed,
                count(*) FILTER (WHERE status = 'cancelled') AS cancelled,
                count(*) FILTER (WHERE usage_status = 'used') AS used,
                count(*) FILTER (WHERE usage_status = 'unused' AND status <> 'cancelled') AS unused
         FROM question_papers
         WHERE institution_id = $1 AND semester = $2",
    )
    .bind(tenant)
    .bind(semester)
    .fetch_one(conn)
    .await?)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct FacultyLoadRow {
    pub faculty_user_id: Uuid,
    pub faculty_name: String,
    pub department_name: Option<String>,
    pub assigned: i64,
    pub completed: i64,
    pub used: i64,
}

pub async fn faculty_load(
    conn: &mut PgConnection,
    tenant: Uuid,
    semester: &str,
) -> DbResult<Vec<FacultyLoadRow>> {
    Ok(sqlx::query_as::<_, FacultyLoadRow>(
        "SELECT u.id AS faculty_user_id, u.display_name AS faculty_name,
                d.name AS department_name,
                count(*) FILTER (WHERE qp.status <> 'cancelled') AS assigned,
                count(*) FILTER (WHERE qp.status IN ('completed','changes_completed','in_scrutiny')) AS completed,
                count(*) FILTER (WHERE qp.usage_status = 'used') AS used
         FROM question_papers qp
         JOIN users u ON u.id = qp.faculty_user_id
         LEFT JOIN staff s ON s.user_id = u.id
         LEFT JOIN departments d ON d.id = s.department_id
         WHERE qp.institution_id = $1 AND qp.semester = $2
         GROUP BY u.id, u.display_name, d.name
         ORDER BY assigned DESC, u.display_name",
    )
    .bind(tenant)
    .bind(semester)
    .fetch_all(conn)
    .await?)
}

/// Replaces a paper's file after an ERP Office edit. An edit is a revision of
/// the same paper, so the workflow status is kept.
pub async fn update_paper_file_from_office(
    conn: &mut PgConnection,
    tenant: Uuid,
    paper_id: Uuid,
    file_key: &str,
    file_name: &str,
    content_type: &str,
    file_size: i64,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE question_papers
         SET file_key = $3, file_name = $4, content_type = $5, file_size = $6,
             submitted_at = coalesce(submitted_at, now()), updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(paper_id)
    .bind(file_key)
    .bind(file_name)
    .bind(content_type)
    .bind(file_size)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

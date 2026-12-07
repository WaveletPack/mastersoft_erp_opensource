//! Attendance sessions and records.

use chrono::NaiveDate;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

pub const MARKS: [&str; 4] = ["present", "absent", "late", "excused"];

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SessionRow {
    pub id: Uuid,
    pub section_id: Uuid,
    pub section_name: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub faculty_name: Option<String>,
    pub session_date: NaiveDate,
    pub slot_start: i16,
    pub slot_end: i16,
    pub status: String,
    pub marked: i64,
    pub total_students: i64,
}

pub async fn list_sessions(
    conn: &mut PgConnection,
    tenant: Uuid,
    section_id: Option<Uuid>,
    on_date: Option<NaiveDate>,
    limit: i64,
) -> DbResult<Vec<SessionRow>> {
    sqlx::query_as::<_, SessionRow>(
        r#"SELECT s.id, s.section_id, sec.name AS section_name, s.subject_id, sub.name AS subject_name,
                  u.display_name AS faculty_name, s.session_date, s.slot_start, s.slot_end, s.status,
                  (SELECT count(*) FROM attendance_records r WHERE r.session_id = s.id)::bigint AS marked,
                  (SELECT count(*) FROM students st WHERE st.section_id = s.section_id AND st.deleted_at IS NULL AND st.status = 'active')::bigint AS total_students
           FROM attendance_sessions s
           JOIN sections sec ON sec.id = s.section_id
           JOIN subjects sub ON sub.id = s.subject_id
           LEFT JOIN users u ON u.id = s.faculty_user_id
           WHERE s.institution_id = $1
             AND ($2::uuid IS NULL OR s.section_id = $2)
             AND ($3::date IS NULL OR s.session_date = $3)
           ORDER BY s.session_date DESC, s.slot_start
           LIMIT $4"#,
    )
    .bind(tenant)
    .bind(section_id)
    .bind(on_date)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Finds or creates the session for a section/subject/date/slot.
pub async fn open_session(
    conn: &mut PgConnection,
    tenant: Uuid,
    section_id: Uuid,
    subject_id: Uuid,
    faculty_id: Uuid,
    session_date: NaiveDate,
    slot_start: i16,
    slot_end: i16,
) -> DbResult<Uuid> {
    let row: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO attendance_sessions
             (institution_id, section_id, subject_id, faculty_user_id, session_date, slot_start, slot_end)
           VALUES ($1,$2,$3,$4,$5,$6,$7)
           ON CONFLICT (section_id, subject_id, session_date, slot_start)
           DO UPDATE SET updated_at = now()
           RETURNING id"#,
    )
    .bind(tenant)
    .bind(section_id)
    .bind(subject_id)
    .bind(faculty_id)
    .bind(session_date)
    .bind(slot_start)
    .bind(slot_end)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct RosterRow {
    pub student_id: Uuid,
    pub admission_number: String,
    pub full_name: String,
    pub mark: Option<String>,
    pub remarks: Option<String>,
}

/// Every active student in the session's section, with any recorded mark.
pub async fn roster(
    conn: &mut PgConnection,
    tenant: Uuid,
    session_id: Uuid,
) -> DbResult<Vec<RosterRow>> {
    sqlx::query_as::<_, RosterRow>(
        r#"SELECT st.id AS student_id, st.admission_number, st.full_name, r.mark, r.remarks
           FROM attendance_sessions s
           JOIN students st ON st.section_id = s.section_id AND st.institution_id = $1
                AND st.deleted_at IS NULL AND st.status = 'active'
           LEFT JOIN attendance_records r ON r.session_id = s.id AND r.student_id = st.id
           WHERE s.institution_id = $1 AND s.id = $2
           ORDER BY st.admission_number"#,
    )
    .bind(tenant)
    .bind(session_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Upserts marks for a session and marks it submitted. Returns the number of
/// records written. Each entry is (student_id, mark).
pub async fn save_records(
    conn: &mut PgConnection,
    tenant: Uuid,
    session_id: Uuid,
    records: &[(Uuid, String)],
    actor: Uuid,
) -> DbResult<u64> {
    for (_, mark) in records {
        if !MARKS.contains(&mark.as_str()) {
            return Err(DbError::Domain(
                campus_domain::DomainError::field_validation(
                    "mark",
                    "must be present, absent, late or excused",
                ),
            ));
        }
    }
    let mut written = 0u64;
    for (student_id, mark) in records {
        let result = sqlx::query(
            r#"INSERT INTO attendance_records (institution_id, session_id, student_id, mark, recorded_by)
               VALUES ($1,$2,$3,$4,$5)
               ON CONFLICT (session_id, student_id)
               DO UPDATE SET mark = EXCLUDED.mark, recorded_by = EXCLUDED.recorded_by,
                             recorded_at = now(), version = attendance_records.version + 1"#,
        )
        .bind(tenant)
        .bind(session_id)
        .bind(student_id)
        .bind(mark)
        .bind(actor)
        .execute(&mut *conn)
        .await?;
        written += result.rows_affected();
    }
    sqlx::query(
        "UPDATE attendance_sessions SET status = 'submitted', marked_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(session_id)
    .execute(conn)
    .await?;
    Ok(written)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SubjectAttendance {
    pub subject_name: String,
    pub attended: i64,
    pub held: i64,
}

pub async fn student_summary(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
) -> DbResult<Vec<SubjectAttendance>> {
    sqlx::query_as::<_, SubjectAttendance>(
        r#"SELECT sub.name AS subject_name,
                  count(*) FILTER (WHERE r.mark IN ('present','late'))::bigint AS attended,
                  count(*) FILTER (WHERE r.mark <> 'excused')::bigint AS held
           FROM attendance_records r
           JOIN attendance_sessions s ON s.id = r.session_id
           JOIN subjects sub ON sub.id = s.subject_id
           WHERE r.institution_id = $1 AND r.student_id = $2
           GROUP BY sub.name ORDER BY sub.name"#,
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

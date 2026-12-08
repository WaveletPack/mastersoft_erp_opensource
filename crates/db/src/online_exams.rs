//! Online exams: question bank, exam sessions and student attempts.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct QuestionRow {
    pub id: Uuid,
    pub subject_id: Option<Uuid>,
    pub question: String,
    pub kind: String,
    pub options: Value,
    pub answer: Value,
    pub marks: i32,
    pub difficulty: String,
    pub tags: Vec<String>,
}

pub async fn list_questions(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<QuestionRow>> {
    sqlx::query_as::<_, QuestionRow>(
        "SELECT id, subject_id, question, kind, options, answer, marks, difficulty, tags
         FROM question_bank
         WHERE institution_id = $1 AND ($2::uuid IS NULL OR subject_id = $2)
         ORDER BY created_at DESC LIMIT $3",
    )
    .bind(tenant)
    .bind(subject_id)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[allow(clippy::too_many_arguments)]
pub async fn create_question(
    conn: &mut PgConnection,
    tenant: Uuid,
    subject_id: Option<Uuid>,
    question: &str,
    kind: &str,
    options: &Value,
    answer: &Value,
    marks: i32,
    difficulty: &str,
    tags: &[String],
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    if question.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("question", "required"),
        ));
    }
    if !matches!(kind, "mcq" | "multi" | "descriptive") {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "kind",
                "must be mcq, multi or descriptive",
            ),
        ));
    }
    if marks <= 0 {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("marks", "must be positive"),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO question_bank
           (institution_id, subject_id, question, kind, options, answer, marks, difficulty, tags, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING id",
    )
    .bind(tenant)
    .bind(subject_id)
    .bind(question.trim())
    .bind(kind)
    .bind(options)
    .bind(answer)
    .bind(marks)
    .bind(difficulty)
    .bind(tags)
    .bind(actor)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct OnlineExamRow {
    pub id: Uuid,
    pub title: String,
    pub duration_minutes: i32,
    pub opens_at: DateTime<Utc>,
    pub closes_at: DateTime<Utc>,
    pub questions: Value,
    pub attempts: i64,
}

pub async fn list_online_exams(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<OnlineExamRow>> {
    sqlx::query_as::<_, OnlineExamRow>(
        "SELECT e.id, e.title, e.duration_minutes, e.opens_at, e.closes_at, e.questions,
                (SELECT count(*) FROM online_exam_attempts a WHERE a.online_exam_id = e.id)::bigint AS attempts
         FROM online_exams e
         WHERE e.institution_id = $1
         ORDER BY e.opens_at DESC LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 100))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[allow(clippy::too_many_arguments)]
pub async fn create_online_exam(
    conn: &mut PgConnection,
    tenant: Uuid,
    exam_event_id: Option<Uuid>,
    title: &str,
    questions: &Value,
    duration_minutes: i32,
    opens_at: DateTime<Utc>,
    closes_at: DateTime<Utc>,
    shuffle: bool,
) -> DbResult<Uuid> {
    if title.trim().is_empty() || duration_minutes <= 0 || closes_at <= opens_at {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "title, positive duration and a closing time after opening are required",
        )));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO online_exams
           (institution_id, exam_event_id, title, questions, duration_minutes, opens_at, closes_at, shuffle)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id",
    )
    .bind(tenant)
    .bind(exam_event_id)
    .bind(title.trim())
    .bind(questions)
    .bind(duration_minutes)
    .bind(opens_at)
    .bind(closes_at)
    .bind(shuffle)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AttemptRow {
    pub id: Uuid,
    pub online_exam_id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub started_at: DateTime<Utc>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub answers: Value,
    pub score: Option<i32>,
    pub tab_switches: i32,
    pub last_saved_at: Option<DateTime<Utc>>,
    pub status: String,
}

/// Starts (or resumes) the single attempt a student may have per exam.
pub async fn start_attempt(
    conn: &mut PgConnection,
    tenant: Uuid,
    exam_id: Uuid,
    student_id: Uuid,
) -> DbResult<AttemptRow> {
    let exam: Option<(DateTime<Utc>, DateTime<Utc>, i32)> = sqlx::query_as(
        "SELECT opens_at, closes_at, duration_minutes FROM online_exams
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(exam_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (opens, closes, _) = exam.ok_or(DbError::NotFound)?;
    let now = Utc::now();
    if now < opens || now > closes {
        return Err(DbError::Conflict("exam window is not open".into()));
    }
    sqlx::query(
        "INSERT INTO online_exam_attempts
           (institution_id, online_exam_id, student_id, last_saved_at)
         VALUES ($1,$2,$3,now())
         ON CONFLICT (online_exam_id, student_id) DO UPDATE SET last_saved_at = now()",
    )
    .bind(tenant)
    .bind(exam_id)
    .bind(student_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query_as::<_, AttemptRow>(
        "SELECT a.id, a.online_exam_id, a.student_id, s.full_name AS student_name,
                a.started_at, a.submitted_at, a.answers, a.score, a.tab_switches,
                a.last_saved_at, a.status
         FROM online_exam_attempts a JOIN students s ON s.id = a.student_id
         WHERE a.institution_id = $1 AND a.online_exam_id = $2 AND a.student_id = $3",
    )
    .bind(tenant)
    .bind(exam_id)
    .bind(student_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(DbError::from)
}

/// Autosaves answers and the tab-switch counter. Refuses submitted attempts.
pub async fn save_attempt(
    conn: &mut PgConnection,
    tenant: Uuid,
    attempt_id: Uuid,
    answers: &Value,
    tab_switches: i32,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE online_exam_attempts
         SET answers = $3, tab_switches = greatest(tab_switches, $4), last_saved_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'in_progress'",
    )
    .bind(tenant)
    .bind(attempt_id)
    .bind(answers)
    .bind(tab_switches.max(0))
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn submit_attempt(
    conn: &mut PgConnection,
    tenant: Uuid,
    attempt_id: Uuid,
    answers: &Value,
    score: i32,
) -> DbResult<bool> {
    if score < 0 {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("score", "cannot be negative"),
        ));
    }
    let result = sqlx::query(
        "UPDATE online_exam_attempts
         SET answers = $3, score = $4, submitted_at = now(), status = 'submitted', last_saved_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'in_progress'",
    )
    .bind(tenant)
    .bind(attempt_id)
    .bind(answers)
    .bind(score)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn list_attempts(
    conn: &mut PgConnection,
    tenant: Uuid,
    exam_id: Uuid,
) -> DbResult<Vec<AttemptRow>> {
    sqlx::query_as::<_, AttemptRow>(
        "SELECT a.id, a.online_exam_id, a.student_id, s.full_name AS student_name,
                a.started_at, a.submitted_at, a.answers, a.score, a.tab_switches,
                a.last_saved_at, a.status
         FROM online_exam_attempts a JOIN students s ON s.id = a.student_id
         WHERE a.institution_id = $1 AND a.online_exam_id = $2
         ORDER BY a.started_at DESC",
    )
    .bind(tenant)
    .bind(exam_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

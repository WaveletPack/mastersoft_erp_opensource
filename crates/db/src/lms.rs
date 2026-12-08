//! LMS assignments, submissions and grading.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AssignmentRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_title: String,
    pub title: String,
    pub instructions: String,
    pub due_at: Option<DateTime<Utc>>,
    pub max_marks: i32,
    pub submissions: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SubmissionRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub content: Option<String>,
    pub submitted_at: DateTime<Utc>,
    pub marks: Option<i32>,
    pub feedback: Option<String>,
    pub graded_at: Option<DateTime<Utc>>,
}

pub async fn list_courses(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<(Uuid, String)>> {
    Ok(sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, title FROM lms_courses
         WHERE institution_id = $1 ORDER BY title",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn list_assignments(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<AssignmentRow>> {
    Ok(sqlx::query_as::<_, AssignmentRow>(
        "SELECT a.id, a.course_id, c.title AS course_title, a.title, a.instructions,
                a.due_at, a.max_marks,
                (SELECT count(*) FROM lms_submissions s WHERE s.assignment_id = a.id)::bigint AS submissions
         FROM lms_assignments a
         JOIN lms_courses c ON c.id = a.course_id
         WHERE a.institution_id = $1 AND ($2::uuid IS NULL OR a.course_id = $2)
         ORDER BY a.due_at DESC NULLS LAST, a.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn create_assignment(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Uuid,
    title: &str,
    instructions: &str,
    due_at: Option<DateTime<Utc>>,
    max_marks: i32,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if title.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "an assignment needs a title",
        )));
    }
    if max_marks <= 0 || max_marks > 1_000 {
        return Err(DbError::Domain(DomainError::validation(
            "max marks must be between 1 and 1000",
        )));
    }
    let course: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM lms_courses WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(course_id)
            .fetch_optional(&mut *conn)
            .await?;
    if course.is_none() {
        return Err(DbError::Domain(DomainError::not_found("course")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_assignments
           (institution_id, course_id, title, instructions, due_at, max_marks)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(title.trim())
    .bind(instructions.trim())
    .bind(due_at)
    .bind(max_marks)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn list_submissions(
    conn: &mut PgConnection,
    tenant: Uuid,
    assignment_id: Uuid,
) -> DbResult<Vec<SubmissionRow>> {
    Ok(sqlx::query_as::<_, SubmissionRow>(
        "SELECT s.id, s.student_id, st.full_name AS student_name, st.admission_number,
                s.content, s.submitted_at, s.marks, s.feedback, s.graded_at
         FROM lms_submissions s
         JOIN students st ON st.id = s.student_id
         WHERE s.institution_id = $1 AND s.assignment_id = $2
         ORDER BY s.submitted_at",
    )
    .bind(tenant)
    .bind(assignment_id)
    .fetch_all(conn)
    .await?)
}

/// Files or replaces a student's submission for an assignment.
pub async fn submit_assignment(
    conn: &mut PgConnection,
    tenant: Uuid,
    assignment_id: Uuid,
    student_id: Uuid,
    content: &str,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if content.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "the submission is empty",
        )));
    }
    let assignment: Option<(Uuid, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT id, due_at FROM lms_assignments
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(assignment_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((_, due_at)) = assignment else {
        return Err(DbError::Domain(DomainError::not_found("assignment")));
    };
    if due_at.is_some_and(|due| due < Utc::now()) {
        return Err(DbError::Domain(DomainError::conflict(
            "the assignment is past its due date",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_submissions
           (institution_id, assignment_id, student_id, content)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (assignment_id, student_id)
         DO UPDATE SET content = excluded.content, submitted_at = now()
         RETURNING id",
    )
    .bind(tenant)
    .bind(assignment_id)
    .bind(student_id)
    .bind(content.trim())
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "submission"))?;
    Ok(id)
}

pub async fn grade_submission(
    conn: &mut PgConnection,
    tenant: Uuid,
    submission_id: Uuid,
    marks: i32,
    feedback: &str,
    graded_by: Uuid,
) -> DbResult<bool> {
    use campus_domain::DomainError;
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT a.max_marks
         FROM lms_submissions s
         JOIN lms_assignments a ON a.id = s.assignment_id
         WHERE s.institution_id = $1 AND s.id = $2",
    )
    .bind(tenant)
    .bind(submission_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((max_marks,)) = row else {
        return Err(DbError::Domain(DomainError::not_found("submission")));
    };
    if marks < 0 || marks > max_marks {
        return Err(DbError::Domain(DomainError::validation(format!(
            "marks must be between 0 and {max_marks}"
        ))));
    }
    let result = sqlx::query(
        "UPDATE lms_submissions
         SET marks = $3, feedback = $4, graded_by = $5, graded_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(submission_id)
    .bind(marks)
    .bind(feedback.trim())
    .bind(graded_by)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DiscussionRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_title: String,
    pub title: String,
    pub body: String,
    pub author: Option<String>,
    pub pinned: bool,
    pub replies: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DiscussionReplyRow {
    pub id: Uuid,
    pub discussion_id: Uuid,
    pub body: String,
    pub author: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_discussions(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<DiscussionRow>> {
    Ok(sqlx::query_as::<_, DiscussionRow>(
        "SELECT d.id, d.course_id, c.title AS course_title, d.title, d.body,
                u.display_name AS author, d.pinned,
                (SELECT count(*) FROM lms_discussion_replies r
                 WHERE r.discussion_id = d.id)::bigint AS replies,
                d.created_at
         FROM lms_discussions d
         JOIN lms_courses c ON c.id = d.course_id
         LEFT JOIN users u ON u.id = d.author_user_id
         WHERE d.institution_id = $1 AND ($2::uuid IS NULL OR d.course_id = $2)
         ORDER BY d.pinned DESC, d.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn create_discussion(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Uuid,
    title: &str,
    body: &str,
    author_user_id: Uuid,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a discussion needs a title and a body",
        )));
    }
    let course: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM lms_courses WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(course_id)
            .fetch_optional(&mut *conn)
            .await?;
    if course.is_none() {
        return Err(DbError::Domain(DomainError::not_found("course")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_discussions (institution_id, course_id, title, body, author_user_id)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(title.trim())
    .bind(body.trim())
    .bind(author_user_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn list_discussion_replies(
    conn: &mut PgConnection,
    tenant: Uuid,
    discussion_id: Uuid,
) -> DbResult<Vec<DiscussionReplyRow>> {
    Ok(sqlx::query_as::<_, DiscussionReplyRow>(
        "SELECT r.id, r.discussion_id, r.body, u.display_name AS author, r.created_at
         FROM lms_discussion_replies r
         LEFT JOIN users u ON u.id = r.author_user_id
         WHERE r.institution_id = $1 AND r.discussion_id = $2
         ORDER BY r.created_at",
    )
    .bind(tenant)
    .bind(discussion_id)
    .fetch_all(conn)
    .await?)
}

pub async fn reply_to_discussion(
    conn: &mut PgConnection,
    tenant: Uuid,
    discussion_id: Uuid,
    body: &str,
    author_user_id: Uuid,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if body.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a reply cannot be empty",
        )));
    }
    let discussion: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM lms_discussions WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(discussion_id)
            .fetch_optional(&mut *conn)
            .await?;
    if discussion.is_none() {
        return Err(DbError::Domain(DomainError::not_found("discussion")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_discussion_replies (institution_id, discussion_id, body, author_user_id)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(discussion_id)
    .bind(body.trim())
    .bind(author_user_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct QuizRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_title: String,
    pub title: String,
    pub question_count: i64,
    pub duration_minutes: i32,
    pub max_attempts: i16,
    pub opens_at: Option<DateTime<Utc>>,
    pub closes_at: Option<DateTime<Utc>>,
    pub attempts: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct QuizAttempt {
    pub attempt_id: Uuid,
    pub quiz_id: Uuid,
    pub title: String,
    pub duration_minutes: i32,
    pub questions: serde_json::Value,
}

pub async fn list_quizzes(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<QuizRow>> {
    Ok(sqlx::query_as::<_, QuizRow>(
        "SELECT q.id, q.course_id, c.title AS course_title, q.title,
                jsonb_array_length(q.questions)::bigint AS question_count,
                q.duration_minutes, q.max_attempts, q.opens_at, q.closes_at,
                (SELECT count(*) FROM lms_quiz_attempts a WHERE a.quiz_id = q.id)::bigint AS attempts
         FROM lms_quizzes q
         JOIN lms_courses c ON c.id = q.course_id
         WHERE q.institution_id = $1 AND ($2::uuid IS NULL OR q.course_id = $2)
         ORDER BY q.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn create_quiz(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Uuid,
    title: &str,
    questions: &serde_json::Value,
    duration_minutes: i32,
    max_attempts: i16,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if title.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a quiz needs a title",
        )));
    }
    let Some(items) = questions.as_array() else {
        return Err(DbError::Domain(DomainError::validation(
            "questions must be a list",
        )));
    };
    if items.is_empty() || items.len() > 100 {
        return Err(DbError::Domain(DomainError::validation(
            "a quiz needs between 1 and 100 questions",
        )));
    }
    for item in items {
        let options = item.get("options").and_then(|v| v.as_array());
        let correct = item.get("correct").and_then(|v| v.as_u64());
        let prompt = item.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
        if prompt.trim().is_empty() {
            return Err(DbError::Domain(DomainError::validation(
                "every question needs a prompt",
            )));
        }
        let Some(options) = options else {
            return Err(DbError::Domain(DomainError::validation(
                "every question needs options",
            )));
        };
        if options.len() < 2 || options.len() > 6 {
            return Err(DbError::Domain(DomainError::validation(
                "questions need between 2 and 6 options",
            )));
        }
        if correct.is_none_or(|index| index as usize >= options.len()) {
            return Err(DbError::Domain(DomainError::validation(
                "the correct option is out of range",
            )));
        }
    }
    if duration_minutes <= 0 || duration_minutes > 600 {
        return Err(DbError::Domain(DomainError::validation(
            "duration must be between 1 and 600 minutes",
        )));
    }
    if max_attempts <= 0 {
        return Err(DbError::Domain(DomainError::validation(
            "max attempts must be positive",
        )));
    }
    let course: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM lms_courses WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(course_id)
            .fetch_optional(&mut *conn)
            .await?;
    if course.is_none() {
        return Err(DbError::Domain(DomainError::not_found("course")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_quizzes
           (institution_id, course_id, title, questions, duration_minutes, max_attempts)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(title.trim())
    .bind(questions)
    .bind(duration_minutes)
    .bind(max_attempts)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Starts an attempt if the quiz is open and the student has attempts left.
pub async fn start_quiz_attempt(
    conn: &mut PgConnection,
    tenant: Uuid,
    quiz_id: Uuid,
    student_id: Uuid,
) -> DbResult<QuizAttempt> {
    use campus_domain::DomainError;
    let quiz: Option<(
        Uuid,
        String,
        i32,
        i16,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        serde_json::Value,
    )> = sqlx::query_as(
        "SELECT id, title, duration_minutes, max_attempts, opens_at, closes_at, questions
             FROM lms_quizzes
             WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(quiz_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((id, title, duration_minutes, max_attempts, opens_at, closes_at, questions)) = quiz
    else {
        return Err(DbError::Domain(DomainError::not_found("quiz")));
    };
    let now = Utc::now();
    if opens_at.is_some_and(|start| now < start) || closes_at.is_some_and(|end| now > end) {
        return Err(DbError::Domain(DomainError::conflict(
            "the quiz is not open",
        )));
    }
    let student: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM students WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if student.is_none() {
        return Err(DbError::Domain(DomainError::not_found("student")));
    }
    let (used,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM lms_quiz_attempts
         WHERE institution_id = $1 AND quiz_id = $2 AND student_id = $3 AND submitted_at IS NOT NULL",
    )
    .bind(tenant)
    .bind(quiz_id)
    .bind(student_id)
    .fetch_one(&mut *conn)
    .await?;
    if used >= i64::from(max_attempts) {
        return Err(DbError::Domain(DomainError::conflict(
            "no attempts left for this quiz",
        )));
    }
    let (attempt_id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_quiz_attempts (institution_id, quiz_id, student_id)
         VALUES ($1, $2, $3)
         RETURNING id",
    )
    .bind(tenant)
    .bind(quiz_id)
    .bind(student_id)
    .fetch_one(&mut *conn)
    .await?;
    // Strip the answers before the questions leave the server.
    let public = questions
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    serde_json::json!({
                        "prompt": item.get("prompt"),
                        "options": item.get("options"),
                        "marks": item.get("marks"),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(QuizAttempt {
        attempt_id,
        quiz_id: id,
        title,
        duration_minutes,
        questions: serde_json::Value::Array(public),
    })
}

/// Grades and submits an attempt. Answers map a question index to the chosen
/// option index.
pub async fn submit_quiz_attempt(
    conn: &mut PgConnection,
    tenant: Uuid,
    attempt_id: Uuid,
    student_id: Uuid,
    answers: &serde_json::Value,
) -> DbResult<i32> {
    use campus_domain::DomainError;
    let row: Option<(Uuid, serde_json::Value, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT a.quiz_id, q.questions, a.submitted_at
         FROM lms_quiz_attempts a
         JOIN lms_quizzes q ON q.id = a.quiz_id
         WHERE a.institution_id = $1 AND a.id = $2 AND a.student_id = $3
         FOR UPDATE OF a",
    )
    .bind(tenant)
    .bind(attempt_id)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((_quiz_id, questions, submitted_at)) = row else {
        return Err(DbError::Domain(DomainError::not_found("attempt")));
    };
    if submitted_at.is_some() {
        return Err(DbError::Domain(DomainError::conflict(
            "the attempt was already submitted",
        )));
    }
    let Some(answer_map) = answers.as_object() else {
        return Err(DbError::Domain(DomainError::validation(
            "answers must be an object",
        )));
    };
    let mut score = 0i32;
    if let Some(items) = questions.as_array() {
        for (index, item) in items.iter().enumerate() {
            let correct = item.get("correct").and_then(|v| v.as_u64());
            let marks = item.get("marks").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
            let given = answer_map.get(&index.to_string()).and_then(|v| v.as_u64());
            if correct.is_some() && correct == given {
                score += marks;
            }
        }
    }
    sqlx::query(
        "UPDATE lms_quiz_attempts
         SET submitted_at = now(), score = $3, answers = $4
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(attempt_id)
    .bind(score)
    .bind(answers)
    .execute(&mut *conn)
    .await?;
    Ok(score)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MaterialRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_title: String,
    pub title: String,
    pub kind: String,
    pub url: Option<String>,
    pub body: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_materials(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<MaterialRow>> {
    Ok(sqlx::query_as::<_, MaterialRow>(
        "SELECT m.id, m.course_id, c.title AS course_title, m.title, m.kind, m.url, m.body,
                m.created_at
         FROM lms_materials m
         JOIN lms_courses c ON c.id = m.course_id
         WHERE m.institution_id = $1 AND ($2::uuid IS NULL OR m.course_id = $2)
         ORDER BY m.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn create_material(
    conn: &mut PgConnection,
    tenant: Uuid,
    course_id: Uuid,
    title: &str,
    kind: &str,
    url: Option<&str>,
    body: Option<&str>,
    created_by: Uuid,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if title.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a material needs a title",
        )));
    }
    match kind {
        "link" => {
            let url = url.map(str::trim).filter(|v| !v.is_empty());
            let Some(url) = url else {
                return Err(DbError::Domain(DomainError::validation(
                    "a link material needs a URL",
                )));
            };
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err(DbError::Domain(DomainError::validation(
                    "the URL must start with http:// or https://",
                )));
            }
        }
        "text" => {
            if body.map(str::trim).filter(|v| !v.is_empty()).is_none() {
                return Err(DbError::Domain(DomainError::validation(
                    "a text material needs a body",
                )));
            }
        }
        "file" => {
            return Err(DbError::Domain(DomainError::validation(
                "file uploads need object storage, which is not configured; use a link or text",
            )));
        }
        _ => {
            return Err(DbError::Domain(DomainError::validation(
                "kind must be link or text",
            )));
        }
    }
    let course: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM lms_courses WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(course_id)
            .fetch_optional(&mut *conn)
            .await?;
    if course.is_none() {
        return Err(DbError::Domain(DomainError::not_found("course")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_materials
           (institution_id, course_id, title, kind, url, body, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(tenant)
    .bind(course_id)
    .bind(title.trim())
    .bind(kind)
    .bind(url.map(str::trim).filter(|v| !v.is_empty()))
    .bind(body.map(str::trim).filter(|v| !v.is_empty()))
    .bind(created_by)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn delete_material(
    conn: &mut PgConnection,
    tenant: Uuid,
    material_id: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query("DELETE FROM lms_materials WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(material_id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

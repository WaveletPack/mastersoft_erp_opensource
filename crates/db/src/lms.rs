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

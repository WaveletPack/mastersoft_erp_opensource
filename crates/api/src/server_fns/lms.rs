//! LMS assignment server functions.

use dioxus::prelude::*;

use crate::dto::{
    LmsAssignmentItem, LmsDiscussionItem, LmsMaterialItem, LmsQuizAttemptView, LmsQuizItem,
    LmsQuizQuestionInput, LmsQuizQuestionView, LmsReplyItem, LmsSubmissionItem, LookupOption,
};

#[server]
pub async fn lms_course_options() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_courses(&mut tx, context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|(id, title)| LookupOption {
            id: id.to_string(),
            label: title,
        })
        .collect())
}

#[server]
pub async fn lms_assignments(
    course_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<LmsAssignmentItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let course = course_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid course"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_assignments(
        &mut tx,
        context.institution.id,
        course,
        limit.unwrap_or(100),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LmsAssignmentItem {
            id: row.id.to_string(),
            course_id: row.course_id.to_string(),
            course_title: row.course_title,
            title: row.title,
            instructions: row.instructions,
            due_at: row.due_at.map(|d| d.to_rfc3339()),
            max_marks: row.max_marks,
            submissions: row.submissions,
        })
        .collect())
}

#[server]
pub async fn lms_assignment_create(
    course_id: String,
    title: String,
    instructions: String,
    due_at: Option<String>,
    max_marks: i32,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let course =
        uuid::Uuid::parse_str(&course_id).map_err(|_| ServerFnError::new("invalid course"))?;
    let due = due_at
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(|value| {
            chrono::DateTime::parse_from_rfc3339(value)
                .map(|d| d.with_timezone(&chrono::Utc))
                .map_err(|_| ServerFnError::new("invalid due date"))
        })
        .transpose()?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::lms::create_assignment(
        &mut tx,
        context.institution.id,
        course,
        &title,
        &instructions,
        due,
        max_marks,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        "lms_assignment",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "course_id": course_id, "title": title })),
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn lms_submissions(
    assignment_id: String,
) -> Result<Vec<LmsSubmissionItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let assignment = uuid::Uuid::parse_str(&assignment_id)
        .map_err(|_| ServerFnError::new("invalid assignment"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_submissions(&mut tx, context.institution.id, assignment)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LmsSubmissionItem {
            id: row.id.to_string(),
            student_id: row.student_id.to_string(),
            student_name: row.student_name,
            admission_number: row.admission_number,
            content: row.content,
            submitted_at: row.submitted_at.to_rfc3339(),
            marks: row.marks,
            feedback: row.feedback,
            graded_at: row.graded_at.map(|d| d.to_rfc3339()),
        })
        .collect())
}

/// Files the caller's submission. Students resolve to their own record.
#[server]
pub async fn lms_submit(assignment_id: String, content: String) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let assignment = uuid::Uuid::parse_str(&assignment_id)
        .map_err(|_| ServerFnError::new("invalid assignment"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let student =
        campus_db::leaves::own_student_id(&mut tx, context.institution.id, context.user.id)
            .await
            .map_err(crate::server_fns::api_err)?
            .ok_or_else(|| ServerFnError::new("only students can submit work"))?;
    let id = campus_db::lms::submit_assignment(
        &mut tx,
        context.institution.id,
        assignment,
        student,
        &content,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn lms_grade(
    submission_id: String,
    marks: i32,
    feedback: String,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Update)).await?;
    let id = uuid::Uuid::parse_str(&submission_id)
        .map_err(|_| ServerFnError::new("invalid submission"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let graded = campus_db::lms::grade_submission(
        &mut tx,
        context.institution.id,
        id,
        marks,
        &feedback,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(graded)
}

#[server]
pub async fn lms_discussions(
    course_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<LmsDiscussionItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let course = course_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid course"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_discussions(
        &mut tx,
        context.institution.id,
        course,
        limit.unwrap_or(100),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LmsDiscussionItem {
            id: row.id.to_string(),
            course_id: row.course_id.to_string(),
            course_title: row.course_title,
            title: row.title,
            body: row.body,
            author: row.author,
            pinned: row.pinned,
            replies: row.replies,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn lms_discussion_create(
    course_id: String,
    title: String,
    body: String,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let course =
        uuid::Uuid::parse_str(&course_id).map_err(|_| ServerFnError::new("invalid course"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::lms::create_discussion(
        &mut tx,
        context.institution.id,
        course,
        &title,
        &body,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn lms_replies(discussion_id: String) -> Result<Vec<LmsReplyItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let discussion = uuid::Uuid::parse_str(&discussion_id)
        .map_err(|_| ServerFnError::new("invalid discussion"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_discussion_replies(&mut tx, context.institution.id, discussion)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LmsReplyItem {
            id: row.id.to_string(),
            discussion_id: row.discussion_id.to_string(),
            body: row.body,
            author: row.author,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn lms_reply_create(
    discussion_id: String,
    body: String,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let discussion = uuid::Uuid::parse_str(&discussion_id)
        .map_err(|_| ServerFnError::new("invalid discussion"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::lms::reply_to_discussion(
        &mut tx,
        context.institution.id,
        discussion,
        &body,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn lms_quizzes(
    course_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<LmsQuizItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let course = course_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid course"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_quizzes(
        &mut tx,
        context.institution.id,
        course,
        limit.unwrap_or(100),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LmsQuizItem {
            id: row.id.to_string(),
            course_id: row.course_id.to_string(),
            course_title: row.course_title,
            title: row.title,
            question_count: row.question_count,
            duration_minutes: row.duration_minutes,
            max_attempts: row.max_attempts,
            opens_at: row.opens_at.map(|d| d.to_rfc3339()),
            closes_at: row.closes_at.map(|d| d.to_rfc3339()),
            attempts: row.attempts,
        })
        .collect())
}

#[server]
pub async fn lms_quiz_create(
    course_id: String,
    title: String,
    questions: Vec<LmsQuizQuestionInput>,
    duration_minutes: i32,
    max_attempts: i16,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let course =
        uuid::Uuid::parse_str(&course_id).map_err(|_| ServerFnError::new("invalid course"))?;
    let payload =
        serde_json::to_value(&questions).map_err(|_| ServerFnError::new("invalid questions"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::lms::create_quiz(
        &mut tx,
        context.institution.id,
        course,
        &title,
        &payload,
        duration_minutes,
        max_attempts,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

/// Starts an attempt as the signed-in student.
#[server]
pub async fn lms_quiz_start(quiz_id: String) -> Result<LmsQuizAttemptView, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let quiz = uuid::Uuid::parse_str(&quiz_id).map_err(|_| ServerFnError::new("invalid quiz"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let student =
        campus_db::leaves::own_student_id(&mut tx, context.institution.id, context.user.id)
            .await
            .map_err(crate::server_fns::api_err)?
            .ok_or_else(|| ServerFnError::new("only students can attempt quizzes"))?;
    let attempt =
        campus_db::lms::start_quiz_attempt(&mut tx, context.institution.id, quiz, student)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let questions = attempt
        .questions
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| LmsQuizQuestionView {
                    prompt: item
                        .get("prompt")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    options: item
                        .get("options")
                        .and_then(|v| v.as_array())
                        .map(|o| {
                            o.iter()
                                .map(|v| v.as_str().unwrap_or_default().to_string())
                                .collect()
                        })
                        .unwrap_or_default(),
                    marks: item.get("marks").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(LmsQuizAttemptView {
        attempt_id: attempt.attempt_id.to_string(),
        quiz_id: attempt.quiz_id.to_string(),
        title: attempt.title,
        duration_minutes: attempt.duration_minutes,
        questions,
    })
}

/// Submits an attempt; answers map a question index to the chosen option.
#[server]
pub async fn lms_quiz_submit(
    attempt_id: String,
    answers: std::collections::BTreeMap<String, u32>,
) -> Result<i32, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let attempt =
        uuid::Uuid::parse_str(&attempt_id).map_err(|_| ServerFnError::new("invalid attempt"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let student =
        campus_db::leaves::own_student_id(&mut tx, context.institution.id, context.user.id)
            .await
            .map_err(crate::server_fns::api_err)?
            .ok_or_else(|| ServerFnError::new("only students can submit quizzes"))?;
    let value =
        serde_json::to_value(&answers).map_err(|_| ServerFnError::new("invalid answers"))?;
    let score = campus_db::lms::submit_quiz_attempt(
        &mut tx,
        context.institution.id,
        attempt,
        student,
        &value,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(score)
}

#[server]
pub async fn lms_materials(
    course_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<LmsMaterialItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::View)).await?;
    let course = course_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid course"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::lms::list_materials(
        &mut tx,
        context.institution.id,
        course,
        limit.unwrap_or(100),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LmsMaterialItem {
            id: row.id.to_string(),
            course_id: row.course_id.to_string(),
            course_title: row.course_title,
            title: row.title,
            kind: row.kind,
            url: row.url,
            body: row.body,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn lms_material_create(
    course_id: String,
    title: String,
    kind: String,
    url: Option<String>,
    body: Option<String>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Create)).await?;
    let course =
        uuid::Uuid::parse_str(&course_id).map_err(|_| ServerFnError::new("invalid course"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::lms::create_material(
        &mut tx,
        context.institution.id,
        course,
        &title,
        &kind,
        url.as_deref(),
        body.as_deref(),
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn lms_material_delete(material_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Lms, Action::Delete)).await?;
    let id =
        uuid::Uuid::parse_str(&material_id).map_err(|_| ServerFnError::new("invalid material"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let removed = campus_db::lms::delete_material(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(removed)
}

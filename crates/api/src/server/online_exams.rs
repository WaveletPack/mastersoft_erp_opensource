//! Online exam service: question bank, exam sessions, attempts and
//! server-side auto-grading.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use uuid::Uuid;

use campus_db::online_exams as repo;
use campus_domain::assessment::{GradedQuestion, QuestionKind, grade};
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    AttemptView, ExamQuestionView, OnlineExamInput, OnlineExamItem, QuestionBankItem, QuestionInput,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

fn parse_timestamp(value: &str, field: &str) -> ApiResult<chrono::DateTime<chrono::Utc>> {
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(value) {
        return Ok(parsed.with_timezone(&chrono::Utc));
    }
    chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .map(|naive| naive.and_utc())
        .map_err(|_| ApiError::validation(field, "use YYYY-MM-DDTHH:MM"))
}

fn answers_from_json(value: &Value) -> BTreeMap<String, Vec<u32>> {
    value
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(key, selected)| {
                    let values = selected
                        .as_array()?
                        .iter()
                        .filter_map(|v| v.as_u64())
                        .map(|v| u32::try_from(v).unwrap_or(0))
                        .collect();
                    Some((key.clone(), values))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn graded_questions(questions: &Value) -> Vec<GradedQuestion> {
    questions
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let kind = match item.get("kind").and_then(|v| v.as_str())? {
                        "multi" | "multiple" => QuestionKind::Multiple,
                        "mcq" | "single" => QuestionKind::Single,
                        _ => return None,
                    };
                    Some(GradedQuestion {
                        id: item.get("id")?.as_str()?.to_string(),
                        kind,
                        correct: item
                            .get("correct")?
                            .as_array()?
                            .iter()
                            .filter_map(|v| v.as_u64())
                            .map(|v| u32::try_from(v).unwrap_or(0))
                            .collect(),
                        marks: u32::try_from(
                            item.get("marks").and_then(|v| v.as_i64()).unwrap_or(1),
                        )
                        .unwrap_or(1),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn public_questions(questions: &Value) -> Vec<ExamQuestionView> {
    questions
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some(ExamQuestionView {
                        id: item.get("id")?.as_str()?.to_string(),
                        question: item.get("question")?.as_str()?.to_string(),
                        kind: item.get("kind")?.as_str()?.to_string(),
                        options: item
                            .get("options")?
                            .as_array()?
                            .iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect(),
                        marks: i32::try_from(
                            item.get("marks").and_then(|v| v.as_i64()).unwrap_or(1),
                        )
                        .unwrap_or(1),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn question_bank(subject_id: Option<String>) -> ApiResult<Vec<QuestionBankItem>> {
    let mut scope = request::scope(Permission::view(Module::OnlineExams)).await?;
    let subject = subject_id
        .as_deref()
        .map(|v| parse_id(v, "subject_id"))
        .transpose()?;
    let rows = repo::list_questions(&mut scope.tx, scope.ctx.institution.id, subject, 200).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|q| QuestionBankItem {
            id: q.id.to_string(),
            question: q.question,
            kind: q.kind,
            options: q.options,
            answer: q.answer,
            marks: q.marks,
            difficulty: q.difficulty,
            tags: q.tags,
        })
        .collect())
}

pub async fn create_question(input: QuestionInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::OnlineExams, Action::Create)).await?;
    let subject = input
        .subject_id
        .as_deref()
        .map(|v| parse_id(v, "subject_id"))
        .transpose()?;
    let answer = json!({ "correct": input.correct });
    let id = repo::create_question(
        &mut scope.tx,
        scope.ctx.institution.id,
        subject,
        &input.question,
        &input.kind,
        &Value::Array(input.options.into_iter().map(Value::String).collect()),
        &answer,
        input.marks,
        &input.difficulty,
        &input.tags,
        Some(scope.ctx.user.id),
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn exams() -> ApiResult<Vec<OnlineExamItem>> {
    let mut scope = request::scope(Permission::view(Module::OnlineExams)).await?;
    let rows = repo::list_online_exams(&mut scope.tx, scope.ctx.institution.id, 50).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|e| OnlineExamItem {
            id: e.id.to_string(),
            title: e.title,
            duration_minutes: e.duration_minutes,
            opens_at: e.opens_at.to_rfc3339(),
            closes_at: e.closes_at.to_rfc3339(),
            questions: public_questions(&e.questions),
            attempts: e.attempts,
        })
        .collect())
}

/// Creates an exam from question-bank ids, snapshotting the answer key into
/// the exam so later bank edits cannot change an in-flight exam.
pub async fn create_exam(input: OnlineExamInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::OnlineExams, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    if input.question_ids.is_empty() {
        return Err(ApiError::validation(
            "question_ids",
            "select at least one question",
        ));
    }
    let ids: Vec<Uuid> = input
        .question_ids
        .iter()
        .map(|v| parse_id(v, "question_id"))
        .collect::<ApiResult<_>>()?;
    let rows: Vec<(Uuid, String, String, Value, Value, i32)> = sqlx::query_as(
        "SELECT id, question, kind, options, answer, marks FROM question_bank
         WHERE institution_id = $1 AND id = ANY($2)",
    )
    .bind(tenant)
    .bind(&ids)
    .fetch_all(&mut *scope.tx)
    .await
    .map_err(ApiError::from)?;
    if rows.is_empty() {
        return Err(ApiError::validation(
            "question_ids",
            "no matching questions",
        ));
    }
    let snapshot: Vec<Value> = rows
        .into_iter()
        .map(|(id, question, kind, options, answer, marks)| {
            json!({
                "id": id,
                "question": question,
                "kind": kind,
                "options": options,
                "correct": answer.get("correct").cloned().unwrap_or(Value::Array(vec![])),
                "marks": marks,
            })
        })
        .collect();
    let opens = parse_timestamp(&input.opens_at, "opens_at")?;
    let closes = parse_timestamp(&input.closes_at, "closes_at")?;
    let id = repo::create_online_exam(
        &mut scope.tx,
        tenant,
        None,
        &input.title,
        &Value::Array(snapshot),
        input.duration_minutes,
        opens,
        closes,
        true,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

/// Starts or resumes the student's attempt and returns the public questions.
pub async fn start(exam_id: &str, student_id: &str) -> ApiResult<AttemptView> {
    let mut scope = request::scope(Permission::new(Module::OnlineExams, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let exam = parse_id(exam_id, "exam_id")?;
    let student = parse_id(student_id, "student_id")?;
    let attempt = repo::start_attempt(&mut scope.tx, tenant, exam, student).await?;
    let questions: (Value,) =
        sqlx::query_as("SELECT questions FROM online_exams WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(exam)
            .fetch_one(&mut *scope.tx)
            .await
            .map_err(ApiError::from)?;
    scope.commit().await?;
    Ok(AttemptView {
        id: attempt.id.to_string(),
        online_exam_id: attempt.online_exam_id.to_string(),
        student_name: attempt.student_name,
        questions: public_questions(&questions.0),
        answers: answers_from_json(&attempt.answers),
        score: attempt.score,
        status: attempt.status,
        started_at: attempt.started_at.to_rfc3339(),
        submitted_at: attempt.submitted_at.map(|t| t.to_rfc3339()),
        tab_switches: attempt.tab_switches,
    })
}

pub async fn save(
    attempt_id: &str,
    answers: BTreeMap<String, Vec<u32>>,
    tab_switches: i32,
) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::OnlineExams, Action::Create)).await?;
    let attempt = parse_id(attempt_id, "attempt_id")?;
    let value = serde_json::to_value(answers)?;
    let saved = repo::save_attempt(
        &mut scope.tx,
        scope.ctx.institution.id,
        attempt,
        &value,
        tab_switches,
    )
    .await?;
    scope.commit().await?;
    Ok(saved)
}

/// Submits and auto-grades MCQ/multi questions against the snapshot key.
pub async fn submit(
    attempt_id: &str,
    answers: BTreeMap<String, Vec<u32>>,
) -> ApiResult<AttemptView> {
    let mut scope = request::scope(Permission::new(Module::OnlineExams, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let attempt = parse_id(attempt_id, "attempt_id")?;
    let exam_questions: (Value, Uuid) = sqlx::query_as(
        "SELECT e.questions, e.id FROM online_exam_attempts a
         JOIN online_exams e ON e.id = a.online_exam_id
         WHERE a.institution_id = $1 AND a.id = $2",
    )
    .bind(tenant)
    .bind(attempt)
    .fetch_optional(&mut *scope.tx)
    .await
    .map_err(ApiError::from)?
    .ok_or(ApiError::NotFound)?;
    let graded = graded_questions(&exam_questions.0);
    let score = grade(&graded, &answers)?;
    let value = serde_json::to_value(&answers)?;
    let awarded = i32::try_from(score.awarded).unwrap_or(i32::MAX);
    let submitted = repo::submit_attempt(&mut scope.tx, tenant, attempt, &value, awarded).await?;
    if !submitted {
        return Err(ApiError::Conflict("attempt already submitted".into()));
    }
    let row = repo::list_attempts(&mut scope.tx, tenant, exam_questions.1)
        .await?
        .into_iter()
        .find(|a| a.id == attempt)
        .ok_or(ApiError::NotFound)?;
    scope.commit().await?;
    Ok(AttemptView {
        id: row.id.to_string(),
        online_exam_id: row.online_exam_id.to_string(),
        student_name: row.student_name,
        questions: public_questions(&exam_questions.0),
        answers: answers_from_json(&row.answers),
        score: row.score,
        status: row.status,
        started_at: row.started_at.to_rfc3339(),
        submitted_at: row.submitted_at.map(|t| t.to_rfc3339()),
        tab_switches: row.tab_switches,
    })
}

pub async fn attempts(exam_id: &str) -> ApiResult<Vec<AttemptView>> {
    let mut scope = request::scope(Permission::view(Module::OnlineExams)).await?;
    let exam = parse_id(exam_id, "exam_id")?;
    let rows = repo::list_attempts(&mut scope.tx, scope.ctx.institution.id, exam).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|a| AttemptView {
            id: a.id.to_string(),
            online_exam_id: a.online_exam_id.to_string(),
            student_name: a.student_name,
            questions: Vec::new(),
            answers: answers_from_json(&a.answers),
            score: a.score,
            status: a.status,
            started_at: a.started_at.to_rfc3339(),
            submitted_at: a.submitted_at.map(|t| t.to_rfc3339()),
            tab_switches: a.tab_switches,
        })
        .collect())
}

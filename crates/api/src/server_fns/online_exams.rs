//! Online exam server functions.

use std::collections::BTreeMap;

use dioxus::prelude::*;

use crate::dto::{AttemptView, OnlineExamInput, OnlineExamItem, QuestionBankItem, QuestionInput};

#[server]
pub async fn question_bank(
    subject_id: Option<String>,
) -> Result<Vec<QuestionBankItem>, ServerFnError> {
    crate::server::online_exams::question_bank(subject_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn question_create(input: QuestionInput) -> Result<String, ServerFnError> {
    crate::server::online_exams::create_question(input)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn online_exams() -> Result<Vec<OnlineExamItem>, ServerFnError> {
    crate::server::online_exams::exams()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn online_exam_create(input: OnlineExamInput) -> Result<String, ServerFnError> {
    crate::server::online_exams::create_exam(input)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn online_exam_start(
    exam_id: String,
    student_id: String,
) -> Result<AttemptView, ServerFnError> {
    crate::server::online_exams::start(&exam_id, &student_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn online_exam_save(
    attempt_id: String,
    answers: BTreeMap<String, Vec<u32>>,
    tab_switches: i32,
) -> Result<bool, ServerFnError> {
    crate::server::online_exams::save(&attempt_id, answers, tab_switches)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn online_exam_submit(
    attempt_id: String,
    answers: BTreeMap<String, Vec<u32>>,
) -> Result<AttemptView, ServerFnError> {
    crate::server::online_exams::submit(&attempt_id, answers)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn online_exam_attempts(exam_id: String) -> Result<Vec<AttemptView>, ServerFnError> {
    crate::server::online_exams::attempts(&exam_id)
        .await
        .map_err(Into::into)
}

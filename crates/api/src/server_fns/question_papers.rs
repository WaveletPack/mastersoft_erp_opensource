//! Question paper server functions: allocation, expert selection,
//! assignment, uploads, scrutiny and exam-session usage.

use dioxus::prelude::*;

use campus_domain::question_papers::{
    DegreeLevel, FacultyType, MAX_EXPERTS, PaperStatus, PaperUse, Semester, UsageStatus,
    can_mark_used, paper_reference_number, reference_prefix,
};

use crate::dto::*;

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value.trim()).map_err(|_| ServerFnError::new("invalid identifier"))
}

#[cfg(feature = "server")]
fn needed_item(row: campus_db::question_papers::NeededSubjectRow) -> QpNeededSubjectItem {
    QpNeededSubjectItem {
        needed_id: row.needed_id.map(|id| id.to_string()),
        subject_id: row.subject_id.to_string(),
        subject_code: row.subject_code,
        subject_name: row.subject_name,
        program_name: row.program_name,
        degree_level: row.degree_level,
        department_id: row.department_id.map(|id| id.to_string()),
        department_name: row.department_name,
        needed: row.needed,
        deadline: row.deadline.map(|date| date.to_string()),
        selected_by: row.selected_by,
        locked: row.locked,
        assigned_locked: row.assigned_locked,
        expert_count: row.expert_count,
        assigned_count: row.assigned_count,
    }
}

#[cfg(feature = "server")]
fn paper_item(row: campus_db::question_papers::PaperRow) -> QpPaperItem {
    QpPaperItem {
        id: row.id.to_string(),
        ref_no: row.ref_no,
        subject_id: row.subject_id.to_string(),
        subject_code: row.subject_code,
        subject_name: row.subject_name,
        department_id: row.department_id.map(|id| id.to_string()),
        department_name: row.department_name,
        faculty_user_id: row.faculty_user_id.to_string(),
        faculty_name: row.faculty_name,
        faculty_email: row.faculty_email,
        deadline: row.deadline.to_string(),
        status: row.status,
        usage_status: row.usage_status,
        semester: row.semester,
        degree_level: row.degree_level,
        paper_type: row.paper_type,
        review: row.review,
        file_name: row.file_name,
        file_size: row.file_size,
        has_file: row.has_file,
        submitted_at: row.submitted_at.map(|value| value.to_rfc3339()),
        used_session: row.used_session,
        used_at: row.used_at.map(|value| value.to_rfc3339()),
        created_at: row.created_at.to_rfc3339(),
    }
}

#[cfg(feature = "server")]
fn scrutiny_item(row: campus_db::question_papers::ScrutinyRow) -> QpScrutinyItem {
    QpScrutinyItem {
        id: row.id.to_string(),
        paper_id: row.paper_id.to_string(),
        ref_no: row.ref_no,
        subject_name: row.subject_name,
        manager_user_id: row.manager_user_id.to_string(),
        manager_name: row.manager_name,
        status: row.status,
        paper_file_name: row.paper_file_name,
        file_name: row.file_name,
        notes: row.notes,
        assigned_at: row.assigned_at.to_rfc3339(),
        completed_at: row.completed_at.map(|value| value.to_rfc3339()),
    }
}

#[cfg(feature = "server")]
fn can_manage(context: &crate::server::auth::AuthContext) -> bool {
    context.user.is_super_admin
        || context
            .permissions
            .contains(campus_domain::rbac::Permission::new(
                campus_domain::rbac::Module::QuestionPapers,
                campus_domain::rbac::Action::Manage,
            ))
}

#[cfg(feature = "server")]
async fn staff_department(
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    tenant: uuid::Uuid,
    user_id: uuid::Uuid,
) -> Result<Option<uuid::Uuid>, ServerFnError> {
    let row: Option<(Option<uuid::Uuid>,)> = sqlx::query_as(
        "SELECT department_id FROM staff
         WHERE institution_id = $1 AND user_id = $2
         ORDER BY created_at LIMIT 1",
    )
    .bind(tenant)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    Ok(row.and_then(|(department,)| department))
}

/// Managers work across departments; everyone else is scoped to their own.
#[cfg(feature = "server")]
async fn ensure_department(
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    context: &crate::server::auth::AuthContext,
    department_id: Option<uuid::Uuid>,
) -> Result<(), ServerFnError> {
    if can_manage(context) {
        return Ok(());
    }
    let mine = staff_department(tx, context.institution.id, context.user.id).await?;
    match (mine, department_id) {
        (Some(mine), Some(target)) if mine == target => Ok(()),
        _ => Err(ServerFnError::new(
            "this subject belongs to another department",
        )),
    }
}

#[cfg(feature = "server")]
async fn audit(
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    context: &crate::server::auth::AuthContext,
    action: &str,
    entity: &str,
    entity_id: Option<&str>,
    after: serde_json::Value,
) -> Result<(), ServerFnError> {
    campus_db::auth::write_audit(
        tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        action,
        entity,
        entity_id,
        None,
        Some(&after),
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    Ok(())
}

/// Question papers can be large, so uploads are capped well above the
/// applicant-document limit; the server body limit is raised to match.
#[cfg(feature = "server")]
const MAX_PAPER_BYTES: usize = 10 * 1024 * 1024;

#[cfg(feature = "server")]
fn safe_stem(file_name: &str, fallback: &str) -> String {
    let stem = file_name
        .rsplit('/')
        .next()
        .and_then(|name| name.split('.').next())
        .unwrap_or("");
    let cleaned: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(60)
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// Identifies DOCX and PDF by their bytes; the claimed name is only a hint.
#[cfg(feature = "server")]
fn sniff_paper(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"%PDF-") {
        return Some(("application/pdf", "pdf"));
    }
    // A DOCX is a zip whose central directory contains the `word/` entry.
    if bytes.starts_with(b"PK\x03\x04") && bytes.windows(5).any(|window| window == b"word/") {
        return Some((
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "docx",
        ));
    }
    None
}

#[cfg(feature = "server")]
async fn store_paper_file(
    context: &crate::server::auth::AuthContext,
    owner: &str,
    file_name: &str,
    data_base64: &str,
) -> Result<(String, String, String, i64), ServerFnError> {
    use base64::Engine;
    if data_base64.len() > MAX_PAPER_BYTES / 3 * 4 + 8 {
        return Err(ServerFnError::new("the paper must be at most 10 MB"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|_| ServerFnError::new("the file could not be read"))?;
    if bytes.is_empty() || bytes.len() > MAX_PAPER_BYTES {
        return Err(ServerFnError::new(
            "the paper must be between 1 byte and 10 MB",
        ));
    }
    let Some((content_type, extension)) = sniff_paper(&bytes) else {
        return Err(ServerFnError::new("only DOCX and PDF papers are accepted"));
    };
    let clean_name = format!("{}.{extension}", safe_stem(file_name, "question-paper"));
    let stored =
        crate::server::storage::put(context.institution.id, owner, &clean_name, &bytes).await?;
    Ok((
        stored.storage_key,
        clean_name,
        content_type.to_string(),
        stored.size_bytes,
    ))
}

#[cfg(feature = "server")]
fn encode(bytes: Vec<u8>) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

// ------------------------------------------------------------------- settings

#[server]
pub async fn qp_settings() -> Result<QpSettingsItem, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row = campus_db::question_papers::settings(&mut tx, context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(QpSettingsItem {
        current_semester: row.current_semester,
        upload_permission: row.upload_permission,
        updated_at: row.updated_at.to_rfc3339(),
    })
}

#[server]
pub async fn qp_settings_update(
    current_semester: String,
    upload_permission: bool,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let semester = Semester::from_code(&current_semester);
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    campus_db::question_papers::update_settings(
        &mut tx,
        context.institution.id,
        semester.as_str(),
        upload_permission,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "update",
        "qp_settings",
        None,
        serde_json::json!({ "semester": semester.as_str(), "upload_permission": upload_permission }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

// ------------------------------------------------------------ needed subjects

#[server]
pub async fn qp_needed_subjects(
    department_id: Option<String>,
) -> Result<Vec<QpNeededSubjectItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let mut department = department_id
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(parse_id)
        .transpose()?;
    if !can_manage(&context)
        && let Some(mine) =
            staff_department(&mut tx, context.institution.id, context.user.id).await?
    {
        department = Some(mine);
    }
    let rows =
        campus_db::question_papers::list_needed(&mut tx, context.institution.id, department, false)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows.into_iter().map(needed_item).collect())
}

#[server]
pub async fn qp_needed_toggle(
    subject_id: String,
    needed: bool,
    deadline: Option<String>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let subject = parse_id(&subject_id)?;
    let deadline = deadline
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(|value| chrono::NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d"))
        .transpose()
        .map_err(|_| ServerFnError::new("invalid deadline"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let department: Option<(Option<uuid::Uuid>,)> = sqlx::query_as(
        "SELECT p.department_id FROM subjects s
         LEFT JOIN programs p ON p.id = s.program_id
         WHERE s.institution_id = $1 AND s.id = $2",
    )
    .bind(context.institution.id)
    .bind(subject)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((department,)) = department else {
        return Err(ServerFnError::new("subject not found"));
    };
    ensure_department(&mut tx, &context, department).await?;
    let id = campus_db::question_papers::upsert_needed(
        &mut tx,
        context.institution.id,
        subject,
        needed,
        deadline,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "update",
        "qp_needed_subject",
        Some(&id.to_string()),
        serde_json::json!({ "subject_id": subject_id, "needed": needed }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

// -------------------------------------------------------------------- experts

#[server]
pub async fn qp_faculty_options(
    department_id: Option<String>,
) -> Result<Vec<QpFacultyOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let mut department = department_id
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(parse_id)
        .transpose()?;
    if !can_manage(&context)
        && let Some(mine) =
            staff_department(&mut tx, context.institution.id, context.user.id).await?
    {
        department = Some(mine);
    }
    let rows =
        campus_db::question_papers::faculty_options(&mut tx, context.institution.id, department)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| QpFacultyOption {
            user_id: row.user_id.to_string(),
            name: row.name,
            email: row.email,
            department_id: row.department_id.map(|id| id.to_string()),
            department_name: row.department_name,
            employment_type: row.employment_type,
            assignment_count: row.assignment_count,
        })
        .collect())
}

#[server]
pub async fn qp_experts(needed_id: String) -> Result<Vec<QpExpertItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let id = parse_id(&needed_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::question_papers::list_experts(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| QpExpertItem {
            faculty_user_id: row.faculty_user_id.to_string(),
            name: row.faculty_name,
            email: row.faculty_email,
            slot: row.slot,
            source: row.source,
        })
        .collect())
}

#[server]
pub async fn qp_expert_select(
    needed_id: String,
    faculty_user_ids: Vec<String>,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Approve)).await?;
    let id = parse_id(&needed_id)?;
    let faculty = faculty_user_ids
        .iter()
        .filter(|value| !value.trim().is_empty())
        .map(|value| parse_id(value))
        .collect::<Result<Vec<_>, _>>()?;
    if faculty.len() > MAX_EXPERTS {
        return Err(ServerFnError::new("at most three experts can be nominated"));
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let department: Option<(Option<uuid::Uuid>,)> = sqlx::query_as(
        "SELECT department_id FROM qp_needed_subjects
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((department,)) = department else {
        return Err(ServerFnError::new("subject not marked as needed"));
    };
    ensure_department(&mut tx, &context, department).await?;
    campus_db::question_papers::set_experts(&mut tx, context.institution.id, id, &faculty, "hob")
        .await
        .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "update",
        "qp_expert_selection",
        Some(&needed_id),
        serde_json::json!({ "experts": faculty.len() }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_expert_lock(
    needed_id: String,
    faculty_user_ids: Vec<String>,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Approve)).await?;
    let id = parse_id(&needed_id)?;
    let faculty = faculty_user_ids
        .iter()
        .filter(|value| !value.trim().is_empty())
        .map(|value| parse_id(value))
        .collect::<Result<Vec<_>, _>>()?;
    if faculty.len() != MAX_EXPERTS {
        return Err(ServerFnError::new(
            "select all three experts before locking",
        ));
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let department: Option<(Option<uuid::Uuid>,)> = sqlx::query_as(
        "SELECT department_id FROM qp_needed_subjects
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((department,)) = department else {
        return Err(ServerFnError::new("subject not marked as needed"));
    };
    ensure_department(&mut tx, &context, department).await?;
    campus_db::question_papers::set_experts(&mut tx, context.institution.id, id, &faculty, "hob")
        .await
        .map_err(crate::server_fns::api_err)?;
    campus_db::question_papers::lock_experts(&mut tx, context.institution.id, id, "hob")
        .await
        .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "approve",
        "qp_expert_selection",
        Some(&needed_id),
        serde_json::json!({ "locked": true, "experts": faculty.len() }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_expert_unlock(needed_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let id = parse_id(&needed_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    campus_db::question_papers::unlock_experts(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "update",
        "qp_expert_selection",
        Some(&needed_id),
        serde_json::json!({ "locked": false }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

// ---------------------------------------------------------------- assignments

#[server]
pub async fn qp_assign(input: QpAssignInput) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let subject = parse_id(&input.subject_id)?;
    let deadline = chrono::NaiveDate::parse_from_str(input.deadline.trim(), "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid deadline"))?;
    if deadline < chrono::Utc::now().date_naive() {
        return Err(ServerFnError::new("the deadline cannot be in the past"));
    }
    let faculty = input
        .faculty_user_ids
        .iter()
        .filter(|value| !value.trim().is_empty())
        .map(|value| parse_id(value))
        .collect::<Result<Vec<_>, _>>()?;
    if faculty.is_empty() || faculty.len() > 20 {
        return Err(ServerFnError::new(
            "assign between 1 and 20 faculty members",
        ));
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let needed: Option<(uuid::Uuid, Option<uuid::Uuid>, bool, bool)> = sqlx::query_as(
        "SELECT id, department_id, locked, assigned_locked
         FROM qp_needed_subjects
         WHERE institution_id = $1 AND subject_id = $2",
    )
    .bind(context.institution.id)
    .bind(subject)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((_, department, locked, assigned_locked)) = needed else {
        return Err(ServerFnError::new("mark the subject as needed first"));
    };
    ensure_department(&mut tx, &context, department).await?;
    if !input.special && !locked {
        return Err(ServerFnError::new(
            "the department must lock its expert selection first",
        ));
    }
    if assigned_locked && !input.is_update && !input.special {
        return Err(ServerFnError::new(
            "this subject is already assigned; use update instead",
        ));
    }
    let degree: Option<(String,)> = sqlx::query_as(
        "SELECT CASE WHEN p.level IN ('postgraduate','doctorate') THEN 'pg' ELSE 'ug' END
         FROM subjects s LEFT JOIN programs p ON p.id = s.program_id
         WHERE s.institution_id = $1 AND s.id = $2",
    )
    .bind(context.institution.id)
    .bind(subject)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((degree,)) = degree else {
        return Err(ServerFnError::new("subject not found"));
    };
    let degree = DegreeLevel::from_code(&degree);
    let settings_row = campus_db::question_papers::settings(&mut tx, context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let semester = Semester::from_code(&settings_row.current_semester);
    let employment: Vec<(uuid::Uuid, String)> = sqlx::query_as(
        "SELECT u.id, coalesce(s.employment_type, 'full_time')
         FROM users u LEFT JOIN staff s ON s.user_id = u.id
         WHERE u.institution_id = $1 AND u.id = ANY($2) AND u.deleted_at IS NULL",
    )
    .bind(context.institution.id)
    .bind(&faculty)
    .fetch_all(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    if employment.len() != faculty.len() {
        return Err(ServerFnError::new("unknown faculty member"));
    }
    let now = chrono::Utc::now().date_naive();
    let prefix = reference_prefix(now, semester, degree);
    let start =
        campus_db::question_papers::max_ref_sequence(&mut tx, context.institution.id, &prefix)
            .await
            .map_err(crate::server_fns::api_err)?;
    let mut papers = Vec::with_capacity(faculty.len());
    for (index, faculty_id) in faculty.iter().enumerate() {
        let external = employment
            .iter()
            .find(|(id, _)| id == faculty_id)
            .map(|(_, kind)| kind == "contract" || kind == "visiting")
            .unwrap_or(false);
        let faculty_type = if external {
            FacultyType::External
        } else {
            FacultyType::Internal
        };
        let sequence = start + 1 + index as u32;
        let ref_no = paper_reference_number(now, semester, degree, faculty_type, sequence)
            .map_err(|error| ServerFnError::new(error.to_string()))?;
        papers.push(campus_db::question_papers::NewPaper {
            ref_no,
            subject_id: subject,
            department_id: department,
            faculty_user_id: *faculty_id,
            deadline,
            semester: semester.as_str().to_string(),
            degree_level: degree.as_str().to_string(),
            paper_type: if external { "external" } else { "internal" }.to_string(),
        });
    }
    if input.is_update {
        campus_db::question_papers::cancel_assignments(&mut tx, context.institution.id, subject)
            .await
            .map_err(crate::server_fns::api_err)?;
    }
    let inserted =
        campus_db::question_papers::insert_assignments(&mut tx, context.institution.id, &papers)
            .await
            .map_err(crate::server_fns::api_err)?;
    let experts = faculty
        .iter()
        .take(MAX_EXPERTS)
        .copied()
        .collect::<Vec<_>>();
    campus_db::question_papers::set_assigned_locked(
        &mut tx,
        context.institution.id,
        subject,
        true,
        &experts,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "create",
        "question_paper_assignment",
        Some(&input.subject_id),
        serde_json::json!({ "faculty": faculty.len(), "deadline": input.deadline, "update": input.is_update }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(inserted as i64)
}

#[server]
pub async fn qp_papers(
    query: Option<String>,
    status: Option<String>,
    semester: Option<String>,
    usage_status: Option<String>,
    subject_id: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<QpPaperItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let subject = subject_id
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(parse_id)
        .transpose()?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let (rows, total) = campus_db::question_papers::list_papers(
        &mut tx,
        context.institution.id,
        None,
        subject,
        status.as_deref().filter(|value| !value.is_empty()),
        semester.as_deref().filter(|value| !value.is_empty()),
        usage_status.as_deref().filter(|value| !value.is_empty()),
        query.as_deref().filter(|value| !value.trim().is_empty()),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(ListResponse::new(
        rows.into_iter().map(paper_item).collect(),
        None,
        Some(total),
    ))
}

#[server]
pub async fn qp_my_papers() -> Result<Vec<QpPaperItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let (rows, _) = campus_db::question_papers::list_papers(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        None,
        None,
        None,
        None,
        None,
        100,
        0,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows.into_iter().map(paper_item).collect())
}

#[server]
pub async fn qp_paper_upload(
    paper_id: String,
    file_name: String,
    data_base64: String,
) -> Result<bool, ServerFnError> {
    use crate::server::{auth, storage};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Update)).await?;
    let id = parse_id(&paper_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let settings_row = campus_db::question_papers::settings(&mut tx, context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    if !settings_row.upload_permission && !can_manage(&context) {
        return Err(ServerFnError::new(
            "the exam controller has not opened paper uploads",
        ));
    }
    let (key, name, content_type, size) =
        store_paper_file(&context, "question-papers", &file_name, &data_base64).await?;
    if let Err(error) = campus_db::question_papers::save_paper_file(
        &mut tx,
        context.institution.id,
        id,
        context.user.id,
        &key,
        &name,
        &content_type,
        size,
    )
    .await
    {
        let _ = storage::remove(&key).await;
        return Err(crate::server_fns::api_err(error));
    }
    audit(
        &mut tx,
        &context,
        "upload",
        "question_paper",
        Some(&paper_id),
        serde_json::json!({ "file_name": name, "size_bytes": size }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_paper_complete(paper_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Update)).await?;
    let id = parse_id(&paper_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    campus_db::question_papers::mark_completed(
        &mut tx,
        context.institution.id,
        id,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "update",
        "question_paper",
        Some(&paper_id),
        serde_json::json!({ "status": "completed" }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_paper_download(paper_id: String) -> Result<Option<AttachmentData>, ServerFnError> {
    use crate::server::{auth, storage};
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let id = parse_id(&paper_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let paper = campus_db::question_papers::get_paper(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    if paper.faculty_user_id != context.user.id && !can_manage(&context) {
        return Err(ServerFnError::new("you can only download your own papers"));
    }
    let file = campus_db::question_papers::paper_file(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let Some((key, file_name, content_type)) = file else {
        return Ok(None);
    };
    let bytes = storage::get(&key).await?;
    Ok(Some(AttachmentData {
        file_name,
        content_type,
        data_base64: encode(bytes),
    }))
}

// ------------------------------------------------------------------- scrutiny

#[server]
pub async fn qp_scrutiny_assign(
    paper_id: String,
    manager_user_id: String,
    notes: Option<String>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let paper = parse_id(&paper_id)?;
    let manager = parse_id(&manager_user_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::question_papers::assign_scrutiny(
        &mut tx,
        context.institution.id,
        paper,
        manager,
        context.user.id,
        notes.as_deref(),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "approve",
        "qp_scrutiny",
        Some(&paper_id),
        serde_json::json!({ "manager_user_id": manager_user_id }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn qp_scrutiny_tasks() -> Result<Vec<QpScrutinyItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let manager = if can_manage(&context) {
        None
    } else {
        Some(context.user.id)
    };
    let rows =
        campus_db::question_papers::list_scrutiny(&mut tx, context.institution.id, manager, None)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows.into_iter().map(scrutiny_item).collect())
}

#[server]
pub async fn qp_scrutiny_upload(
    scrutiny_id: String,
    file_name: String,
    data_base64: String,
) -> Result<bool, ServerFnError> {
    use crate::server::{auth, storage};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Update)).await?;
    let id = parse_id(&scrutiny_id)?;
    let (key, name, content_type, size) =
        store_paper_file(&context, "scrutiny", &file_name, &data_base64).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    if let Err(error) = campus_db::question_papers::save_scrutiny_file(
        &mut tx,
        context.institution.id,
        id,
        context.user.id,
        &key,
        &name,
        &content_type,
        size,
        None,
    )
    .await
    {
        let _ = storage::remove(&key).await;
        return Err(crate::server_fns::api_err(error));
    }
    audit(
        &mut tx,
        &context,
        "upload",
        "qp_scrutiny",
        Some(&scrutiny_id),
        serde_json::json!({ "file_name": name, "size_bytes": size }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_scrutiny_complete(scrutiny_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Update)).await?;
    let id = parse_id(&scrutiny_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    campus_db::question_papers::complete_scrutiny(
        &mut tx,
        context.institution.id,
        id,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "approve",
        "qp_scrutiny",
        Some(&scrutiny_id),
        serde_json::json!({ "status": "completed" }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_scrutiny_download(
    scrutiny_id: String,
) -> Result<Option<AttachmentData>, ServerFnError> {
    use crate::server::{auth, storage};
    use campus_domain::rbac::{Module, Permission};
    let context = auth::require(Permission::view(Module::QuestionPapers)).await?;
    let id = parse_id(&scrutiny_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(uuid::Uuid,)> = sqlx::query_as(
        "SELECT manager_user_id FROM qp_scrutiny
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((manager,)) = row else {
        return Err(ServerFnError::new("scrutiny task not found"));
    };
    if manager != context.user.id && !can_manage(&context) {
        return Err(ServerFnError::new("this scrutiny task is not yours"));
    }
    let file = campus_db::question_papers::scrutiny_file(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let Some((key, file_name, content_type)) = file else {
        return Ok(None);
    };
    let bytes = storage::get(&key).await?;
    Ok(Some(AttachmentData {
        file_name,
        content_type,
        data_base64: encode(bytes),
    }))
}

#[server]
pub async fn qp_scrutiny_managers(
    department_id: Option<String>,
) -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let department = department_id
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(parse_id)
        .transpose()?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows =
        campus_db::question_papers::scrutiny_managers(&mut tx, context.institution.id, department)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|(id, label)| LookupOption {
            id: id.to_string(),
            label,
        })
        .collect())
}

// ---------------------------------------------------------------------- usage

#[server]
pub async fn qp_mark_used(
    paper_id: String,
    session: String,
    semester: String,
    degree: String,
    regulation: String,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let id = parse_id(&paper_id)?;
    let paper_use = PaperUse {
        session,
        semester: Semester::from_code(&semester),
        degree: DegreeLevel::from_code(&degree),
        regulation,
    };
    paper_use
        .validate()
        .map_err(|error| ServerFnError::new(error.to_string()))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let paper = campus_db::question_papers::get_paper(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let status = PaperStatus::from_code(&paper.status)
        .ok_or_else(|| ServerFnError::new("unknown paper status"))?;
    let usage = if paper.usage_status == "used" {
        UsageStatus::Used
    } else {
        UsageStatus::Unused
    };
    if !can_mark_used(status, usage) {
        return Err(ServerFnError::new(
            "only a completed, unused paper can be marked used",
        ));
    }
    campus_db::question_papers::mark_used(
        &mut tx,
        context.institution.id,
        id,
        paper_use.session.trim(),
        paper_use.semester.as_str(),
        paper_use.degree.as_str(),
        paper_use.regulation.trim(),
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    audit(
        &mut tx,
        &context,
        "approve",
        "question_paper",
        Some(&paper_id),
        serde_json::json!({
            "usage": "used",
            "session": paper_use.session,
            "semester": paper_use.semester.as_str(),
            "degree": paper_use.degree.as_str(),
        }),
    )
    .await?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(true)
}

#[server]
pub async fn qp_reports() -> Result<QpReportItem, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Manage)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let settings_row = campus_db::question_papers::settings(&mut tx, context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let summary = campus_db::question_papers::status_summary(
        &mut tx,
        context.institution.id,
        &settings_row.current_semester,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    let faculty = campus_db::question_papers::faculty_load(
        &mut tx,
        context.institution.id,
        &settings_row.current_semester,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(QpReportItem {
        summary: QpStatusSummaryItem {
            assigned: summary.assigned,
            uploaded: summary.uploaded,
            completed: summary.completed,
            in_scrutiny: summary.in_scrutiny,
            changes_completed: summary.changes_completed,
            cancelled: summary.cancelled,
            used: summary.used,
            unused: summary.unused,
        },
        faculty: faculty
            .into_iter()
            .map(|row| QpFacultyLoadItem {
                faculty_user_id: row.faculty_user_id.to_string(),
                faculty_name: row.faculty_name,
                department_name: row.department_name,
                assigned: row.assigned,
                completed: row.completed,
                used: row.used,
            })
            .collect(),
    })
}

// ---------------------------------------------------------------- ERP Office

/// Whether an office document server is configured for this deployment.
#[server]
pub async fn qp_office_available() -> Result<bool, ServerFnError> {
    use crate::server::{auth, office};
    use campus_domain::rbac::{Module, Permission};
    let _ = auth::require(Permission::view(Module::QuestionPapers)).await?;
    Ok(office::OfficeConfig::from_env()
        .filter(office::OfficeConfig::enabled)
        .is_some())
}

/// Opens an ERP Office editing session for a DOCX paper and returns the path
/// the UI embeds. Only the assignee or an exam-cell manager may edit.
#[server]
pub async fn qp_paper_edit(paper_id: String) -> Result<String, ServerFnError> {
    use crate::server::{auth, office};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::QuestionPapers, Action::Update)).await?;
    let id = parse_id(&paper_id)?;
    let config = office::OfficeConfig::from_env()
        .filter(office::OfficeConfig::enabled)
        .ok_or_else(|| ServerFnError::new("ERP Office is not configured"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let paper = campus_db::question_papers::get_paper(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    if paper.faculty_user_id != context.user.id && !can_manage(&context) {
        return Err(ServerFnError::new("you can only edit your own papers"));
    }
    if !paper.has_file {
        return Err(ServerFnError::new("upload a paper first"));
    }
    if !paper
        .file_name
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .ends_with(".docx")
    {
        return Err(ServerFnError::new(
            "only DOCX papers can be edited in ERP Office",
        ));
    }
    if paper.usage_status == "used" || paper.status == "cancelled" {
        return Err(ServerFnError::new("this paper can no longer be edited"));
    }
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(office::editor_path(
        &config,
        context.institution.id,
        id,
        context.user.id,
    ))
}

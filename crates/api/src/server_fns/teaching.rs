//! Attendance, examinations and results server functions.

use dioxus::prelude::*;

use crate::dto::{
    AttendanceSessionItem, ExamEventItem, ExamSchemeItem, GradeBandItem, GradingScaleItem,
    ListResponse, MarkRosterItem, ResultCourseItem, ResultListItem, RevaluationItem, RosterItem,
    SchemeComponentItem,
};
use crate::server_fns::api_err;

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid identifier"))
}

#[server]
pub async fn attendance_sessions(
    section_id: Option<String>,
    on_date: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<AttendanceSessionItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Attendance, Action::View)).await?;
    let section = section_id.as_deref().map(parse_id).transpose()?;
    let date = on_date
        .as_deref()
        .map(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| ServerFnError::new("invalid date"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::attendance::list_sessions(
        &mut tx,
        context.institution.id,
        section,
        date,
        limit.unwrap_or(50),
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| AttendanceSessionItem {
            id: r.id.to_string(),
            section_id: r.section_id.to_string(),
            section_name: r.section_name,
            subject_id: r.subject_id.to_string(),
            subject_name: r.subject_name,
            faculty_name: r.faculty_name,
            session_date: r.session_date,
            slot_start: r.slot_start,
            slot_end: r.slot_end,
            status: r.status,
            marked: r.marked,
            total_students: r.total_students,
        })
        .collect())
}

#[server]
pub async fn attendance_roster(session_id: String) -> Result<Vec<RosterItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Attendance, Action::View)).await?;
    let id = parse_id(&session_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::attendance::roster(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| RosterItem {
            student_id: r.student_id.to_string(),
            admission_number: r.admission_number,
            full_name: r.full_name,
            mark: r.mark,
            remarks: r.remarks,
        })
        .collect())
}

#[server]
pub async fn attendance_save(
    session_id: String,
    records: Vec<(String, String)>,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Attendance, Action::Create)).await?;
    let id = parse_id(&session_id)?;
    let mut parsed = Vec::with_capacity(records.len());
    for (student, mark) in records {
        parsed.push((parse_id(&student)?, mark));
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let written = campus_db::attendance::save_records(
        &mut tx,
        context.institution.id,
        id,
        &parsed,
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(i64::try_from(written).unwrap_or(i64::MAX))
}

#[server]
pub async fn exams_events(limit: Option<i64>) -> Result<Vec<ExamEventItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows =
        campus_db::exams::list_events(&mut tx, context.institution.id, None, limit.unwrap_or(50))
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| ExamEventItem {
            id: r.id.to_string(),
            name: r.name,
            subject_name: r.subject_name,
            exam_date: r.exam_date,
            max_marks: r.max_marks,
            exam_type: r.exam_type,
            status: r.status,
        })
        .collect())
}

#[server]
pub async fn exams_roster(event_id: String) -> Result<Vec<MarkRosterItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::View)).await?;
    let id = parse_id(&event_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::exams::mark_roster(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| MarkRosterItem {
            student_id: r.student_id.to_string(),
            admission_number: r.admission_number,
            full_name: r.full_name,
            obtained: r.obtained,
            moderated: r.moderated,
            max_marks: r.max_marks,
        })
        .collect())
}

#[server]
pub async fn exams_save_marks(
    event_id: String,
    entries: Vec<(String, Option<f64>)>,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::Update)).await?;
    let id = parse_id(&event_id)?;
    let mut parsed = Vec::with_capacity(entries.len());
    for (student, obtained) in entries {
        parsed.push((parse_id(&student)?, obtained));
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let written = campus_db::exams::save_marks(
        &mut tx,
        context.institution.id,
        id,
        &parsed,
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(i64::try_from(written).unwrap_or(i64::MAX))
}

#[server]
pub async fn results_list(
    term_id: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<ResultListItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::View)).await?;
    let term = term_id.as_deref().map(parse_id).transpose()?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::exams::list_results(
        &mut tx,
        context.institution.id,
        term,
        status.as_deref(),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(ListResponse::new(
        rows.into_iter()
            .map(|r| ResultListItem {
                id: r.id.to_string(),
                student_id: r.student_id.to_string(),
                student_name: r.student_name,
                admission_number: r.admission_number,
                term_name: r.term_name,
                sgpa_hundredths: r.sgpa_hundredths,
                cgpa_hundredths: r.cgpa_hundredths,
                status: r.status,
                published_at: r.published_at.map(|t| t.to_rfc3339()),
            })
            .collect(),
        None,
        None,
    ))
}

#[server]
pub async fn results_publish(term_id: String) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::Approve)).await?;
    let term = parse_id(&term_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let published =
        campus_db::exams::publish_results(&mut tx, context.institution.id, term, context.user.id)
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(i64::try_from(published).unwrap_or(i64::MAX))
}

// ---------------------------------------------------- exam configuration

#[server]
pub async fn grading_scales() -> Result<Vec<GradingScaleItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::exams::list_grading_scales(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| GradingScaleItem {
            id: row.id.to_string(),
            name: row.name,
            bands: serde_json::from_value(row.bands).unwrap_or_default(),
            is_default: row.is_default,
        })
        .collect())
}

#[server]
pub async fn grading_scale_create(
    name: String,
    bands: Vec<GradeBandItem>,
    make_default: bool,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::Create)).await?;
    let parsed = bands
        .into_iter()
        .map(|band| campus_db::exams::GradeBand {
            grade: band.grade,
            min_bp: band.min_bp,
            max_bp: band.max_bp,
        })
        .collect::<Vec<_>>();
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::exams::create_grading_scale(
        &mut tx,
        context.institution.id,
        &name,
        &parsed,
        make_default,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn grading_scale_set_default(scale_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::Update)).await?;
    let id = uuid::Uuid::parse_str(&scale_id)
        .map_err(|_| ServerFnError::new("invalid grading scale"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let changed = campus_db::exams::set_default_grading_scale(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(changed)
}

#[server]
pub async fn exam_schemes() -> Result<Vec<ExamSchemeItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::exams::list_exam_schemes(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| ExamSchemeItem {
            id: row.id.to_string(),
            name: row.name,
            program_id: row.program_id.map(|id| id.to_string()),
            program_name: row.program_name,
            grading_scale_id: row.grading_scale_id.map(|id| id.to_string()),
            components: serde_json::from_value(row.components).unwrap_or_default(),
            pass_percent_bp: row.pass_percent_bp,
            is_active: row.is_active,
            events: row.events,
        })
        .collect())
}

#[server]
pub async fn exam_scheme_create(
    name: String,
    program_id: Option<String>,
    components: Vec<SchemeComponentItem>,
    grading_scale_id: Option<String>,
    pass_percent_bp: i32,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::Create)).await?;
    let program = program_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid programme"))?;
    let scale = grading_scale_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid grading scale"))?;
    let payload = components
        .into_iter()
        .map(|component| {
            serde_json::json!({ "name": component.name, "weight_bp": component.weight_bp })
        })
        .collect::<Vec<_>>();
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::exams::create_exam_scheme(
        &mut tx,
        context.institution.id,
        &name,
        program,
        None,
        &payload,
        scale,
        pass_percent_bp,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn exam_scheme_set_active(
    scheme_id: String,
    active: bool,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::Update)).await?;
    let id = uuid::Uuid::parse_str(&scheme_id).map_err(|_| ServerFnError::new("invalid scheme"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let changed =
        campus_db::exams::set_exam_scheme_active(&mut tx, context.institution.id, id, active)
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(changed)
}

// ------------------------------------------------------------- revaluation

#[server]
pub async fn result_courses(
    student_id: Option<String>,
) -> Result<Vec<ResultCourseItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::View)).await?;
    let requested = student_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid student"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let own = campus_db::leaves::own_student_id(&mut tx, context.institution.id, context.user.id)
        .await
        .map_err(api_err)?;
    if let Some(target) = requested
        && Some(target) != own
        && !context
            .permissions
            .contains(Permission::new(Module::Results, Action::Update))
    {
        return Err(ServerFnError::new("you can only view your own results"));
    }
    let rows = campus_db::exams::list_result_courses(
        &mut tx,
        context.institution.id,
        requested.or(own),
        500,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| ResultCourseItem {
            id: row.id.to_string(),
            student_id: row.student_id.to_string(),
            subject_name: row.subject_name,
            grade: row.grade,
            points: row.points,
            percentage_bp: row.percentage_bp,
            is_pass: row.is_pass,
        })
        .collect())
}

#[server]
pub async fn revaluations(
    state: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<RevaluationItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::exams::list_revaluations(
        &mut tx,
        context.institution.id,
        state.as_deref(),
        limit.unwrap_or(100),
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| RevaluationItem {
            id: row.id.to_string(),
            result_course_id: row.result_course_id.to_string(),
            student_id: row.student_id.to_string(),
            student_name: row.student_name,
            admission_number: row.admission_number,
            subject_name: row.subject_name,
            state: row.state,
            fee_minor: row.fee_minor,
            reason: row.reason,
            original_bp: row.original_bp,
            revised_bp: row.revised_bp,
            requested_at: row.requested_at.to_rfc3339(),
            resolved_at: row.resolved_at.map(|d| d.to_rfc3339()),
        })
        .collect())
}

#[server]
pub async fn revaluation_request(
    result_course_id: String,
    student_id: Option<String>,
    reason: String,
    fee_minor: i64,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::Create)).await?;
    let course = uuid::Uuid::parse_str(&result_course_id)
        .map_err(|_| ServerFnError::new("invalid result course"))?;
    let requested = student_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid student"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let own = campus_db::leaves::own_student_id(&mut tx, context.institution.id, context.user.id)
        .await
        .map_err(api_err)?;
    let target = requested
        .or(own)
        .ok_or_else(|| ServerFnError::new("choose a student"))?;
    if Some(target) != own
        && !context
            .permissions
            .contains(Permission::new(Module::Results, Action::Update))
    {
        return Err(ServerFnError::new(
            "you can only request your own revaluation",
        ));
    }
    let id = campus_db::exams::request_revaluation(
        &mut tx,
        context.institution.id,
        course,
        target,
        &reason,
        fee_minor,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        "revaluation_request",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "result_course_id": result_course_id, "fee_minor": fee_minor })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn revaluation_resolve(
    request_id: String,
    revise: bool,
    revised_bp: Option<i32>,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::Approve)).await?;
    let id =
        uuid::Uuid::parse_str(&request_id).map_err(|_| ServerFnError::new("invalid request"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let resolved = campus_db::exams::resolve_revaluation(
        &mut tx,
        context.institution.id,
        id,
        revise,
        revised_bp,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        if revise { "revise" } else { "reject" },
        "revaluation_request",
        Some(&request_id),
        None,
        Some(&serde_json::json!({ "revised_bp": revised_bp })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(resolved)
}

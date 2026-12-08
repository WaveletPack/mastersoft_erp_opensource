//! Attendance, examinations and results server functions.

use dioxus::prelude::*;

use crate::dto::{
    AttendanceSessionItem, ExamEventItem, ListResponse, MarkRosterItem, ResultListItem, RosterItem,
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

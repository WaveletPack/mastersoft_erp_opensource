//! Hostel occupancy and visitor-log service.

use uuid::Uuid;

use campus_db::hostel as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    HostelAllotmentItem, HostelBedItem, HostelRoomItem, HostelVisitorInput, HostelVisitorItem,
    LookupOption,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

pub async fn rooms() -> ApiResult<Vec<HostelRoomItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows = repo::list_rooms(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| HostelRoomItem {
            id: r.id.to_string(),
            building_name: r.building_name,
            room_number: r.room_number,
            room_type: r.room_type,
            capacity: r.capacity,
            occupied: r.occupied,
            fee_minor: r.fee_minor,
        })
        .collect())
}

pub async fn beds(room_id: &str) -> ApiResult<Vec<HostelBedItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let room = parse_id(room_id, "room_id")?;
    let rows = repo::list_beds(&mut scope.tx, scope.ctx.institution.id, room).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|b| HostelBedItem {
            id: b.id.to_string(),
            bed_label: b.bed_label,
            status: b.status,
            occupant_name: b.occupant_name,
            admission_number: b.admission_number,
        })
        .collect())
}

pub async fn allot(bed_id: &str, student_id: &str) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Create)).await?;
    let bed = parse_id(bed_id, "bed_id")?;
    let student = parse_id(student_id, "student_id")?;
    let year: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM academic_years WHERE institution_id = $1 AND is_current LIMIT 1",
    )
    .bind(scope.ctx.institution.id)
    .fetch_optional(&mut *scope.tx)
    .await
    .map_err(ApiError::from)?;
    let allotment = repo::allot(
        &mut scope.tx,
        scope.ctx.institution.id,
        bed,
        student,
        year.map(|y| y.0),
        Some(scope.ctx.user.id),
    )
    .await?;
    scope.commit().await?;
    Ok(allotment.to_string())
}

pub async fn vacate(allotment_id: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Update)).await?;
    let id = parse_id(allotment_id, "allotment_id")?;
    let vacated = repo::vacate(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(vacated)
}

pub async fn allotments(active_only: bool) -> ApiResult<Vec<HostelAllotmentItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows =
        repo::list_allotments(&mut scope.tx, scope.ctx.institution.id, active_only, 100).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|a| HostelAllotmentItem {
            id: a.id.to_string(),
            student_name: a.student_name,
            admission_number: a.admission_number,
            room_number: a.room_number,
            bed_label: a.bed_label,
            allotted_on: a.allotted_on,
            status: a.status,
        })
        .collect())
}

pub async fn visitors() -> ApiResult<Vec<HostelVisitorItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows = repo::list_visitors(&mut scope.tx, scope.ctx.institution.id, 100).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|v| HostelVisitorItem {
            id: v.id.to_string(),
            student_name: v.student_name,
            visitor_name: v.visitor_name,
            relation: v.relation,
            purpose: v.purpose,
            in_at: v.in_at.to_rfc3339(),
            out_at: v.out_at.map(|t| t.to_rfc3339()),
        })
        .collect())
}

pub async fn log_visitor(input: HostelVisitorInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Create)).await?;
    let student = parse_id(&input.student_id, "student_id")?;
    let id = repo::log_visitor(
        &mut scope.tx,
        scope.ctx.institution.id,
        student,
        &input.visitor_name,
        input.relation.as_deref(),
        input.phone.as_deref(),
        input.purpose.as_deref(),
        Some(scope.ctx.user.id),
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn checkout_visitor(visitor_id: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Update)).await?;
    let id = parse_id(visitor_id, "visitor_id")?;
    let checked = repo::checkout_visitor(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(checked)
}

pub async fn student_options() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows =
        campus_db::students::student_lookup(&mut scope.tx, scope.ctx.institution.id, None, 100)
            .await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|s| LookupOption {
            id: s.id.to_string(),
            label: s.label,
        })
        .collect())
}

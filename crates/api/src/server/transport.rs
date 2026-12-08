//! Transport service.

use uuid::Uuid;

use campus_db::transport as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    LookupOption, TransportAllocationItem, TransportDriverItem, TransportRouteItem,
    TransportStopItem, TransportVehicleItem,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

pub async fn routes() -> ApiResult<Vec<TransportRouteItem>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
    let rows = repo::list_routes(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| TransportRouteItem {
            id: r.id.to_string(),
            name: r.name,
            code: r.code,
            start_point: r.start_point,
            end_point: r.end_point,
            fee_minor: r.fee_minor,
            is_active: r.is_active,
            stops: r.stops,
            allocated: r.allocated,
        })
        .collect())
}

pub async fn stops(route_id: &str) -> ApiResult<Vec<TransportStopItem>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
    let route = parse_id(route_id, "route_id")?;
    let rows = repo::list_stops(&mut scope.tx, scope.ctx.institution.id, route).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|s| TransportStopItem {
            id: s.id.to_string(),
            name: s.name,
            sequence: s.sequence,
            pickup_time: s.pickup_time.map(|t| t.to_string()),
            drop_time: s.drop_time.map(|t| t.to_string()),
        })
        .collect())
}

pub async fn allocations(active_only: bool) -> ApiResult<Vec<TransportAllocationItem>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
    let rows =
        repo::list_allocations(&mut scope.tx, scope.ctx.institution.id, active_only, 100).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|a| TransportAllocationItem {
            id: a.id.to_string(),
            student_name: a.student_name,
            admission_number: a.admission_number,
            route_name: a.route_name,
            stop_name: a.stop_name,
            status: a.status,
            created_at: a.created_at.to_rfc3339(),
        })
        .collect())
}

pub async fn allocate(
    student_id: String,
    route_id: String,
    stop_id: Option<String>,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Transport, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let student = parse_id(&student_id, "student_id")?;
    let route = parse_id(&route_id, "route_id")?;
    let stop = stop_id
        .as_deref()
        .map(|v| parse_id(v, "stop_id"))
        .transpose()?;
    let year: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM academic_years WHERE institution_id = $1 AND is_current LIMIT 1",
    )
    .bind(tenant)
    .fetch_optional(&mut *scope.tx)
    .await
    .map_err(ApiError::from)?;
    let id = repo::allocate(
        &mut scope.tx,
        tenant,
        student,
        route,
        stop,
        year.map(|y| y.0),
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn cancel(allocation_id: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Transport, Action::Update)).await?;
    let id = parse_id(allocation_id, "allocation_id")?;
    let cancelled = repo::cancel_allocation(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(cancelled)
}

pub async fn stop_options(route_id: &str) -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
    let route = parse_id(route_id, "route_id")?;
    let rows = repo::stop_options(&mut scope.tx, scope.ctx.institution.id, route).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|s| LookupOption {
            id: s.id.to_string(),
            label: s.label,
        })
        .collect())
}

pub async fn student_options() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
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

pub async fn vehicles() -> ApiResult<Vec<TransportVehicleItem>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
    let rows = repo::list_vehicles(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| TransportVehicleItem {
            id: row.id.to_string(),
            registration_no: row.registration_no,
            capacity: row.capacity,
            model: row.model,
            insurance_expiry: row.insurance_expiry.map(|d| d.to_string()),
            fitness_expiry: row.fitness_expiry.map(|d| d.to_string()),
        })
        .collect())
}

pub async fn create_vehicle(
    registration_no: String,
    capacity: i32,
    model: Option<String>,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Transport, Action::Create)).await?;
    let id = repo::create_vehicle(
        &mut scope.tx,
        scope.ctx.institution.id,
        &registration_no,
        capacity,
        model.as_deref(),
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "transport_vehicle",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "registration_no": registration_no, "capacity": capacity })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn drivers() -> ApiResult<Vec<TransportDriverItem>> {
    let mut scope = request::scope(Permission::view(Module::Transport)).await?;
    let rows = repo::list_drivers(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| TransportDriverItem {
            id: row.id.to_string(),
            name: row.name,
            phone: row.phone,
            license_no: row.license_no,
            license_expiry: row.license_expiry.map(|d| d.to_string()),
        })
        .collect())
}

pub async fn create_driver(
    name: String,
    phone: Option<String>,
    license_no: String,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Transport, Action::Create)).await?;
    let id = repo::create_driver(
        &mut scope.tx,
        scope.ctx.institution.id,
        &name,
        phone.as_deref(),
        &license_no,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "transport_driver",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "name": name, "license_no": license_no })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

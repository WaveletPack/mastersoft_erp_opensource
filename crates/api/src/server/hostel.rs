//! Hostel occupancy and visitor-log service.

use uuid::Uuid;

use campus_db::hostel as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    HostelAllotmentItem, HostelBedItem, HostelOutpassItem, HostelRoomItem, HostelVisitorInput,
    HostelVisitorItem, LookupOption, MessPlanItem, MessSubscriptionItem,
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

pub async fn outpasses(status: Option<String>) -> ApiResult<Vec<HostelOutpassItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows = repo::list_outpasses(
        &mut scope.tx,
        scope.ctx.institution.id,
        status.as_deref(),
        100,
    )
    .await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| HostelOutpassItem {
            id: row.id.to_string(),
            student_id: row.student_id.to_string(),
            student_name: row.student_name,
            admission_number: row.admission_number,
            reason: row.reason,
            from_at: row.from_at.to_rfc3339(),
            to_at: row.to_at.to_rfc3339(),
            status: row.status,
            decided_at: row.decided_at.map(|d| d.to_rfc3339()),
        })
        .collect())
}

/// Files an outpass. Without a student id it applies to the caller's own
/// student record; other students need the approve permission.
pub async fn request_outpass(
    student_id: Option<String>,
    reason: String,
    from_at: String,
    to_at: String,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Create)).await?;
    let from = chrono::DateTime::parse_from_rfc3339(&from_at)
        .map_err(|_| ApiError::validation("from_at", "invalid date"))?
        .with_timezone(&chrono::Utc);
    let to = chrono::DateTime::parse_from_rfc3339(&to_at)
        .map_err(|_| ApiError::validation("to_at", "invalid date"))?
        .with_timezone(&chrono::Utc);
    let requested = student_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(|v| parse_id(v, "student_id"))
        .transpose()?;
    let own = campus_db::leaves::own_student_id(
        &mut scope.tx,
        scope.ctx.institution.id,
        scope.ctx.user.id,
    )
    .await?;
    let target = requested
        .or(own)
        .ok_or_else(|| ApiError::validation("student_id", "choose a student"))?;
    if Some(target) != own
        && !scope
            .ctx
            .permissions
            .contains(Permission::new(Module::Hostel, Action::Approve))
    {
        return Err(ApiError::Forbidden);
    }
    let id = repo::request_outpass(
        &mut scope.tx,
        scope.ctx.institution.id,
        target,
        &reason,
        from,
        to,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "hostel_outpass",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "student_id": target })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn decide_outpass(id: &str, approve: bool) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Approve)).await?;
    let outpass = parse_id(id, "outpass_id")?;
    let decided = repo::decide_outpass(
        &mut scope.tx,
        scope.ctx.institution.id,
        outpass,
        approve,
        scope.ctx.user.id,
    )
    .await?;
    scope.commit().await?;
    Ok(decided)
}

pub async fn mess_plans() -> ApiResult<Vec<MessPlanItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows = repo::list_mess_plans(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| MessPlanItem {
            id: row.id.to_string(),
            name: row.name,
            monthly_minor: row.monthly_minor,
            is_active: row.is_active,
            subscribers: row.subscribers,
        })
        .collect())
}

pub async fn create_mess_plan(name: String, monthly_minor: i64) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Create)).await?;
    let id = repo::create_mess_plan(
        &mut scope.tx,
        scope.ctx.institution.id,
        &name,
        monthly_minor,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "mess_plan",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "name": name, "monthly_minor": monthly_minor })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn mess_subscriptions(limit: Option<i64>) -> ApiResult<Vec<MessSubscriptionItem>> {
    let mut scope = request::scope(Permission::view(Module::Hostel)).await?;
    let rows = repo::list_mess_subscriptions(
        &mut scope.tx,
        scope.ctx.institution.id,
        limit.unwrap_or(100),
    )
    .await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| MessSubscriptionItem {
            id: row.id.to_string(),
            student_id: row.student_id.to_string(),
            student_name: row.student_name,
            admission_number: row.admission_number,
            plan_name: row.plan_name,
            monthly_minor: row.monthly_minor,
            starts_on: row.starts_on.to_string(),
            ends_on: row.ends_on.map(|d| d.to_string()),
            status: row.status,
        })
        .collect())
}

pub async fn subscribe_mess(
    student_id: String,
    mess_plan_id: String,
    starts_on: String,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Create)).await?;
    let student = parse_id(&student_id, "student_id")?;
    let plan = parse_id(&mess_plan_id, "mess_plan_id")?;
    let start = chrono::NaiveDate::parse_from_str(&starts_on, "%Y-%m-%d")
        .map_err(|_| ApiError::validation("starts_on", "expected YYYY-MM-DD"))?;
    let id = repo::subscribe_mess(
        &mut scope.tx,
        scope.ctx.institution.id,
        student,
        plan,
        start,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "mess_subscription",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "student_id": student_id, "mess_plan_id": mess_plan_id })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn cancel_mess_subscription(subscription_id: String) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Hostel, Action::Update)).await?;
    let id = parse_id(&subscription_id, "subscription_id")?;
    let cancelled = repo::cancel_mess_subscription(
        &mut scope.tx,
        scope.ctx.institution.id,
        id,
        chrono::Utc::now().date_naive(),
    )
    .await?;
    scope.commit().await?;
    Ok(cancelled)
}

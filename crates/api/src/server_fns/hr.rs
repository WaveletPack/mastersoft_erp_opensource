//! HR server functions: staff leave types and requests, staff attendance.

use dioxus::prelude::*;

use crate::dto::{
    LookupOption, StaffAttendanceItem, StaffLeaveBalanceItem, StaffLeaveItem, StaffLeaveTypeItem,
};

#[server]
pub async fn hr_staff_options() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::View)).await?;
    let app = state().await?;
    let mut conn = app
        .db
        .pool()
        .acquire()
        .await
        .map_err(crate::server_fns::api_err)?;
    let rows = campus_db::hr::list_staff(&mut conn, context.institution.id, 200)
        .await
        .map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| LookupOption {
            id: row.id.to_string(),
            label: format!(
                "{} · {}",
                row.user_name.unwrap_or(row.employee_no),
                row.designation
            ),
        })
        .collect())
}

#[server]
pub async fn hr_leave_types() -> Result<Vec<StaffLeaveTypeItem>, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::View)).await?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let rows = campus_db::hr::list_leave_types(&mut tx, context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| StaffLeaveTypeItem {
            id: row.id.to_string(),
            name: row.name,
            code: row.code,
            annual_quota: row.annual_quota,
            is_paid: row.is_paid,
        })
        .collect())
}

#[server]
pub async fn hr_leave_type_create(
    name: String,
    code: String,
    annual_quota: i32,
    is_paid: bool,
) -> Result<String, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::Create)).await?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let id = campus_db::hr::create_leave_type(
        &mut tx,
        context.institution.id,
        &name,
        &code,
        annual_quota,
        is_paid,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn hr_staff_leaves(
    status: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<StaffLeaveItem>, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::View)).await?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let rows = campus_db::hr::list_staff_leaves(
        &mut tx,
        context.institution.id,
        status.as_deref(),
        limit.unwrap_or(100),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| StaffLeaveItem {
            id: row.id.to_string(),
            staff_id: row.staff_id.to_string(),
            staff_name: row.staff_name,
            employee_no: row.employee_no,
            leave_type: row.leave_type,
            from_date: row.from_date.to_string(),
            to_date: row.to_date.to_string(),
            days: row.days,
            reason: row.reason,
            status: row.status,
            decided_at: row.decided_at.map(|d| d.to_rfc3339()),
        })
        .collect())
}

#[server]
pub async fn hr_staff_leave_request(
    staff_id: String,
    leave_type_id: String,
    from_date: String,
    to_date: String,
    reason: String,
) -> Result<String, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::Create)).await?;
    let staff =
        uuid::Uuid::parse_str(&staff_id).map_err(|_| ServerFnError::new("invalid staff member"))?;
    let leave_type = uuid::Uuid::parse_str(&leave_type_id)
        .map_err(|_| ServerFnError::new("invalid leave type"))?;
    let from = chrono::NaiveDate::parse_from_str(&from_date, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid start date"))?;
    let to = chrono::NaiveDate::parse_from_str(&to_date, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid end date"))?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let id = campus_db::hr::request_staff_leave(
        &mut tx,
        context.institution.id,
        staff,
        leave_type,
        from,
        to,
        &reason,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        "staff_leave",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "staff_id": staff_id, "from": from_date, "to": to_date })),
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn hr_staff_leave_decide(leave_id: String, approve: bool) -> Result<bool, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::Approve)).await?;
    let id = uuid::Uuid::parse_str(&leave_id).map_err(|_| ServerFnError::new("invalid leave"))?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let decided = campus_db::hr::decide_staff_leave(
        &mut tx,
        context.institution.id,
        id,
        approve,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        if approve { "approve" } else { "reject" },
        "staff_leave",
        Some(&leave_id),
        None,
        None,
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(decided)
}

#[server]
pub async fn hr_staff_attendance(date: String) -> Result<Vec<StaffAttendanceItem>, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::View)).await?;
    let day = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid date"))?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let rows = campus_db::hr::list_staff_attendance(&mut tx, context.institution.id, day)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| StaffAttendanceItem {
            id: row.id.to_string(),
            staff_id: row.staff_id.to_string(),
            staff_name: row.staff_name,
            employee_no: row.employee_no,
            attendance_date: row.attendance_date.to_string(),
            status: row.status,
            check_in: row.check_in.map(|t| t.to_string()),
            check_out: row.check_out.map(|t| t.to_string()),
        })
        .collect())
}

#[server]
pub async fn hr_staff_attendance_mark(
    staff_id: String,
    date: String,
    status: String,
) -> Result<String, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::Update)).await?;
    let staff =
        uuid::Uuid::parse_str(&staff_id).map_err(|_| ServerFnError::new("invalid staff member"))?;
    let day = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid date"))?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let id =
        campus_db::hr::mark_staff_attendance(&mut tx, context.institution.id, staff, day, &status)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn hr_leave_balances(
    staff_id: Option<String>,
) -> Result<Vec<StaffLeaveBalanceItem>, ServerFnError> {
    use crate::server::{auth, state};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Hr, Action::View)).await?;
    let staff = staff_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid staff member"))?;
    let app = state().await?;
    let mut tx = app
        .db
        .begin_tenant(context.institution.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let rows = campus_db::hr::leave_balances(&mut tx, context.institution.id, staff)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| StaffLeaveBalanceItem {
            staff_id: row.staff_id.to_string(),
            staff_name: row.staff_name,
            employee_no: row.employee_no,
            leave_type_id: row.leave_type_id.to_string(),
            leave_type: row.leave_type,
            annual_quota: row.annual_quota,
            approved_days: row.approved_days,
            pending_days: row.pending_days,
            remaining: row.remaining,
        })
        .collect())
}

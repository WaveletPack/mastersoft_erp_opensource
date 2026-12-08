//! Student leave server functions.

use dioxus::prelude::*;

use crate::dto::StudentLeaveItem;

#[server]
pub async fn student_leaves(
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<StudentLeaveItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Attendance, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::leaves::list_student_leaves(
        &mut tx,
        context.institution.id,
        status.as_deref(),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| StudentLeaveItem {
            id: row.id.to_string(),
            student_id: row.student_id.to_string(),
            student_name: row.student_name,
            admission_number: row.admission_number,
            leave_type: row.leave_type,
            starts_on: row.starts_on.to_string(),
            ends_on: row.ends_on.to_string(),
            days: row.days,
            reason: row.reason,
            status: row.status,
            decided_at: row.decided_at.map(|d| d.to_rfc3339()),
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

/// Files a leave for a student. Without an id it applies to the caller's own
/// student record; other students need the approve permission.
#[server]
pub async fn student_leave_request(
    student_id: Option<String>,
    leave_type: String,
    starts_on: String,
    ends_on: String,
    reason: String,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Attendance, Action::Create)).await?;
    let start = chrono::NaiveDate::parse_from_str(&starts_on, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid start date"))?;
    let end = chrono::NaiveDate::parse_from_str(&ends_on, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid end date"))?;
    let requested = match student_id.as_deref().filter(|v| !v.is_empty()) {
        Some(value) => {
            Some(uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid student"))?)
        }
        None => None,
    };
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let own = campus_db::leaves::own_student_id(&mut tx, context.institution.id, context.user.id)
        .await
        .map_err(crate::server_fns::api_err)?;
    let target = requested
        .or(own)
        .ok_or_else(|| ServerFnError::new("choose a student"))?;
    if Some(target) != own
        && !context
            .permissions
            .contains(Permission::new(Module::Attendance, Action::Approve))
    {
        return Err(ServerFnError::new("you can only file leave for yourself"));
    }
    let id = campus_db::leaves::request_student_leave(
        &mut tx,
        context.institution.id,
        target,
        &leave_type,
        start,
        end,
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
        "student_leave",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "student_id": target, "from": starts_on, "to": ends_on })),
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn student_leave_decide(leave_id: String, approve: bool) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Attendance, Action::Approve)).await?;
    let id = uuid::Uuid::parse_str(&leave_id).map_err(|_| ServerFnError::new("invalid leave"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let decided = campus_db::leaves::decide_student_leave(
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
        "student_leave",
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

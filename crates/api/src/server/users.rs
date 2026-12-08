//! User administration service.

use uuid::Uuid;

use campus_db::users as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{CreateUserInput, ListResponse, LookupOption, UserListItem};
use crate::error::{ApiError, ApiResult};
use crate::server::{auth, request};

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

fn map_row(row: repo::UserRow) -> UserListItem {
    UserListItem {
        id: row.id.to_string(),
        email: row.email,
        display_name: row.display_name,
        phone: row.phone,
        status: row.status,
        is_super_admin: row.is_super_admin,
        roles: row.roles,
        last_login_at: row.last_login_at.map(|t| t.to_rfc3339()),
        created_at: row.created_at.to_rfc3339(),
    }
}

pub async fn list(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> ApiResult<ListResponse<UserListItem>> {
    let mut scope = request::scope(Permission::view(Module::Users)).await?;
    let (rows, total) = repo::list_users(
        &mut scope.tx,
        scope.ctx.institution.id,
        query.as_deref(),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await?;
    scope.commit().await?;
    Ok(ListResponse::new(
        rows.into_iter().map(map_row).collect(),
        None,
        Some(total),
    ))
}

pub async fn create(input: CreateUserInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Users, Action::Create)).await?;
    if input.password.chars().count() < 10 {
        return Err(ApiError::validation(
            "password",
            "use at least 10 characters",
        ));
    }
    let hash = auth::hash_password(&input.password)?;
    let role = input
        .role_id
        .as_deref()
        .map(|v| parse_id(v, "role_id"))
        .transpose()?;
    let id = repo::create_user(
        &mut scope.tx,
        scope.ctx.institution.id,
        &input.email,
        &input.display_name,
        &hash,
        role,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        None,
        "create",
        "user",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "email": input.email, "display_name": input.display_name })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn set_status(user_id: &str, status: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Users, Action::Update)).await?;
    let id = parse_id(user_id, "user_id")?;
    if id == scope.ctx.user.id {
        return Err(ApiError::validation(
            "user",
            "you cannot change your own status",
        ));
    }
    let changed = repo::set_status(&mut scope.tx, scope.ctx.institution.id, id, status).await?;
    scope.commit().await?;
    Ok(changed)
}

pub async fn assign_role(user_id: &str, role_id: &str) -> ApiResult<()> {
    let mut scope = request::scope(Permission::new(Module::Users, Action::Update)).await?;
    let user = parse_id(user_id, "user_id")?;
    let role = parse_id(role_id, "role_id")?;
    repo::assign_role(&mut scope.tx, scope.ctx.institution.id, user, role).await?;
    scope.commit().await?;
    Ok(())
}

pub async fn reset_password(user_id: &str, new_password: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Users, Action::Manage)).await?;
    if new_password.chars().count() < 10 {
        return Err(ApiError::validation(
            "password",
            "use at least 10 characters",
        ));
    }
    let id = parse_id(user_id, "user_id")?;
    let hash = auth::hash_password(new_password)?;
    let changed = repo::set_password(&mut scope.tx, scope.ctx.institution.id, id, &hash).await?;
    scope.commit().await?;
    Ok(changed)
}

pub async fn roles() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Users)).await?;
    let rows = repo::role_options(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.label,
        })
        .collect())
}

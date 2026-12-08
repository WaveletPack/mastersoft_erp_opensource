//! Role management server functions for the RBAC editor.

use dioxus::prelude::*;

use crate::dto::RoleListItem;
use crate::server_fns::api_err;

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid identifier"))
}

#[server]
pub async fn roles_list() -> Result<Vec<RoleListItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Roles, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::access::list_roles(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| RoleListItem {
            id: r.id.to_string(),
            name: r.name,
            label: r.label,
            is_system: r.is_system,
            permission_count: r.permission_count,
        })
        .collect())
}

#[server]
pub async fn role_permissions(role_id: String) -> Result<Vec<String>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Roles, Action::View)).await?;
    let id = parse_id(&role_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let permissions = campus_db::access::permissions_for_role(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(permissions)
}

#[server]
pub async fn role_save(role_id: String, permissions: Vec<String>) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Roles, Action::Manage)).await?;
    let id = parse_id(&role_id)?;
    for permission in &permissions {
        permission
            .parse::<Permission>()
            .map_err(|_| ServerFnError::new(format!("unknown permission {permission}")))?;
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let count =
        campus_db::access::replace_permissions(&mut tx, context.institution.id, id, &permissions)
            .await
            .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "update",
        "role",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "permissions": permissions })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(i64::try_from(count).unwrap_or(i64::MAX))
}

#[server]
pub async fn role_create(name: String, label: String) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Roles, Action::Manage)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::access::create_role(&mut tx, context.institution.id, &name, &label)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

//! Notification and audit server functions.

use dioxus::prelude::*;

use crate::dto::{
    AuditItem, ModuleOverview, ModuleRecord, NotificationItem, SyncOperation, SyncPushResult,
};
use crate::server_fns::api_err;

#[server]
pub async fn notifications_list() -> Result<Vec<NotificationItem>, ServerFnError> {
    use crate::server::auth;
    let context = auth::require_user().await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::notifications::list_for_user(
        &mut tx,
        context.institution.id,
        context.user.id,
        100,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| NotificationItem {
            id: r.id.to_string(),
            title: r.title,
            body: r.body,
            category: r.category,
            link: r.link,
            read: r.read_at.is_some(),
            created_at: r.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn notification_read(id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    let context = auth::require_user().await?;
    let notification_id =
        uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("invalid notification id"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let changed = campus_db::notifications::mark_read(
        &mut tx,
        context.institution.id,
        context.user.id,
        notification_id,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(changed)
}

#[server]
pub async fn notifications_read_all() -> Result<i64, ServerFnError> {
    use crate::server::auth;
    let context = auth::require_user().await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let changed =
        campus_db::notifications::mark_all_read(&mut tx, context.institution.id, context.user.id)
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(i64::try_from(changed).unwrap_or(i64::MAX))
}

#[server]
pub async fn announcements_list() -> Result<Vec<NotificationItem>, ServerFnError> {
    use crate::server::auth;
    let context = auth::require_user().await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::notifications::list_announcements(&mut tx, context.institution.id, 25)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| NotificationItem {
            id: r.id.to_string(),
            title: r.title,
            body: r.body,
            category: "announcement".into(),
            link: None,
            read: true,
            created_at: r.publish_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn audit_recent(limit: Option<i64>) -> Result<Vec<AuditItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Audit, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::auth::list_audit(
        &mut tx,
        context.institution.id,
        None,
        None,
        limit.unwrap_or(100),
        0,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| AuditItem {
            id: r.id,
            actor_name: r.actor_name,
            action: r.action,
            entity: r.entity,
            entity_id: r.entity_id,
            ip: r.ip,
            occurred_at: r.occurred_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn module_overview(
    module: String,
    limit: Option<i64>,
) -> Result<ModuleOverview, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module as RbacModule, Permission};
    let rbac_module: RbacModule = module
        .parse()
        .map_err(|_| ServerFnError::new("unknown module"))?;
    let context = auth::require(Permission::new(rbac_module, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let overview = campus_db::directory::overview(
        &mut tx,
        context.institution.id,
        &module,
        limit.unwrap_or(100),
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(ModuleOverview {
        module: overview.module,
        title: overview.title,
        count: overview.count,
        records: overview
            .records
            .into_iter()
            .map(|r| ModuleRecord {
                id: r.id.to_string(),
                title: r.title,
                subtitle: r.subtitle,
                status: r.status,
                meta: String::new(),
            })
            .collect(),
    })
}

/// Pushes queued offline operations; returns accepted ids and conflicts.
#[server]
pub async fn sync_push(operations: Vec<SyncOperation>) -> Result<SyncPushResult, ServerFnError> {
    crate::server::sync::push(operations)
        .await
        .map_err(Into::into)
}

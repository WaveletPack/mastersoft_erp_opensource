//! Notification and audit server functions.

use dioxus::prelude::*;

use crate::dto::{
    AuditItem, ModuleOverview, ModuleRecord, NotificationItem, NotificationTemplateItem,
    SyncOperation, SyncPushResult,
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

/// Registers this device's push token for the signed-in user.
#[server]
pub async fn push_register_token(token: String, platform: String) -> Result<String, ServerFnError> {
    use crate::server::{auth, request};
    use campus_domain::rbac::Module;
    let context = auth::require_user().await?;
    let mut tx = request::scope(campus_domain::rbac::Permission::view(Module::Notifications))
        .await?
        .tx;
    let id = campus_db::push::register(
        &mut tx,
        context.institution.id,
        context.user.id,
        &platform,
        &token,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

/// Returns the VAPID public key needed to subscribe to browser push.
#[server]
pub async fn push_public_key() -> Result<Option<String>, ServerFnError> {
    use crate::server::auth;
    auth::require_user().await?;
    Ok(crate::server::web_push::vapid_keys().map(|keys| keys.public_base64()))
}

/// Queues a push notification for a user (defaults to the caller).
#[server]
pub async fn push_send(
    title: String,
    body: String,
    user_id: Option<String>,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Notifications, Action::Create)).await?;
    let target = match user_id {
        Some(value) => {
            uuid::Uuid::parse_str(&value).map_err(|_| ServerFnError::new("invalid user id"))?
        }
        None => context.user.id,
    };
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let tokens = campus_db::push::list_for_user(&mut tx, context.institution.id, target)
        .await
        .map_err(api_err)?;
    let mut queued = 0i64;
    for token in tokens {
        let payload = serde_json::json!({ "token": token.token, "title": title, "body": body });
        campus_db::jobs::enqueue(&mut tx, Some(context.institution.id), "push", &payload, 100)
            .await
            .map_err(api_err)?;
        queued += 1;
    }
    tx.commit().await.map_err(api_err)?;
    Ok(queued)
}

/// Creates a record for a module page (events, helpdesk, library, transport,
/// LMS, inventory, placement, accreditation).
#[server]
pub async fn module_create(
    module: String,
    values: Vec<(String, String)>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module as RbacModule, Permission};
    let parsed: RbacModule = module
        .parse()
        .map_err(|_| ServerFnError::new("unknown module"))?;
    let context = auth::require(Permission::new(parsed, Action::Create)).await?;
    let map: std::collections::BTreeMap<String, String> = values.into_iter().collect();
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::operations::create(
        &mut tx,
        context.institution.id,
        &module,
        &map,
        Some(context.user.id),
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        &module,
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "values": map })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

/// Deletes a record from a module page.
#[server]
pub async fn module_delete(module: String, id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module as RbacModule, Permission};
    let parsed: RbacModule = module
        .parse()
        .map_err(|_| ServerFnError::new("unknown module"))?;
    let context = auth::require(Permission::new(parsed, Action::Delete)).await?;
    let record = uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("invalid id"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let deleted = campus_db::operations::delete(&mut tx, context.institution.id, &module, record)
        .await
        .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "delete",
        &module,
        Some(&id),
        None,
        None,
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(deleted)
}

/// Updates the primary editable field of a module record.
#[server]
pub async fn module_update(
    module: String,
    id: String,
    value: String,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module as RbacModule, Permission};
    let parsed: RbacModule = module
        .parse()
        .map_err(|_| ServerFnError::new("unknown module"))?;
    let context = auth::require(Permission::new(parsed, Action::Update)).await?;
    let record = uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("invalid id"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let updated =
        campus_db::operations::update(&mut tx, context.institution.id, &module, record, &value)
            .await
            .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "update",
        &module,
        Some(&id),
        None,
        Some(&serde_json::json!({ "value": value })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(updated)
}

#[server]
pub async fn notification_templates(
    limit: Option<i64>,
) -> Result<Vec<NotificationTemplateItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Notifications, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::notifications::list_templates(
        &mut tx,
        context.institution.id,
        limit.unwrap_or(100),
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| NotificationTemplateItem {
            id: row.id.to_string(),
            code: row.code,
            channel: row.channel,
            locale: row.locale,
            subject: row.subject,
            body: row.body,
            is_active: row.is_active,
            updated_at: row.updated_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn notification_template_create(
    code: String,
    channel: String,
    locale: String,
    subject: String,
    body: String,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Notifications, Action::Create)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::notifications::create_template(
        &mut tx,
        context.institution.id,
        &code,
        &channel,
        &locale,
        &subject,
        &body,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn notification_template_toggle(
    template_id: String,
    active: bool,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Notifications, Action::Update)).await?;
    let id =
        uuid::Uuid::parse_str(&template_id).map_err(|_| ServerFnError::new("invalid template"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let changed =
        campus_db::notifications::set_template_active(&mut tx, context.institution.id, id, active)
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(changed)
}

#[server]
pub async fn notification_template_delete(template_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Notifications, Action::Delete)).await?;
    let id =
        uuid::Uuid::parse_str(&template_id).map_err(|_| ServerFnError::new("invalid template"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let removed = campus_db::notifications::delete_template(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(removed)
}

/// Renders an in-app template for each recipient and creates the
/// notifications. Other channels need delivery transports that are not
/// configured in this deployment.
#[server]
pub async fn notification_send_template(
    template_id: String,
    user_ids: Vec<String>,
    vars: std::collections::BTreeMap<String, String>,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Notifications, Action::Create)).await?;
    if user_ids.is_empty() || user_ids.len() > 500 {
        return Err(ServerFnError::new("choose between 1 and 500 recipients"));
    }
    let id =
        uuid::Uuid::parse_str(&template_id).map_err(|_| ServerFnError::new("invalid template"))?;
    let recipients = user_ids
        .iter()
        .map(|value| {
            uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid recipient"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let (channel, subject, body) =
        campus_db::notifications::render_template(&mut tx, context.institution.id, id, &vars)
            .await
            .map_err(api_err)?;
    if channel != "in_app" {
        return Err(ServerFnError::new(
            "only in-app delivery is configured; use an in_app template",
        ));
    }
    let title = if subject.trim().is_empty() {
        "Notification".to_string()
    } else {
        subject
    };
    let mut sent = 0i64;
    for recipient in recipients {
        campus_db::notifications::create(
            &mut tx,
            context.institution.id,
            recipient,
            &title,
            &body,
            "template",
            None,
        )
        .await
        .map_err(api_err)?;
        sent += 1;
    }
    tx.commit().await.map_err(api_err)?;
    Ok(sent)
}

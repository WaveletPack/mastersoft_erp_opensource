//! Event registration server functions.

use dioxus::prelude::*;

use crate::dto::EventRegistrationItem;

#[cfg(feature = "server")]
fn registration_item(row: campus_db::operations::EventRegistrationRow) -> EventRegistrationItem {
    EventRegistrationItem {
        id: row.id.to_string(),
        event_id: row.event_id.to_string(),
        event_title: row.event_title,
        starts_at: row.starts_at.to_rfc3339(),
        venue: row.venue,
        user_name: row.user_name,
        registered_at: row.registered_at.to_rfc3339(),
        attended: row.attended,
    }
}

#[server]
pub async fn event_register(event_id: String) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Events, Action::View)).await?;
    let id = uuid::Uuid::parse_str(&event_id).map_err(|_| ServerFnError::new("invalid event"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let registration =
        campus_db::operations::register_event(&mut tx, context.institution.id, id, context.user.id)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(registration.to_string())
}

#[server]
pub async fn event_unregister(event_id: String) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Events, Action::View)).await?;
    let id = uuid::Uuid::parse_str(&event_id).map_err(|_| ServerFnError::new("invalid event"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let removed = campus_db::operations::unregister_event(
        &mut tx,
        context.institution.id,
        id,
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(removed)
}

#[server]
pub async fn event_my_registrations() -> Result<Vec<EventRegistrationItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Events, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::operations::list_event_registrations(
        &mut tx,
        context.institution.id,
        None,
        Some(context.user.id),
        100,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows.into_iter().map(registration_item).collect())
}

#[server]
pub async fn event_registrations(
    event_id: String,
) -> Result<Vec<EventRegistrationItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Events, Action::View)).await?;
    let id = uuid::Uuid::parse_str(&event_id).map_err(|_| ServerFnError::new("invalid event"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::operations::list_event_registrations(
        &mut tx,
        context.institution.id,
        Some(id),
        None,
        500,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows.into_iter().map(registration_item).collect())
}

#[server]
pub async fn event_mark_attended(
    registration_id: String,
    attended: bool,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Events, Action::Update)).await?;
    let id = uuid::Uuid::parse_str(&registration_id)
        .map_err(|_| ServerFnError::new("invalid registration"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let updated =
        campus_db::operations::mark_event_attended(&mut tx, context.institution.id, id, attended)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(updated)
}

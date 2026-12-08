//! Inventory server functions: stock levels and movements.

use dioxus::prelude::*;

use crate::dto::{InventoryMovementItem, InventoryStockItem};

#[server]
pub async fn inventory_stock(
    low_only: bool,
    limit: Option<i64>,
) -> Result<Vec<InventoryStockItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Inventory, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::inventory::list_stock(
        &mut tx,
        context.institution.id,
        low_only,
        limit.unwrap_or(200),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| InventoryStockItem {
            item_id: row.item_id.to_string(),
            sku: row.sku,
            name: row.name,
            unit: row.unit,
            category: row.category,
            location: row.location,
            quantity: row.quantity,
            reorder_level: row.reorder_level,
            unit_cost_minor: row.unit_cost_minor,
        })
        .collect())
}

#[server]
pub async fn inventory_movements(
    item_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<InventoryMovementItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Inventory, Action::View)).await?;
    let item = item_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid item"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::inventory::list_movements(
        &mut tx,
        context.institution.id,
        item,
        limit.unwrap_or(100),
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| InventoryMovementItem {
            id: row.id.to_string(),
            item_id: row.item_id.to_string(),
            item_name: row.item_name,
            sku: row.sku,
            kind: row.kind,
            quantity: row.quantity,
            reference: row.reference,
            actor: row.actor,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn inventory_item_create(
    sku: String,
    name: String,
    category: Option<String>,
    unit: String,
    reorder_level: i32,
    unit_cost_minor: i64,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Inventory, Action::Create)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::inventory::create_item(
        &mut tx,
        context.institution.id,
        &sku,
        &name,
        category.as_deref(),
        &unit,
        reorder_level,
        unit_cost_minor,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        "inventory_item",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "sku": sku, "name": name })),
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}

/// Records a receipt, issue or adjustment and returns the new stock level.
#[server]
pub async fn inventory_record_movement(
    item_id: String,
    kind: String,
    quantity: i32,
    location: String,
    reference: Option<String>,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Inventory, Action::Update)).await?;
    let item = uuid::Uuid::parse_str(&item_id).map_err(|_| ServerFnError::new("invalid item"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let next = campus_db::inventory::record_movement(
        &mut tx,
        context.institution.id,
        item,
        &kind,
        quantity,
        &location,
        reference.as_deref(),
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "movement",
        "inventory_item",
        Some(&item_id),
        None,
        Some(&serde_json::json!({ "kind": kind, "quantity": quantity, "location": location })),
        None,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(next)
}

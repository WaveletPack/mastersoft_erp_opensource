//! Inventory items, stock levels and movements.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StockRow {
    pub item_id: Uuid,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub category: Option<String>,
    pub location: String,
    pub quantity: i64,
    pub reorder_level: i32,
    pub unit_cost_minor: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MovementRow {
    pub id: Uuid,
    pub item_id: Uuid,
    pub item_name: String,
    pub sku: String,
    pub kind: String,
    pub quantity: i32,
    pub reference: Option<String>,
    pub actor: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn create_item(
    conn: &mut PgConnection,
    tenant: Uuid,
    sku: &str,
    name: &str,
    category: Option<&str>,
    unit: &str,
    reorder_level: i32,
    unit_cost_minor: i64,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if sku.trim().is_empty() || name.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "an item needs a SKU and a name",
        )));
    }
    if reorder_level < 0 || unit_cost_minor < 0 {
        return Err(DbError::Domain(DomainError::validation(
            "reorder level and unit cost cannot be negative",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO inventory_items
           (institution_id, sku, name, category, unit, reorder_level, unit_cost_minor)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(tenant)
    .bind(sku.trim().to_uppercase())
    .bind(name.trim())
    .bind(category.map(str::trim).filter(|v| !v.is_empty()))
    .bind(if unit.trim().is_empty() {
        "unit"
    } else {
        unit.trim()
    })
    .bind(reorder_level)
    .bind(unit_cost_minor)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "inventory item"))?;
    Ok(id)
}

/// Current stock per item and location. `low_only` keeps items at or below
/// their reorder level.
pub async fn list_stock(
    conn: &mut PgConnection,
    tenant: Uuid,
    low_only: bool,
    limit: i64,
) -> DbResult<Vec<StockRow>> {
    Ok(sqlx::query_as::<_, StockRow>(
        "SELECT i.id AS item_id, i.sku, i.name, i.unit, i.category,
                coalesce(s.location, 'main') AS location,
                coalesce(s.quantity, 0)::bigint AS quantity,
                i.reorder_level, i.unit_cost_minor
         FROM inventory_items i
         LEFT JOIN inventory_stock s ON s.item_id = i.id
         WHERE i.institution_id = $1
           AND (NOT $2 OR coalesce(s.quantity, 0) <= i.reorder_level)
         ORDER BY i.name, s.location
         LIMIT $3",
    )
    .bind(tenant)
    .bind(low_only)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await?)
}

pub async fn list_movements(
    conn: &mut PgConnection,
    tenant: Uuid,
    item_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<MovementRow>> {
    Ok(sqlx::query_as::<_, MovementRow>(
        "SELECT m.id, m.item_id, i.name AS item_name, i.sku, m.kind, m.quantity,
                m.reference, u.display_name AS actor, m.created_at
         FROM inventory_movements m
         JOIN inventory_items i ON i.id = m.item_id
         LEFT JOIN users u ON u.id = m.actor_user_id
         WHERE m.institution_id = $1 AND ($2::uuid IS NULL OR m.item_id = $2)
         ORDER BY m.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(item_id)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await?)
}

/// Records a movement and updates the stock level atomically.
///
/// `receipt` adds, `issue` removes and `adjustment` applies a signed delta.
/// Stock can never go negative.
pub async fn record_movement(
    conn: &mut PgConnection,
    tenant: Uuid,
    item_id: Uuid,
    kind: &str,
    quantity: i32,
    location: &str,
    reference: Option<&str>,
    actor: Uuid,
) -> DbResult<i64> {
    use campus_domain::DomainError;
    if quantity == 0 {
        return Err(DbError::Domain(DomainError::validation(
            "the quantity cannot be zero",
        )));
    }
    let delta = match kind {
        "receipt" => {
            if quantity <= 0 {
                return Err(DbError::Domain(DomainError::validation(
                    "a receipt needs a positive quantity",
                )));
            }
            quantity
        }
        "issue" => {
            if quantity <= 0 {
                return Err(DbError::Domain(DomainError::validation(
                    "an issue needs a positive quantity",
                )));
            }
            -quantity
        }
        "adjustment" => quantity,
        _ => {
            return Err(DbError::Domain(DomainError::validation(
                "kind must be receipt, issue or adjustment",
            )));
        }
    };
    let item: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM inventory_items WHERE institution_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(item_id)
    .fetch_optional(&mut *conn)
    .await?;
    if item.is_none() {
        return Err(DbError::Domain(DomainError::not_found("inventory item")));
    }
    let location = if location.trim().is_empty() {
        "main"
    } else {
        location.trim()
    };
    sqlx::query(
        "INSERT INTO inventory_stock (institution_id, item_id, location, quantity)
         VALUES ($1, $2, $3, 0)
         ON CONFLICT (item_id, location) DO NOTHING",
    )
    .bind(tenant)
    .bind(item_id)
    .bind(location)
    .execute(&mut *conn)
    .await?;
    let (current,): (i32,) = sqlx::query_as(
        "SELECT quantity FROM inventory_stock
         WHERE institution_id = $1 AND item_id = $2 AND location = $3
         FOR UPDATE",
    )
    .bind(tenant)
    .bind(item_id)
    .bind(location)
    .fetch_one(&mut *conn)
    .await?;
    let next = current + delta;
    if next < 0 {
        return Err(DbError::Domain(DomainError::validation(format!(
            "insufficient stock: {current} available"
        ))));
    }
    sqlx::query(
        "UPDATE inventory_stock SET quantity = $4, updated_at = now()
         WHERE institution_id = $1 AND item_id = $2 AND location = $3",
    )
    .bind(tenant)
    .bind(item_id)
    .bind(location)
    .bind(next)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO inventory_movements
           (institution_id, item_id, kind, quantity, reference, actor_user_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(tenant)
    .bind(item_id)
    .bind(kind)
    .bind(quantity)
    .bind(reference.map(str::trim).filter(|v| !v.is_empty()))
    .bind(actor)
    .execute(&mut *conn)
    .await?;
    Ok(i64::from(next))
}

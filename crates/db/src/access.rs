//! Roles and permission grants for the RBAC editor.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct RoleRow {
    pub id: Uuid,
    pub name: String,
    pub label: String,
    pub is_system: bool,
    pub permission_count: i64,
}

pub async fn list_roles(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<RoleRow>> {
    sqlx::query_as::<_, RoleRow>(
        "SELECT r.id, r.name, r.label, r.is_system, count(rp.permission)::bigint AS permission_count
         FROM roles r
         LEFT JOIN role_permissions rp ON rp.role_id = r.id
         WHERE r.institution_id = $1
         GROUP BY r.id
         ORDER BY r.label",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn permissions_for_role(
    conn: &mut PgConnection,
    tenant: Uuid,
    role_id: Uuid,
) -> DbResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT permission FROM role_permissions
         WHERE institution_id = $1 AND role_id = $2 ORDER BY permission",
    )
    .bind(tenant)
    .bind(role_id)
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Replaces a role's grants. Caller supplies a transaction.
pub async fn replace_permissions(
    conn: &mut PgConnection,
    tenant: Uuid,
    role_id: Uuid,
    permissions: &[String],
) -> DbResult<u64> {
    sqlx::query("DELETE FROM role_permissions WHERE institution_id = $1 AND role_id = $2")
        .bind(tenant)
        .bind(role_id)
        .execute(&mut *conn)
        .await?;
    let mut inserted = 0u64;
    for permission in permissions {
        let result = sqlx::query(
            "INSERT INTO role_permissions (institution_id, role_id, permission)
             VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        )
        .bind(tenant)
        .bind(role_id)
        .bind(permission)
        .execute(&mut *conn)
        .await?;
        inserted += result.rows_affected();
    }
    Ok(inserted)
}

pub async fn create_role(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    label: &str,
) -> DbResult<Uuid> {
    let normalized: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if normalized.is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("name", "role name is required"),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO roles (institution_id, name, label) VALUES ($1,$2,$3) RETURNING id",
    )
    .bind(tenant)
    .bind(&normalized)
    .bind(label.trim())
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "role"))?;
    Ok(row.0)
}

pub async fn role_user_count(
    conn: &mut PgConnection,
    tenant: Uuid,
    role_id: Uuid,
) -> DbResult<i64> {
    let row: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM user_roles WHERE institution_id = $1 AND role_id = $2",
    )
    .bind(tenant)
    .bind(role_id)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

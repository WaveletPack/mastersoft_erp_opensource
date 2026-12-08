//! User administration: directory, creation, roles and status.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::academic::Lookup;
use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub phone: Option<String>,
    pub status: String,
    pub is_super_admin: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub roles: String,
}

pub async fn list_users(
    conn: &mut PgConnection,
    tenant: Uuid,
    query: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<(Vec<UserRow>, i64)> {
    let search = query.map(crate::like_pattern);
    let rows = sqlx::query_as::<_, UserRow>(
        r#"SELECT u.id, u.email, u.display_name, u.phone, u.status, u.is_super_admin,
                  u.last_login_at, u.created_at,
                  coalesce(string_agg(DISTINCT r.label, ', '), '') AS roles
           FROM users u
           LEFT JOIN user_roles ur ON ur.user_id = u.id
           LEFT JOIN roles r ON r.id = ur.role_id
           WHERE u.institution_id = $1 AND u.deleted_at IS NULL
             AND ($2::text IS NULL OR u.display_name ILIKE $2 ESCAPE '\' OR u.email ILIKE $2 ESCAPE '\')
           GROUP BY u.id
           ORDER BY u.display_name
           LIMIT $3 OFFSET $4"#,
    )
    .bind(tenant)
    .bind(search.as_deref())
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(&mut *conn)
    .await?;
    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT count(*) FROM users u
           WHERE u.institution_id = $1 AND u.deleted_at IS NULL
             AND ($2::text IS NULL OR u.display_name ILIKE $2 ESCAPE '\' OR u.email ILIKE $2 ESCAPE '\')"#,
    )
    .bind(tenant)
    .bind(search.as_deref())
    .fetch_one(conn)
    .await?;
    Ok((rows, total))
}

pub async fn create_user(
    conn: &mut PgConnection,
    tenant: Uuid,
    email: &str,
    display_name: &str,
    password_hash: &str,
    role_id: Option<Uuid>,
) -> DbResult<Uuid> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("email", "invalid email"),
        ));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO users (institution_id, email, display_name, password_hash, must_change_password)
         VALUES ($1,$2,$3,$4,true) RETURNING id",
    )
    .bind(tenant)
    .bind(&email)
    .bind(display_name.trim())
    .bind(password_hash)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "user"))?;
    if let Some(role_id) = role_id {
        sqlx::query(
            "INSERT INTO user_roles (institution_id, user_id, role_id) VALUES ($1,$2,$3)
             ON CONFLICT DO NOTHING",
        )
        .bind(tenant)
        .bind(id)
        .bind(role_id)
        .execute(conn)
        .await?;
    }
    Ok(id)
}

pub async fn set_status(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    status: &str,
) -> DbResult<bool> {
    if !matches!(status, "active" | "disabled" | "invited" | "suspended") {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("status", "invalid user status"),
        ));
    }
    let result = sqlx::query(
        "UPDATE users SET status = $3 WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(status)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn assign_role(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    role_id: Uuid,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO user_roles (institution_id, user_id, role_id) VALUES ($1,$2,$3)
         ON CONFLICT (user_id, role_id) DO NOTHING",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(role_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn set_password(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    password_hash: &str,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE users SET password_hash = $3, must_change_password = true
         WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(password_hash)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn role_options(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT id, label FROM roles WHERE institution_id = $1 ORDER BY label",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

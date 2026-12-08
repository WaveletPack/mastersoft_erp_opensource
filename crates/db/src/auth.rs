//! Authentication, sessions and permission lookup.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

/// Login record for a user. `password_hash` never leaves the server.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserAccount {
    pub id: Uuid,
    pub institution_id: Uuid,
    pub email: String,
    pub display_name: String,
    pub password_hash: String,
    pub is_super_admin: bool,
    pub status: String,
    pub must_change_password: bool,
    pub totp_enabled: bool,
    pub totp_secret_encrypted: Option<Vec<u8>>,
    pub locked_until: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub institution_id: Uuid,
    pub user_id: Uuid,
    pub kind: String,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub impersonated_by: Option<Uuid>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SessionWithUser {
    pub session_id: Uuid,
    pub institution_id: Uuid,
    pub user_id: Uuid,
    pub email: String,
    pub display_name: String,
    pub is_super_admin: bool,
    pub must_change_password: bool,
    pub totp_enabled: bool,
    pub impersonated_by: Option<Uuid>,
}

pub async fn find_user_by_email(
    conn: &mut PgConnection,
    email: &str,
) -> DbResult<Option<UserAccount>> {
    sqlx::query_as::<_, UserAccount>(
        r#"SELECT id, institution_id, email, display_name, password_hash, is_super_admin,
                  status, must_change_password, totp_enabled, totp_secret_encrypted, locked_until
           FROM users
           WHERE lower(email) = lower($1) AND deleted_at IS NULL"#,
    )
    .bind(email)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

pub async fn find_user_by_id(conn: &mut PgConnection, id: Uuid) -> DbResult<Option<UserAccount>> {
    sqlx::query_as::<_, UserAccount>(
        r#"SELECT id, institution_id, email, display_name, password_hash, is_super_admin,
                  status, must_change_password, totp_enabled, totp_secret_encrypted, locked_until
           FROM users
           WHERE id = $1 AND deleted_at IS NULL"#,
    )
    .bind(id)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

pub async fn record_login_attempt(
    conn: &mut PgConnection,
    institution_id: Option<Uuid>,
    email: &str,
    ip: Option<&str>,
    succeeded: bool,
) -> DbResult<()> {
    sqlx::query(
        r#"INSERT INTO login_attempts (institution_id, email, ip, succeeded)
           VALUES ($1, $2, $3::text::inet, $4)"#,
    )
    .bind(institution_id)
    .bind(email)
    .bind(ip)
    .bind(succeeded)
    .execute(conn)
    .await?;
    Ok(())
}

/// Failed attempts for an email or IP within a window, used for rate limiting.
pub async fn recent_failures(
    conn: &mut PgConnection,
    email: &str,
    ip: Option<&str>,
    window_minutes: i64,
) -> DbResult<i64> {
    let row: (i64,) = sqlx::query_as(
        r#"SELECT count(*)::bigint
           FROM login_attempts
           WHERE succeeded = false
             AND attempted_at > now() - make_interval(mins => $3)
             AND (lower(email) = lower($1) OR ($2::text IS NOT NULL AND ip = $2::text::inet))"#,
    )
    .bind(email)
    .bind(ip)
    .bind(window_minutes as i32)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

pub async fn mark_login_success(conn: &mut PgConnection, user_id: Uuid) -> DbResult<()> {
    sqlx::query(
        r#"UPDATE users SET last_login_at = now(), failed_login_count = 0, locked_until = NULL
           WHERE id = $1"#,
    )
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Increments the failure counter and locks the account after `threshold`
/// consecutive failures. Returns whether the account is now locked.
pub async fn register_failed_login(
    conn: &mut PgConnection,
    user_id: Uuid,
    threshold: i32,
) -> DbResult<bool> {
    let row: (bool,) = sqlx::query_as(
        r#"UPDATE users
           SET failed_login_count = failed_login_count + 1,
               locked_until = CASE
                   WHEN failed_login_count + 1 >= $2 THEN now() + interval '15 minutes'
                   ELSE locked_until
               END
           WHERE id = $1
           RETURNING (locked_until IS NOT NULL AND locked_until > now())"#,
    )
    .bind(user_id)
    .bind(threshold)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

pub async fn create_session(
    conn: &mut PgConnection,
    institution_id: Uuid,
    user_id: Uuid,
    token_hash: &[u8],
    kind: &str,
    user_agent: &str,
    ip: Option<&str>,
    impersonated_by: Option<Uuid>,
    expires_at: DateTime<Utc>,
) -> DbResult<Uuid> {
    let row: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO sessions
             (institution_id, user_id, token_hash, kind, user_agent, ip, impersonated_by, expires_at)
           VALUES ($1, $2, $3, $4, $5, $6::text::inet, $7, $8)
           RETURNING id"#,
    )
    .bind(institution_id)
    .bind(user_id)
    .bind(token_hash)
    .bind(kind)
    .bind(user_agent)
    .bind(ip)
    .bind(impersonated_by)
    .bind(expires_at)
    .fetch_one(conn)
    .await?;
    Ok(row.0)
}

/// Resolves an active session by token hash, joined with its user.
pub async fn find_active_session(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> DbResult<Option<SessionWithUser>> {
    sqlx::query_as::<_, SessionWithUser>(
        r#"SELECT s.id AS session_id, s.institution_id, s.user_id, u.email, u.display_name,
                  u.is_super_admin, u.must_change_password, u.totp_enabled, s.impersonated_by
           FROM sessions s
           JOIN users u ON u.id = s.user_id
           WHERE s.token_hash = $1 AND s.revoked_at IS NULL AND s.expires_at > now()
             AND u.deleted_at IS NULL AND u.status = 'active'"#,
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

pub async fn touch_session(conn: &mut PgConnection, session_id: Uuid) -> DbResult<()> {
    sqlx::query("UPDATE sessions SET last_seen_at = now() WHERE id = $1")
        .bind(session_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn revoke_session(
    conn: &mut PgConnection,
    user_id: Uuid,
    session_id: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE sessions SET revoked_at = now() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(session_id)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn revoke_all_sessions(
    conn: &mut PgConnection,
    user_id: Uuid,
    except: Option<Uuid>,
) -> DbResult<u64> {
    let result = sqlx::query(
        r#"UPDATE sessions SET revoked_at = now()
           WHERE user_id = $1 AND revoked_at IS NULL AND ($2::uuid IS NULL OR id <> $2)"#,
    )
    .bind(user_id)
    .bind(except)
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

pub async fn list_sessions(conn: &mut PgConnection, user_id: Uuid) -> DbResult<Vec<SessionRow>> {
    sqlx::query_as::<_, SessionRow>(
        r#"SELECT id, institution_id, user_id, kind, expires_at, revoked_at, impersonated_by
           FROM sessions WHERE user_id = $1 AND revoked_at IS NULL AND expires_at > now()
           ORDER BY last_seen_at DESC"#,
    )
    .bind(user_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Raw permission codes granted to a user through their roles.
pub async fn permission_codes(conn: &mut PgConnection, user_id: Uuid) -> DbResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT DISTINCT rp.permission
           FROM user_roles ur
           JOIN role_permissions rp ON rp.role_id = ur.role_id
           WHERE ur.user_id = $1
           ORDER BY 1"#,
    )
    .bind(user_id)
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn role_names(conn: &mut PgConnection, user_id: Uuid) -> DbResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT DISTINCT r.label
           FROM user_roles ur JOIN roles r ON r.id = ur.role_id
           WHERE ur.user_id = $1 ORDER BY 1"#,
    )
    .bind(user_id)
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn update_password(
    conn: &mut PgConnection,
    user_id: Uuid,
    password_hash: &str,
) -> DbResult<()> {
    let result = sqlx::query(
        "UPDATE users SET password_hash = $2, must_change_password = false WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(password_hash)
    .execute(conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DbError::NotFound);
    }
    Ok(())
}

pub async fn set_totp_secret(
    conn: &mut PgConnection,
    user_id: Uuid,
    encrypted_secret: Option<&[u8]>,
    enabled: bool,
) -> DbResult<()> {
    sqlx::query("UPDATE users SET totp_secret_encrypted = $2, totp_enabled = $3 WHERE id = $1")
        .bind(user_id)
        .bind(encrypted_secret)
        .bind(enabled)
        .execute(conn)
        .await?;
    Ok(())
}

/// Inserts an audit record. `before`/`after` are JSON snapshots.
pub async fn write_audit(
    conn: &mut PgConnection,
    institution_id: Uuid,
    actor_user_id: Option<Uuid>,
    impersonator_id: Option<Uuid>,
    action: &str,
    entity: &str,
    entity_id: Option<&str>,
    before: Option<&Value>,
    after: Option<&Value>,
    ip: Option<&str>,
    user_agent: Option<&str>,
) -> DbResult<()> {
    sqlx::query(
        r#"INSERT INTO audit_log
             (institution_id, actor_user_id, impersonator_id, action, entity, entity_id,
              before, after, ip, user_agent)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::text::inet, $10)"#,
    )
    .bind(institution_id)
    .bind(actor_user_id)
    .bind(impersonator_id)
    .bind(action)
    .bind(entity)
    .bind(entity_id)
    .bind(before)
    .bind(after)
    .bind(ip)
    .bind(user_agent)
    .execute(conn)
    .await?;
    Ok(())
}

/// Cursor-paginated audit log for the administration screen.
#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AuditEntry {
    pub id: i64,
    pub actor_user_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

pub async fn list_audit(
    conn: &mut PgConnection,
    institution_id: Uuid,
    entity: Option<&str>,
    actor: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> DbResult<Vec<AuditEntry>> {
    sqlx::query_as::<_, AuditEntry>(
        r#"SELECT a.id, a.actor_user_id, u.display_name AS actor_name, a.action, a.entity,
                  a.entity_id, a.before, a.after, host(a.ip) AS ip, a.user_agent, a.occurred_at
           FROM audit_log a
           LEFT JOIN users u ON u.id = a.actor_user_id
           WHERE a.institution_id = $1
             AND ($2::text IS NULL OR a.entity = $2)
             AND ($3::uuid IS NULL OR a.actor_user_id = $3)
           ORDER BY a.occurred_at DESC, a.id DESC
           LIMIT $4 OFFSET $5"#,
    )
    .bind(institution_id)
    .bind(entity)
    .bind(actor)
    .bind(limit)
    .bind(offset)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Resolved permission set for a user, ready for RBAC checks.
pub async fn permissions_for_user(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> DbResult<campus_domain::rbac::PermissionSet> {
    let codes = permission_codes(conn, user_id).await?;
    Ok(campus_domain::rbac::PermissionSet::new(
        codes.iter().filter_map(|code| code.parse().ok()),
    ))
}

/// Stores a hashed one-time password-reset token for a user, expiring any
/// earlier unused tokens. The plaintext token is never persisted.
pub async fn store_password_reset_token(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
    token_hash: &[u8],
    expires_at: DateTime<Utc>,
) -> DbResult<Uuid> {
    let user: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM users
         WHERE id = $1 AND institution_id = $2 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(tenant)
    .fetch_optional(&mut *conn)
    .await?;
    if user.is_none() {
        return Err(DbError::NotFound);
    }
    sqlx::query(
        "UPDATE password_reset_tokens SET used_at = now()
         WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO password_reset_tokens (institution_id, user_id, token_hash, expires_at)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Institution owning a live reset token, resolved without tenant context
/// (the table is deliberately exempt from RLS for this lookup).
pub async fn password_reset_institution(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> DbResult<Option<Uuid>> {
    Ok(sqlx::query_as::<_, (Uuid,)>(
        "SELECT institution_id FROM password_reset_tokens
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await?
    .map(|(id,)| id))
}

/// Marks a live token used and returns its user. Must run in a tenant
/// transaction for the owning institution.
pub async fn consume_password_reset_token(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> DbResult<Option<Uuid>> {
    Ok(sqlx::query_as::<_, (Uuid,)>(
        "UPDATE password_reset_tokens SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await?
    .map(|(id,)| id))
}

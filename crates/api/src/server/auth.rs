//! Authentication: password hashing, sessions, cookie/bearer transport, RBAC
//! guards and impersonation.

use axum::http::{HeaderMap, HeaderValue, header};
use chrono::{Duration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use campus_db::academic::{self, InstitutionRow};
use campus_db::auth as auth_db;
use campus_db::auth::{SessionWithUser, UserAccount};
use campus_domain::rbac::{Permission, PermissionSet};

use crate::dto::SessionUser;
use crate::error::ApiError;
use crate::server::config::Config;
use crate::server::{crypto, state, totp};

pub const SESSION_COOKIE: &str = "campus_session";
pub const CSRF_HEADER: &str = "x-campus-csrf";

/// Authenticated request identity.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub session_id: Uuid,
    pub user: UserAccount,
    pub institution: InstitutionRow,
    pub permissions: PermissionSet,
    pub roles: Vec<String>,
    pub impersonated_by: Option<Uuid>,
}

impl AuthContext {
    /// Fails unless the user has the permission. Super admins bypass checks.
    pub fn require(&self, permission: Permission) -> Result<(), ApiError> {
        if self.user.is_super_admin || self.permissions.contains(permission) {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }

    pub fn to_session_user(&self, token: Option<String>) -> SessionUser {
        SessionUser {
            user_id: self.user.id.to_string(),
            institution_id: self.institution.id.to_string(),
            institution_name: self.institution.name.clone(),
            institution_slug: self.institution.slug.clone(),
            email: self.user.email.clone(),
            display_name: self.user.display_name.clone(),
            roles: self.roles.clone(),
            permissions: if self.user.is_super_admin {
                // Super admins see every module; the UI checks this list.
                vec!["*".into()]
            } else {
                self.permissions.iter().map(ToString::to_string).collect()
            },
            is_super_admin: self.user.is_super_admin,
            must_change_password: self.user.must_change_password,
            totp_enabled: self.user.totp_enabled,
            session_token: token,
            impersonating: self.impersonated_by.map(|id| id.to_string()),
        }
    }
}

/// Extracts request headers inside a server function.
pub async fn request_headers() -> Result<HeaderMap, ApiError> {
    use dioxus::fullstack::FullstackContext;
    FullstackContext::extract::<HeaderMap, _>()
        .await
        .map_err(|e| ApiError::Internal(format!("request context unavailable: {e}")))
}

pub fn client_ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        })
}

pub fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .chars()
        .take(512)
        .collect()
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|pair| {
        let (key, value) = pair.trim().split_once('=')?;
        (key == name).then(|| value.to_string())
    })
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|v| v.len() >= 20)
        .map(str::to_string)
}

/// Token plus whether it came from a cookie (browser) or Authorization header
/// (native/API).
pub fn session_token(headers: &HeaderMap) -> Option<(String, bool)> {
    bearer_token(headers)
        .map(|token| (token, false))
        .or_else(|| cookie_value(headers, SESSION_COOKIE).map(|token| (token, true)))
}

pub fn wants_native_client(headers: &HeaderMap) -> bool {
    headers
        .get("x-client-platform")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("native"))
        .unwrap_or(false)
}

fn new_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    use argon2::password_hash::{SaltString, rand_core::OsRng};
    use argon2::{Argon2, PasswordHasher};
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| ApiError::Internal(format!("password hashing failed: {e}")))
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    use argon2::password_hash::PasswordHash;
    use argon2::{Argon2, PasswordVerifier};
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// Rejects cross-site cookie-authenticated requests. Native bearer clients
/// have no Origin header and are unaffected.
pub fn check_origin(headers: &HeaderMap, config: &Config) -> Result<(), ApiError> {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return Ok(());
    };
    if config.allowed_origin.as_deref() == Some(origin) {
        return Ok(());
    }
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let origin_host = origin.split_once("://").map(|(_, rest)| rest).unwrap_or("");
    if !host.is_empty() && origin_host.eq_ignore_ascii_case(host) {
        return Ok(());
    }
    // A dev proxy can forward to an internal port, so compare hostnames too.
    // Cookies are scoped by host, not port, so the port is not a CSRF
    // boundary: the hostname is.
    let origin_name = hostname(origin_host);
    let host_name = hostname(host);
    if !host_name.is_empty() && origin_name.eq_ignore_ascii_case(host_name) {
        return Ok(());
    }
    Err(ApiError::Forbidden)
}

/// `example.com:8080` -> `example.com`; `[::1]:8080` -> `[::1]`.
fn hostname(host: &str) -> &str {
    if let Some(rest) = host.strip_prefix('[')
        && let Some((address, _)) = rest.split_once(']')
    {
        return &host[..address.len() + 2];
    }
    host.split(':').next().unwrap_or("")
}

pub fn set_session_cookie(token: &str, max_age_seconds: i64, secure: bool) {
    let mut value = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_seconds}"
    );
    if secure {
        value.push_str("; Secure");
    }
    if let Some(context) = dioxus::fullstack::FullstackContext::current()
        && let Ok(header_value) = HeaderValue::from_str(&value)
    {
        context.add_response_header(header::SET_COOKIE, header_value);
    }
}

pub fn clear_session_cookie(secure: bool) {
    let mut value = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    if secure {
        value.push_str("; Secure");
    }
    if let Some(context) = dioxus::fullstack::FullstackContext::current()
        && let Ok(header_value) = HeaderValue::from_str(&value)
    {
        context.add_response_header(header::SET_COOKIE, header_value);
    }
}

fn cookie_ttl(remember: bool, config: &Config) -> i64 {
    if remember {
        config.remember_days * 24 * 3600
    } else {
        config.session_hours * 3600
    }
}

/// Verifies a TOTP code against the user's encrypted secret.
pub fn verify_totp(config: &Config, encrypted_secret: &[u8], code: &str) -> bool {
    let Ok(secret) = crypto::decrypt(&config.encryption_key, encrypted_secret) else {
        return false;
    };
    let Ok(secret) = String::from_utf8(secret) else {
        return false;
    };
    totp::verify(&secret, code, Utc::now().timestamp() as u64)
}

/// Full login flow. Returns the session user and, for native clients, the
/// bearer token. Web clients receive an httpOnly cookie instead.
pub async fn login(
    email: &str,
    password: &str,
    totp_code: Option<&str>,
) -> Result<SessionUser, ApiError> {
    let app = state().await?;
    let headers = request_headers().await?;
    check_origin(&headers, &app.config)?;
    let ip = client_ip(&headers);
    let agent = user_agent(&headers);
    let native = wants_native_client(&headers);

    let email = email.trim().to_lowercase();
    if email.is_empty() || password.is_empty() {
        return Err(ApiError::validation(
            "email",
            "email and password are required",
        ));
    }

    let mut conn = app.db.pool().acquire().await?;
    let failures = auth_db::recent_failures(
        &mut conn,
        &email,
        ip.as_deref(),
        app.config.login_window_minutes,
    )
    .await?;
    if failures >= app.config.max_login_attempts {
        return Err(ApiError::RateLimited);
    }

    let user = auth_db::find_user_by_email(&mut conn, &email).await?;
    let Some(user) = user else {
        auth_db::record_login_attempt(&mut conn, None, &email, ip.as_deref(), false).await?;
        return Err(ApiError::Conflict("Invalid email or password".into()));
    };
    if user.status != "active" {
        return Err(ApiError::Forbidden);
    }
    if let Some(locked) = user.locked_until
        && locked > Utc::now()
    {
        return Err(ApiError::RateLimited);
    }
    if !verify_password(&user.password_hash, password) {
        auth_db::record_login_attempt(
            &mut conn,
            Some(user.institution_id),
            &email,
            ip.as_deref(),
            false,
        )
        .await?;
        let locked = auth_db::register_failed_login(
            &mut conn,
            user.id,
            i32::try_from(app.config.max_login_attempts).unwrap_or(8),
        )
        .await?;
        return Err(if locked {
            ApiError::RateLimited
        } else {
            ApiError::Conflict("Invalid email or password".into())
        });
    }
    if user.totp_enabled {
        let code = totp_code
            .filter(|c| !c.trim().is_empty())
            .ok_or_else(|| ApiError::validation("totp_code", "two-factor code required"))?;
        let secret = user
            .totp_secret_encrypted
            .as_deref()
            .ok_or(ApiError::Internal("TOTP enabled without secret".into()))?;
        if !verify_totp(&app.config, secret, code) {
            return Err(ApiError::Conflict("Invalid two-factor code".into()));
        }
    }

    auth_db::record_login_attempt(
        &mut conn,
        Some(user.institution_id),
        &email,
        ip.as_deref(),
        true,
    )
    .await?;
    auth_db::mark_login_success(&mut conn, user.id).await?;

    let token = new_session_token();
    let token_hash = hash_token(&token);
    let ttl = cookie_ttl(true, &app.config);
    let expires_at = Utc::now() + Duration::seconds(ttl);
    let session_id = auth_db::create_session(
        &mut conn,
        user.institution_id,
        user.id,
        &token_hash,
        if native { "native" } else { "web" },
        &agent,
        ip.as_deref(),
        None,
        expires_at,
    )
    .await?;

    let institution = academic::get_institution(&mut conn, user.institution_id)
        .await?
        .ok_or(ApiError::Internal("institution missing for user".into()))?;
    let permissions = effective_permissions(&mut conn, &user).await?;
    let roles = auth_db::role_names(&mut conn, user.id).await?;
    let context = AuthContext {
        session_id,
        user,
        institution,
        permissions,
        roles,
        impersonated_by: None,
    };
    if !native {
        set_session_cookie(&token, ttl, app.config.cookie_secure);
        Ok(context.to_session_user(None))
    } else {
        Ok(context.to_session_user(Some(token)))
    }
}

async fn effective_permissions(
    conn: &mut PgConnection,
    user: &UserAccount,
) -> Result<PermissionSet, ApiError> {
    if user.is_super_admin {
        return Ok(PermissionSet::all());
    }
    Ok(campus_domain::rbac::PermissionSet::new(
        auth_db::permission_codes(conn, user.id)
            .await?
            .iter()
            .filter_map(|code| code.parse().ok()),
    ))
}

async fn context_from_session(
    conn: &mut PgConnection,
    session: SessionWithUser,
) -> Result<AuthContext, ApiError> {
    let user = auth_db::find_user_by_id(conn, session.user_id)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    let institution = academic::get_institution(conn, session.institution_id)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    let permissions = effective_permissions(conn, &user).await?;
    let roles = auth_db::role_names(conn, user.id).await?;
    Ok(AuthContext {
        session_id: session.session_id,
        user,
        institution,
        permissions,
        roles,
        impersonated_by: session.impersonated_by,
    })
}

/// Resolves the current request's identity, if any.
pub async fn current() -> Result<Option<AuthContext>, ApiError> {
    let app = state().await?;
    let headers = request_headers().await?;
    let Some((token, from_cookie)) = session_token(&headers) else {
        return Ok(None);
    };
    if from_cookie {
        check_origin(&headers, &app.config)?;
    }
    let hash = hash_token(&token);
    let mut conn = app.db.pool().acquire().await?;
    let Some(session) = auth_db::find_active_session(&mut conn, &hash).await? else {
        return Ok(None);
    };
    auth_db::touch_session(&mut conn, session.session_id).await?;
    context_from_session(&mut conn, session).await.map(Some)
}

/// Requires an authenticated session holding `permission`.
pub async fn require(permission: Permission) -> Result<AuthContext, ApiError> {
    let context = current().await?.ok_or(ApiError::Unauthorized)?;
    context.require(permission)?;
    Ok(context)
}

/// Requires authentication without a specific permission.
pub async fn require_user() -> Result<AuthContext, ApiError> {
    current().await?.ok_or(ApiError::Unauthorized)
}

pub async fn logout() -> Result<(), ApiError> {
    let app = state().await?;
    let headers = request_headers().await?;
    if let Some((token, _)) = session_token(&headers) {
        let hash = hash_token(&token);
        let mut conn = app.db.pool().acquire().await?;
        if let Some(session) = auth_db::find_active_session(&mut conn, &hash).await? {
            auth_db::revoke_session(&mut conn, session.user_id, session.session_id).await?;
        }
    }
    clear_session_cookie(app.config.cookie_secure);
    Ok(())
}

/// Returns active sessions for the current user.
pub async fn sessions() -> Result<Vec<SessionWithUser>, ApiError> {
    let app = state().await?;
    let current = require_user().await?;
    let mut conn = app.db.pool().acquire().await?;
    let rows = sqlx::query_as::<_, SessionWithUser>(
        "SELECT s.id AS session_id, s.institution_id, s.user_id, u.email, u.display_name,
                u.is_super_admin, u.must_change_password, u.totp_enabled, s.impersonated_by
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.user_id = $1 AND s.revoked_at IS NULL AND s.expires_at > now()
         ORDER BY s.last_seen_at DESC",
    )
    .bind(current.user.id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

pub async fn revoke_session(session_id: Uuid) -> Result<bool, ApiError> {
    let app = state().await?;
    let current = require_user().await?;
    let mut conn = app.db.pool().acquire().await?;
    Ok(auth_db::revoke_session(&mut conn, current.user.id, session_id).await?)
}

pub async fn revoke_other_sessions() -> Result<u64, ApiError> {
    let app = state().await?;
    let current = require_user().await?;
    let mut conn = app.db.pool().acquire().await?;
    Ok(auth_db::revoke_all_sessions(&mut conn, current.user.id, Some(current.session_id)).await?)
}

pub async fn change_password(old_password: &str, new_password: &str) -> Result<(), ApiError> {
    if new_password.chars().count() < 10 {
        return Err(ApiError::validation(
            "new_password",
            "use at least 10 characters",
        ));
    }
    let app = state().await?;
    let current = require_user().await?;
    if !verify_password(&current.user.password_hash, old_password) {
        return Err(ApiError::validation(
            "old_password",
            "incorrect current password",
        ));
    }
    let new_hash = hash_password(new_password)?;
    let mut conn = app.db.pool().acquire().await?;
    auth_db::update_password(&mut conn, current.user.id, &new_hash).await?;
    auth_db::revoke_all_sessions(&mut conn, current.user.id, Some(current.session_id)).await?;
    Ok(())
}

/// Generates a TOTP secret for the current user, stores it encrypted but not
/// yet enabled, and returns (secret, otpauth URI) for the authenticator app.
pub async fn totp_setup() -> Result<(String, String), ApiError> {
    let app = state().await?;
    let current = require_user().await?;
    let secret = totp::generate_secret();
    let encrypted = crypto::encrypt(&app.config.encryption_key, secret.as_bytes())?;
    let mut conn = app.db.pool().acquire().await?;
    auth_db::set_totp_secret(&mut conn, current.user.id, Some(&encrypted), false).await?;
    let uri = totp::provisioning_uri(&secret, "CampusRS", &current.user.email);
    Ok((secret, uri))
}

/// Enables TOTP after verifying a code from the authenticator app.
pub async fn totp_enable(code: &str) -> Result<bool, ApiError> {
    let app = state().await?;
    let current = require_user().await?;
    let encrypted = current
        .user
        .totp_secret_encrypted
        .as_deref()
        .ok_or_else(|| ApiError::validation("totp", "start setup first"))?;
    let secret = crypto::decrypt(&app.config.encryption_key, encrypted)?;
    let secret =
        String::from_utf8(secret).map_err(|_| ApiError::Internal("invalid TOTP secret".into()))?;
    if !totp::verify(&secret, code, chrono::Utc::now().timestamp() as u64) {
        return Err(ApiError::validation("code", "invalid code"));
    }
    let mut conn = app.db.pool().acquire().await?;
    auth_db::set_totp_secret(&mut conn, current.user.id, Some(encrypted), true).await?;
    Ok(true)
}

/// Disables TOTP after re-verifying the account password.
pub async fn totp_disable(password: &str) -> Result<(), ApiError> {
    let app = state().await?;
    let current = require_user().await?;
    if !verify_password(&current.user.password_hash, password) {
        return Err(ApiError::validation("password", "incorrect password"));
    }
    let mut conn = app.db.pool().acquire().await?;
    auth_db::set_totp_secret(&mut conn, current.user.id, None, false).await?;
    Ok(())
}

/// Hashes a reset token for storage and lookup.
fn hash_reset_token(token: &str) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    Sha256::digest(token.as_bytes()).to_vec()
}

fn new_reset_token() -> String {
    use base64::Engine;
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Admin action: issues a one-time password-reset token for a user. The
/// administrator shares the link; there is no email transport configured.
pub async fn password_reset_link(user_id: &str) -> Result<String, ApiError> {
    use campus_domain::rbac::{Action, Module, Permission};
    let app = state().await?;
    let context = require(Permission::new(Module::Users, Action::Update)).await?;
    let id = Uuid::parse_str(user_id).map_err(|_| ApiError::validation("user_id", "invalid id"))?;
    let token = new_reset_token();
    let hash = hash_reset_token(&token);
    let mut tx = app.db.begin_tenant(context.institution.id).await?;
    auth_db::store_password_reset_token(
        &mut tx,
        context.institution.id,
        id,
        &hash,
        chrono::Utc::now() + chrono::Duration::minutes(60),
    )
    .await?;
    auth_db::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "issue",
        "password_reset",
        Some(&id.to_string()),
        None,
        None,
        None,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(token)
}

/// Public: redeems a reset token and sets a new password. All sessions of the
/// user are revoked.
pub async fn password_reset_confirm(token: &str, new_password: &str) -> Result<(), ApiError> {
    if new_password.chars().count() < 10 {
        return Err(ApiError::validation(
            "new_password",
            "use at least 10 characters",
        ));
    }
    if token.trim().is_empty() {
        return Err(ApiError::validation(
            "token",
            "the reset link is missing its token",
        ));
    }
    let app = state().await?;
    let hash = hash_reset_token(token.trim());
    let mut conn = app.db.pool().acquire().await?;
    let institution = auth_db::password_reset_institution(&mut conn, &hash)
        .await?
        .ok_or_else(|| ApiError::validation("token", "invalid or expired reset link"))?;
    drop(conn);
    let new_hash = hash_password(new_password)?;
    let mut tx = app.db.begin_tenant(institution).await?;
    let user = auth_db::consume_password_reset_token(&mut tx, &hash)
        .await?
        .ok_or_else(|| ApiError::validation("token", "invalid or expired reset link"))?;
    auth_db::update_password(&mut tx, user, &new_hash).await?;
    auth_db::revoke_all_sessions(&mut tx, user, None).await?;
    auth_db::write_audit(
        &mut tx,
        institution,
        Some(user),
        None,
        "reset",
        "password",
        Some(&user.to_string()),
        None,
        None,
        None,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Starts impersonating another user of the institution.
///
/// The new session records the administrator, every action taken during it
/// carries `impersonated_by`, and both the start and the stop are audited.
pub async fn impersonate_user(user_id: &str) -> Result<SessionUser, ApiError> {
    use campus_domain::rbac::{Action, Module, Permission};
    let app = state().await?;
    let headers = request_headers().await?;
    check_origin(&headers, &app.config)?;
    let ip = client_ip(&headers);
    let agent = user_agent(&headers);
    let native = wants_native_client(&headers);
    let current = require(Permission::new(Module::Users, Action::Update)).await?;
    if current.impersonated_by.is_some() {
        return Err(ApiError::Conflict(
            "stop the current impersonation first".into(),
        ));
    }
    let target_id =
        Uuid::parse_str(user_id).map_err(|_| ApiError::validation("user_id", "invalid id"))?;
    if target_id == current.user.id {
        return Err(ApiError::validation(
            "user_id",
            "you are already signed in as this user",
        ));
    }
    let mut conn = app.db.pool().acquire().await?;
    let target = auth_db::find_user_by_id(&mut conn, target_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if target.institution_id != current.institution.id {
        return Err(ApiError::NotFound);
    }
    if target.status != "active" {
        return Err(ApiError::Forbidden);
    }
    if target.is_super_admin && !current.user.is_super_admin {
        return Err(ApiError::Forbidden);
    }

    let token = new_session_token();
    let token_hash = hash_token(&token);
    let ttl = cookie_ttl(true, &app.config);
    let expires_at = Utc::now() + Duration::seconds(ttl);
    let session_id = auth_db::create_session(
        &mut conn,
        target.institution_id,
        target.id,
        &token_hash,
        if native { "native" } else { "web" },
        &agent,
        ip.as_deref(),
        Some(current.user.id),
        expires_at,
    )
    .await?;
    auth_db::write_audit(
        &mut conn,
        target.institution_id,
        Some(current.user.id),
        None,
        "impersonate",
        "user",
        Some(&target.id.to_string()),
        None,
        Some(&serde_json::json!({ "session_id": session_id })),
        ip.as_deref(),
        Some(&agent),
    )
    .await?;
    let institution = academic::get_institution(&mut conn, target.institution_id)
        .await?
        .ok_or(ApiError::Internal("institution missing for user".into()))?;
    let permissions = effective_permissions(&mut conn, &target).await?;
    let roles = auth_db::role_names(&mut conn, target.id).await?;
    let context = AuthContext {
        session_id,
        user: target,
        institution,
        permissions,
        roles,
        impersonated_by: Some(current.user.id),
    };
    if !native {
        set_session_cookie(&token, ttl, app.config.cookie_secure);
        Ok(context.to_session_user(None))
    } else {
        Ok(context.to_session_user(Some(token)))
    }
}

/// Ends an impersonation by issuing a fresh session for the administrator and
/// revoking the impersonated one.
pub async fn stop_impersonation() -> Result<SessionUser, ApiError> {
    let app = state().await?;
    let headers = request_headers().await?;
    check_origin(&headers, &app.config)?;
    let ip = client_ip(&headers);
    let agent = user_agent(&headers);
    let native = wants_native_client(&headers);
    let current = require_user().await?;
    let admin_id = current
        .impersonated_by
        .ok_or_else(|| ApiError::Conflict("this session is not impersonating anyone".into()))?;
    let mut conn = app.db.pool().acquire().await?;
    let admin = auth_db::find_user_by_id(&mut conn, admin_id)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    if admin.status != "active" {
        return Err(ApiError::Forbidden);
    }

    let token = new_session_token();
    let token_hash = hash_token(&token);
    let ttl = cookie_ttl(true, &app.config);
    let expires_at = Utc::now() + Duration::seconds(ttl);
    let session_id = auth_db::create_session(
        &mut conn,
        admin.institution_id,
        admin.id,
        &token_hash,
        if native { "native" } else { "web" },
        &agent,
        ip.as_deref(),
        None,
        expires_at,
    )
    .await?;
    auth_db::revoke_session(&mut conn, current.user.id, current.session_id).await?;
    auth_db::write_audit(
        &mut conn,
        admin.institution_id,
        Some(admin.id),
        None,
        "stop_impersonation",
        "user",
        Some(&current.user.id.to_string()),
        None,
        Some(&serde_json::json!({ "session_id": session_id })),
        ip.as_deref(),
        Some(&agent),
    )
    .await?;
    let institution = academic::get_institution(&mut conn, admin.institution_id)
        .await?
        .ok_or(ApiError::Internal("institution missing for user".into()))?;
    let permissions = effective_permissions(&mut conn, &admin).await?;
    let roles = auth_db::role_names(&mut conn, admin.id).await?;
    let context = AuthContext {
        session_id,
        user: admin,
        institution,
        permissions,
        roles,
        impersonated_by: None,
    };
    if !native {
        set_session_cookie(&token, ttl, app.config.cookie_secure);
        Ok(context.to_session_user(None))
    } else {
        Ok(context.to_session_user(Some(token)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(host: &str, origin: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_str(host).unwrap());
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, HeaderValue::from_str(origin).unwrap());
        }
        headers
    }

    #[test]
    fn origin_must_match_the_host() {
        let config = Config::default();
        // No Origin (native clients, curl) is allowed.
        assert!(check_origin(&headers("app.example", None), &config).is_ok());
        // Exact match.
        assert!(
            check_origin(&headers("app.example:8090", Some("http://app.example:8090")), &config)
                .is_ok()
        );
        // Same host, different port (dev proxy forwarding to an internal port).
        assert!(
            check_origin(&headers("127.0.0.1:45678", Some("http://127.0.0.1:8090")), &config)
                .is_ok()
        );
        // Different host is rejected.
        assert!(
            check_origin(&headers("app.example", Some("http://evil.example")), &config).is_err()
        );
    }

    #[test]
    fn hostname_strips_ports() {
        assert_eq!(hostname("example.com:8080"), "example.com");
        assert_eq!(hostname("example.com"), "example.com");
        assert_eq!(hostname("[::1]:8080"), "[::1]");
    }
}

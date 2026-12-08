//! Server functions for authentication and account security.

use dioxus::prelude::*;

use crate::dto::{LoginRequest, SessionListEntry, SessionUser};

/// Signs in with email, password and (when enabled) a TOTP code.
#[server]
pub async fn login(request: LoginRequest) -> Result<SessionUser, ServerFnError> {
    crate::server::auth::login(
        &request.email,
        &request.password,
        request.totp_code.as_deref(),
    )
    .await
    .map_err(Into::into)
}

/// Returns the current session, or `None` when signed out.
#[server]
pub async fn current_user() -> Result<Option<SessionUser>, ServerFnError> {
    let context = crate::server::auth::current().await?;
    Ok(context.map(|c| c.to_session_user(None)))
}

#[server]
pub async fn logout() -> Result<(), ServerFnError> {
    crate::server::auth::logout().await.map_err(Into::into)
}

#[server]
pub async fn my_sessions() -> Result<Vec<SessionListEntry>, ServerFnError> {
    let sessions = crate::server::auth::sessions().await?;
    Ok(sessions
        .into_iter()
        .map(|s| SessionListEntry {
            id: s.session_id.to_string(),
            kind: "web".to_string(),
            user_agent: None,
            ip: None,
            last_seen_at: String::new(),
            expires_at: String::new(),
            impersonated: s.impersonated_by.is_some(),
        })
        .collect())
}

#[server]
pub async fn revoke_session(session_id: String) -> Result<bool, ServerFnError> {
    let id =
        uuid::Uuid::parse_str(&session_id).map_err(|_| ServerFnError::new("invalid session id"))?;
    crate::server::auth::revoke_session(id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn revoke_other_sessions() -> Result<i64, ServerFnError> {
    let count = crate::server::auth::revoke_other_sessions().await?;
    Ok(i64::try_from(count).unwrap_or(i64::MAX))
}

#[server]
pub async fn change_password(
    old_password: String,
    new_password: String,
) -> Result<(), ServerFnError> {
    crate::server::auth::change_password(&old_password, &new_password)
        .await
        .map_err(Into::into)
}

/// Starts TOTP setup for the current user. Returns (secret, otpauth URI).
#[server]
pub async fn totp_setup() -> Result<(String, String), ServerFnError> {
    crate::server::auth::totp_setup().await.map_err(Into::into)
}

/// Enables TOTP after the user enters a valid code.
#[server]
pub async fn totp_enable(code: String) -> Result<bool, ServerFnError> {
    crate::server::auth::totp_enable(&code)
        .await
        .map_err(Into::into)
}

/// Disables TOTP after the user confirms their password.
#[server]
pub async fn totp_disable(password: String) -> Result<(), ServerFnError> {
    crate::server::auth::totp_disable(&password)
        .await
        .map_err(Into::into)
}

/// Admin: issues a one-time password-reset token for a user.
#[server]
pub async fn password_reset_link(user_id: String) -> Result<String, ServerFnError> {
    crate::server::auth::password_reset_link(&user_id)
        .await
        .map_err(Into::into)
}

/// Public: redeems a reset token and sets a new password.
#[server]
pub async fn password_reset_confirm(
    token: String,
    new_password: String,
) -> Result<(), ServerFnError> {
    crate::server::auth::password_reset_confirm(&token, &new_password)
        .await
        .map_err(Into::into)
}

/// Admin: starts viewing the app as another user (audited).
#[server]
pub async fn impersonate_user(user_id: String) -> Result<SessionUser, ServerFnError> {
    crate::server::auth::impersonate_user(&user_id)
        .await
        .map_err(Into::into)
}

/// Ends an impersonation and returns a fresh session for the administrator.
#[server]
pub async fn stop_impersonation() -> Result<SessionUser, ServerFnError> {
    crate::server::auth::stop_impersonation()
        .await
        .map_err(Into::into)
}

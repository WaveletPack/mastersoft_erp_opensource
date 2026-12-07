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

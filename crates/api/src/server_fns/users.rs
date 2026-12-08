//! User administration server functions.

use dioxus::prelude::*;

use crate::dto::{CreateUserInput, ListResponse, LookupOption, UserListItem};

#[server]
pub async fn users_list(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<UserListItem>, ServerFnError> {
    crate::server::users::list(query, limit, offset)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn user_create(input: CreateUserInput) -> Result<String, ServerFnError> {
    crate::server::users::create(input)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn user_set_status(user_id: String, status: String) -> Result<bool, ServerFnError> {
    crate::server::users::set_status(&user_id, &status)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn user_assign_role(user_id: String, role_id: String) -> Result<(), ServerFnError> {
    crate::server::users::assign_role(&user_id, &role_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn user_reset_password(
    user_id: String,
    new_password: String,
) -> Result<bool, ServerFnError> {
    crate::server::users::reset_password(&user_id, &new_password)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn user_role_options() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::users::roles().await.map_err(Into::into)
}

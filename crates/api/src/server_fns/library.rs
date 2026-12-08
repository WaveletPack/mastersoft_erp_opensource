//! Library server functions.

use dioxus::prelude::*;

use crate::dto::{
    LibraryBookItem, LibraryCopyItem, LibraryLoanItem, LibraryReturn, ListResponse, LookupOption,
};

#[server]
pub async fn library_books(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<LibraryBookItem>, ServerFnError> {
    crate::server::library::books(query, limit, offset)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn library_copies(
    book_id: Option<String>,
) -> Result<Vec<LibraryCopyItem>, ServerFnError> {
    crate::server::library::copies(book_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn library_loans(
    status: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<LibraryLoanItem>, ServerFnError> {
    crate::server::library::loans(status, limit)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn library_members() -> Result<Vec<LookupOption>, ServerFnError> {
    crate::server::library::members().await.map_err(Into::into)
}

#[server]
pub async fn library_issue(book_id: String, member_id: String) -> Result<String, ServerFnError> {
    crate::server::library::issue(book_id, member_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn library_return(loan_id: String) -> Result<LibraryReturn, ServerFnError> {
    crate::server::library::return_loan(loan_id)
        .await
        .map_err(Into::into)
}

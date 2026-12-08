//! Library server functions.

use dioxus::prelude::*;

use crate::dto::{
    LibraryBookItem, LibraryCopyItem, LibraryLoanItem, LibraryReturn, ListResponse, LookupOption,
    OpacBookItem,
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

/// Public catalogue search. No account is needed: the institution is
/// resolved from its public code, and only catalogue metadata is returned.
#[server]
pub async fn public_opac_search(
    institution_code: String,
    query: Option<String>,
) -> Result<Vec<OpacBookItem>, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (institution_id, mut tx) =
            crate::server_fns::admissions::public_tenant(&institution_code).await?;
        let (rows, _) =
            campus_db::library::list_books(&mut tx, institution_id, query.as_deref(), 50, 0)
                .await
                .map_err(crate::server_fns::api_err)?;
        tx.commit().await.map_err(crate::server_fns::api_err)?;
        Ok(rows
            .into_iter()
            .map(|row| OpacBookItem {
                id: row.id.to_string(),
                title: row.title,
                author: row.author,
                isbn: row.isbn,
                category: row.category,
                copies_total: row.copies_total,
                copies_available: row.copies_available,
            })
            .collect())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (institution_code, query);
        Err(ServerFnError::new(
            "the catalogue is searched on the server",
        ))
    }
}

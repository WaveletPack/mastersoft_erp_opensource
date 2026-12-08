//! Library circulation service.

use uuid::Uuid;

use campus_db::library as repo;
use campus_domain::library::LoanRules;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    LibraryBookItem, LibraryCopyItem, LibraryLoanItem, LibraryReturn, ListResponse, LookupOption,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

pub async fn books(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> ApiResult<ListResponse<LibraryBookItem>> {
    let mut scope = request::scope(Permission::view(Module::Library)).await?;
    let (rows, total) = repo::list_books(
        &mut scope.tx,
        scope.ctx.institution.id,
        query.as_deref(),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await?;
    scope.commit().await?;
    Ok(ListResponse::new(
        rows.into_iter()
            .map(|b| LibraryBookItem {
                id: b.id.to_string(),
                title: b.title,
                author: b.author,
                isbn: b.isbn,
                category: b.category,
                copies_total: b.copies_total,
                copies_available: b.copies_available,
            })
            .collect(),
        None,
        Some(total),
    ))
}

pub async fn copies(book_id: Option<String>) -> ApiResult<Vec<LibraryCopyItem>> {
    let mut scope = request::scope(Permission::view(Module::Library)).await?;
    let book = book_id
        .as_deref()
        .map(|v| parse_id(v, "book_id"))
        .transpose()?;
    let rows = repo::list_copies(&mut scope.tx, scope.ctx.institution.id, book, false, 200).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|c| LibraryCopyItem {
            id: c.id.to_string(),
            barcode: c.barcode,
            accession_no: c.accession_no,
            status: c.status,
            book_title: c.book_title,
        })
        .collect())
}

pub async fn loans(status: Option<String>, limit: Option<i64>) -> ApiResult<Vec<LibraryLoanItem>> {
    let mut scope = request::scope(Permission::view(Module::Library)).await?;
    let rows = repo::list_loans(
        &mut scope.tx,
        scope.ctx.institution.id,
        status.as_deref(),
        limit.unwrap_or(100),
    )
    .await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|l| LibraryLoanItem {
            id: l.id.to_string(),
            copy_id: l.copy_id.to_string(),
            barcode: l.barcode,
            book_title: l.book_title,
            member_name: l.member_name,
            card_no: l.card_no,
            issued_on: l.issued_on,
            due_on: l.due_on,
            returned_on: l.returned_on,
            fine_minor: l.fine_minor,
            status: l.status,
        })
        .collect())
}

pub async fn members() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Library)).await?;
    let rows = repo::member_options(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|m| LookupOption {
            id: m.id.to_string(),
            label: m.label,
        })
        .collect())
}

/// Issues the first available copy of a book to a member.
pub async fn issue(book_id: String, member_id: String) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Library, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let book = parse_id(&book_id, "book_id")?;
    let member = parse_id(&member_id, "member_id")?;
    let copies = repo::list_copies(&mut scope.tx, tenant, Some(book), true, 1).await?;
    let copy = copies
        .first()
        .ok_or_else(|| ApiError::Conflict("no available copy for this book".into()))?;
    let rules = LoanRules::default();
    let due = rules.due_date(chrono::Utc::now().date_naive());
    let loan = repo::issue_loan(
        &mut scope.tx,
        tenant,
        copy.id,
        member,
        due,
        Some(scope.ctx.user.id),
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "issue",
        "library_loan",
        Some(&loan.to_string()),
        None,
        Some(&serde_json::json!({ "copy": copy.barcode, "member_id": member, "due": due })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(loan.to_string())
}

/// Returns a loan and computes the fine from the due date.
pub async fn return_loan(loan_id: String) -> ApiResult<LibraryReturn> {
    let mut scope = request::scope(Permission::new(Module::Library, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let id = parse_id(&loan_id, "loan_id")?;
    let due: Option<(chrono::NaiveDate,)> = sqlx::query_as(
        "SELECT due_on FROM library_loans WHERE institution_id = $1 AND id = $2 AND status IN ('issued','overdue')",
    )
    .bind(tenant)
    .bind(id)
    .fetch_optional(&mut *scope.tx)
    .await
    .map_err(ApiError::from)?;
    let (due_on,) = due.ok_or(ApiError::Conflict("loan is not open".into()))?;
    let rules = LoanRules::default();
    let fine = rules.fine(due_on, chrono::Utc::now().date_naive())?;
    let barcode = repo::return_loan(
        &mut scope.tx,
        tenant,
        id,
        fine.minor(),
        Some(scope.ctx.user.id),
    )
    .await?;
    scope.commit().await?;
    Ok(LibraryReturn {
        barcode,
        fine_minor: fine.minor(),
    })
}

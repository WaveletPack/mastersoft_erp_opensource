//! Library catalog and circulation.

use chrono::NaiveDate;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::academic::Lookup;
use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct BookRow {
    pub id: Uuid,
    pub title: String,
    pub author: String,
    pub isbn: Option<String>,
    pub category: Option<String>,
    pub copies_total: i64,
    pub copies_available: i64,
}

pub async fn list_books(
    conn: &mut PgConnection,
    tenant: Uuid,
    query: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<(Vec<BookRow>, i64)> {
    let search = query.map(crate::like_pattern);
    let rows = sqlx::query_as::<_, BookRow>(
        r#"SELECT b.id, b.title, b.author, b.isbn, b.category,
                  count(c.id)::bigint AS copies_total,
                  count(c.id) FILTER (WHERE c.status = 'available')::bigint AS copies_available
           FROM library_books b
           LEFT JOIN library_copies c ON c.book_id = b.id
           WHERE b.institution_id = $1
             AND ($2::text IS NULL OR b.title ILIKE $2 ESCAPE '\' OR b.author ILIKE $2 ESCAPE '\'
                  OR coalesce(b.isbn,'') ILIKE $2 ESCAPE '\')
           GROUP BY b.id
           ORDER BY b.title
           LIMIT $3 OFFSET $4"#,
    )
    .bind(tenant)
    .bind(search.as_deref())
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(&mut *conn)
    .await?;
    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT count(*) FROM library_books b
           WHERE b.institution_id = $1
             AND ($2::text IS NULL OR b.title ILIKE $2 ESCAPE '\' OR b.author ILIKE $2 ESCAPE '\'
                  OR coalesce(b.isbn,'') ILIKE $2 ESCAPE '\')"#,
    )
    .bind(tenant)
    .bind(search.as_deref())
    .fetch_one(conn)
    .await?;
    Ok((rows, total))
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct CopyRow {
    pub id: Uuid,
    pub barcode: String,
    pub accession_no: String,
    pub status: String,
    pub book_title: String,
}

pub async fn list_copies(
    conn: &mut PgConnection,
    tenant: Uuid,
    book_id: Option<Uuid>,
    available_only: bool,
    limit: i64,
) -> DbResult<Vec<CopyRow>> {
    sqlx::query_as::<_, CopyRow>(
        "SELECT c.id, c.barcode, c.accession_no, c.status, b.title AS book_title
         FROM library_copies c JOIN library_books b ON b.id = c.book_id
         WHERE c.institution_id = $1
           AND ($2::uuid IS NULL OR c.book_id = $2)
           AND (NOT $3 OR c.status = 'available')
         ORDER BY b.title, c.accession_no
         LIMIT $4",
    )
    .bind(tenant)
    .bind(book_id)
    .bind(available_only)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct LoanRow {
    pub id: Uuid,
    pub copy_id: Uuid,
    pub barcode: String,
    pub book_title: String,
    pub member_name: String,
    pub card_no: String,
    pub issued_on: NaiveDate,
    pub due_on: NaiveDate,
    pub returned_on: Option<NaiveDate>,
    pub fine_minor: i64,
    pub status: String,
}

pub async fn list_loans(
    conn: &mut PgConnection,
    tenant: Uuid,
    status: Option<&str>,
    limit: i64,
) -> DbResult<Vec<LoanRow>> {
    sqlx::query_as::<_, LoanRow>(
        r#"SELECT l.id, l.copy_id, c.barcode, b.title AS book_title,
                  u.display_name AS member_name, m.card_no,
                  l.issued_on, l.due_on, l.returned_on, l.fine_minor, l.status
           FROM library_loans l
           JOIN library_copies c ON c.id = l.copy_id
           JOIN library_books b ON b.id = c.book_id
           JOIN library_members m ON m.id = l.member_id
           JOIN users u ON u.id = m.user_id
           WHERE l.institution_id = $1 AND ($2::text IS NULL OR l.status = $2)
           ORDER BY l.issued_on DESC LIMIT $3"#,
    )
    .bind(tenant)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Issues a copy to a member. Locks the copy so two desks cannot issue it.
pub async fn issue_loan(
    conn: &mut PgConnection,
    tenant: Uuid,
    copy_id: Uuid,
    member_id: Uuid,
    due_on: NaiveDate,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    let status: Option<(String,)> = sqlx::query_as(
        "SELECT status FROM library_copies WHERE institution_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(copy_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((status,)) = status else {
        return Err(DbError::NotFound);
    };
    if status != "available" {
        return Err(DbError::Conflict("copy is not available".into()));
    }
    let member: Option<(String,)> =
        sqlx::query_as("SELECT status FROM library_members WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(member_id)
            .fetch_optional(&mut *conn)
            .await?;
    match member {
        Some((status,)) if status == "active" => {}
        Some(_) => return Err(DbError::Conflict("member is not active".into())),
        None => return Err(DbError::NotFound),
    }
    let (loan,): (Uuid,) = sqlx::query_as(
        "INSERT INTO library_loans
           (institution_id, copy_id, member_id, issued_on, due_on, issued_by, status)
         VALUES ($1,$2,$3,CURRENT_DATE,$4,$5,'issued') RETURNING id",
    )
    .bind(tenant)
    .bind(copy_id)
    .bind(member_id)
    .bind(due_on)
    .bind(actor)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE library_copies SET status = 'issued' WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(copy_id)
    .execute(&mut *conn)
    .await?;
    Ok(loan)
}

/// Returns a copy, recording the fine. Returns the book barcode.
pub async fn return_loan(
    conn: &mut PgConnection,
    tenant: Uuid,
    loan_id: Uuid,
    fine_minor: i64,
    actor: Option<Uuid>,
) -> DbResult<String> {
    let loan: Option<(Uuid, String)> = sqlx::query_as(
        r#"SELECT l.copy_id, c.barcode
           FROM library_loans l JOIN library_copies c ON c.id = l.copy_id
           WHERE l.institution_id = $1 AND l.id = $2 AND l.status IN ('issued','overdue')
           FOR UPDATE OF l"#,
    )
    .bind(tenant)
    .bind(loan_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((copy_id, barcode)) = loan else {
        return Err(DbError::Conflict("loan is not open".into()));
    };
    sqlx::query(
        "UPDATE library_loans
         SET returned_on = CURRENT_DATE, fine_minor = $3, status = 'returned', returned_by = $4
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(loan_id)
    .bind(fine_minor)
    .bind(actor)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE library_copies SET status = 'available' WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(copy_id)
    .execute(&mut *conn)
    .await?;
    // Wake the oldest reservation for this copy's book.
    sqlx::query(
        r#"UPDATE library_reservations SET status = 'ready', expires_at = now() + interval '2 days'
           WHERE id = (
             SELECT r.id FROM library_reservations r
             JOIN library_copies c ON c.book_id = r.book_id
             WHERE r.institution_id = $1 AND c.id = $2 AND r.status = 'waiting'
             ORDER BY r.queued_at LIMIT 1
           )"#,
    )
    .bind(tenant)
    .bind(copy_id)
    .execute(&mut *conn)
    .await?;
    Ok(barcode)
}

pub async fn member_options(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT m.id, u.display_name || ' · ' || m.card_no AS label
         FROM library_members m JOIN users u ON u.id = m.user_id
         WHERE m.institution_id = $1 AND m.status = 'active'
         ORDER BY u.display_name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

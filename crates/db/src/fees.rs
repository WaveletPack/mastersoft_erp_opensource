//! Fee invoices, payment collection and day-book queries.
//!
//! Payment collection is a single transaction: the invoice row is locked,
//! overpayment is rejected, the payment is inserted (idempotently when a
//! client reference is supplied) and the invoice balance is updated.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use campus_domain::fees::allocate_payment;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct InvoiceRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub invoice_number: String,
    pub installment_label: String,
    pub issued_on: NaiveDate,
    pub due_on: NaiveDate,
    pub base_minor: i64,
    pub concession_minor: i64,
    pub tax_minor: i64,
    pub fine_minor: i64,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub status: String,
}

pub async fn list_invoices(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Option<Uuid>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<Vec<InvoiceRow>> {
    let rows = sqlx::query_as::<_, InvoiceRow>(
        "SELECT i.id, i.student_id, s.full_name AS student_name, s.admission_number,
                i.invoice_number, i.installment_label, i.issued_on, i.due_on,
                i.base_minor, i.concession_minor, i.tax_minor, i.fine_minor,
                i.total_minor, i.paid_minor, i.status
         FROM fee_invoices i JOIN students s ON s.id = i.student_id
         WHERE i.institution_id = $1
           AND ($2::uuid IS NULL OR i.student_id = $2)
           AND ($3::text IS NULL OR i.status = $3)
         ORDER BY i.due_on DESC, i.id
         LIMIT $4 OFFSET $5",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, Default, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DuesSummary {
    pub billed_minor: i64,
    pub collected_minor: i64,
    pub outstanding_minor: i64,
    pub overdue_minor: i64,
    pub students_with_dues: i64,
}

pub async fn dues_summary(conn: &mut PgConnection, tenant: Uuid) -> DbResult<DuesSummary> {
    let row = sqlx::query_as::<_, DuesSummary>(
        r#"SELECT coalesce(sum(total_minor),0)::bigint AS billed_minor,
                  coalesce(sum(paid_minor),0)::bigint AS collected_minor,
                  coalesce(sum(total_minor - paid_minor),0)::bigint AS outstanding_minor,
                  coalesce(sum(total_minor - paid_minor) FILTER (WHERE due_on < CURRENT_DATE),0)::bigint AS overdue_minor,
                  count(DISTINCT student_id) FILTER (WHERE total_minor > paid_minor)::bigint AS students_with_dues
           FROM fee_invoices WHERE institution_id = $1 AND status <> 'cancelled'"#,
    )
    .bind(tenant)
    .fetch_one(conn)
    .await?;
    Ok(row)
}

#[derive(Debug, Clone)]
pub struct NewPayment<'a> {
    pub invoice_id: Uuid,
    pub amount_minor: i64,
    pub method: &'a str,
    pub reference: Option<&'a str>,
    pub notes: Option<&'a str>,
    pub client_ref: Option<&'a str>,
    pub recorded_by: Uuid,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ReceiptRow {
    pub payment_id: Uuid,
    pub receipt_number: String,
    pub invoice_number: String,
    pub student_name: String,
    pub amount_minor: i64,
    pub method: String,
    pub paid_at: DateTime<Utc>,
    pub remaining_minor: i64,
}

/// Records a payment against one invoice. The caller must supply a
/// transaction-scoped connection; a `client_ref` makes retries idempotent.
pub async fn collect_payment(
    conn: &mut PgConnection,
    tenant: Uuid,
    payment: &NewPayment<'_>,
) -> DbResult<ReceiptRow> {
    if payment.amount_minor <= 0 {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "payment amount must be positive",
        )));
    }
    if payment.client_ref.is_some() {
        let existing = sqlx::query_as::<_, ReceiptRow>(
            r#"SELECT p.id AS payment_id, p.receipt_number, i.invoice_number, s.full_name AS student_name,
                      p.amount_minor, p.method, p.paid_at, (i.total_minor - i.paid_minor) AS remaining_minor
               FROM fee_payments p
               JOIN fee_invoices i ON i.id = p.invoice_id
               JOIN students s ON s.id = p.student_id
               WHERE p.institution_id = $1 AND p.client_ref = $2"#,
        )
        .bind(tenant)
        .bind(payment.client_ref)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(receipt) = existing {
            return Ok(receipt);
        }
    }

    let (invoice_number, student_name, total_minor, paid_minor, status) =
        sqlx::query_as::<_, (String, String, i64, i64, String)>(
            r#"SELECT i.invoice_number, s.full_name, i.total_minor, i.paid_minor, i.status
               FROM fee_invoices i JOIN students s ON s.id = i.student_id
               WHERE i.institution_id = $1 AND i.id = $2 FOR UPDATE OF i"#,
        )
        .bind(tenant)
        .bind(payment.invoice_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(DbError::NotFound)?;
    if status == "cancelled" {
        return Err(DbError::Conflict("invoice is cancelled".into()));
    }
    let remaining = total_minor - paid_minor;
    if payment.amount_minor > remaining {
        return Err(DbError::Conflict(format!(
            "payment exceeds outstanding balance of {remaining} paise"
        )));
    }

    let (receipt_number,): (String,) = sqlx::query_as(
        "SELECT 'RCPT-' || to_char(now(), 'YYYY') || '-' ||
                lpad((count(*) + 1)::text, 6, '0')
         FROM fee_payments WHERE institution_id = $1",
    )
    .bind(tenant)
    .fetch_one(&mut *conn)
    .await?;

    let (payment_id, paid_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"INSERT INTO fee_payments
             (institution_id, invoice_id, student_id, receipt_number, amount_minor, method,
              reference, notes, client_ref, recorded_by)
           VALUES ($1, $2, (SELECT student_id FROM fee_invoices WHERE id = $2), $3, $4, $5,
                   $6, $7, $8, $9)
           RETURNING id, paid_at"#,
    )
    .bind(tenant)
    .bind(payment.invoice_id)
    .bind(&receipt_number)
    .bind(payment.amount_minor)
    .bind(payment.method)
    .bind(payment.reference)
    .bind(payment.notes)
    .bind(payment.client_ref)
    .bind(payment.recorded_by)
    .fetch_one(&mut *conn)
    .await?;

    let new_paid = paid_minor + payment.amount_minor;
    let new_status = if new_paid >= total_minor {
        "paid"
    } else {
        "partially_paid"
    };
    sqlx::query(
        "UPDATE fee_invoices SET paid_minor = $3, status = $4, version = version + 1
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(payment.invoice_id)
    .bind(new_paid)
    .bind(new_status)
    .execute(&mut *conn)
    .await?;

    Ok(ReceiptRow {
        payment_id,
        receipt_number,
        invoice_number,
        student_name,
        amount_minor: payment.amount_minor,
        method: payment.method.to_string(),
        paid_at,
        remaining_minor: remaining - payment.amount_minor,
    })
}

/// Applies a lump payment across a student's open invoices, oldest first.
pub async fn collect_from_student(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    amount_minor: i64,
    method: &str,
    actor: Uuid,
) -> DbResult<Vec<ReceiptRow>> {
    let dues: Vec<(Uuid, NaiveDate, i64)> = sqlx::query_as(
        r#"SELECT id, due_on, (total_minor - paid_minor)
           FROM fee_invoices
           WHERE institution_id = $1 AND student_id = $2 AND status <> 'cancelled'
             AND total_minor > paid_minor
           ORDER BY due_on, id FOR UPDATE"#,
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;
    let items: Vec<campus_domain::fees::DueItem> = dues
        .iter()
        .map(|(id, due_date, balance)| campus_domain::fees::DueItem {
            id: id.to_string(),
            due_date: *due_date,
            amount: campus_domain::Money::from_minor(*balance),
        })
        .collect();
    let allocation = allocate_payment(&items, campus_domain::Money::from_minor(amount_minor))
        .map_err(DbError::Domain)?;
    if !allocation.unapplied.is_zero() {
        return Err(DbError::Conflict(
            "payment exceeds the student's outstanding balance".into(),
        ));
    }
    let mut receipts = Vec::new();
    for (invoice_id, amount) in allocation.applied {
        let invoice_id = Uuid::parse_str(&invoice_id)
            .map_err(|_| DbError::Integrity("invalid invoice id".into()))?;
        receipts.push(
            collect_payment(
                &mut *conn,
                tenant,
                &NewPayment {
                    invoice_id,
                    amount_minor: amount.minor(),
                    method,
                    reference: None,
                    notes: None,
                    client_ref: None,
                    recorded_by: actor,
                },
            )
            .await?,
        );
    }
    Ok(receipts)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct PaymentRow {
    pub id: Uuid,
    pub receipt_number: String,
    pub student_name: String,
    pub invoice_number: Option<String>,
    pub amount_minor: i64,
    pub method: String,
    pub status: String,
    pub paid_at: DateTime<Utc>,
}

pub async fn list_payments(
    conn: &mut PgConnection,
    tenant: Uuid,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    limit: i64,
) -> DbResult<Vec<PaymentRow>> {
    let rows = sqlx::query_as::<_, PaymentRow>(
        "SELECT p.id, p.receipt_number, s.full_name AS student_name, i.invoice_number,
                p.amount_minor, p.method, p.status, p.paid_at
         FROM fee_payments p
         JOIN students s ON s.id = p.student_id
         LEFT JOIN fee_invoices i ON i.id = p.invoice_id
         WHERE p.institution_id = $1
           AND ($2::date IS NULL OR p.paid_at >= $2)
           AND ($3::date IS NULL OR p.paid_at < $3 + 1)
         ORDER BY p.paid_at DESC
         LIMIT $4",
    )
    .bind(tenant)
    .bind(from)
    .bind(to)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DayBook {
    pub business_date: NaiveDate,
    pub by_method: Vec<(String, i64, i64)>,
    pub total_collected_minor: i64,
    pub total_refunded_minor: i64,
}

pub async fn day_book(conn: &mut PgConnection, tenant: Uuid, date: NaiveDate) -> DbResult<DayBook> {
    let rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT method, sum(amount_minor)::bigint, count(*)::bigint
         FROM fee_payments
         WHERE institution_id = $1 AND status = 'success'
           AND paid_at >= $2 AND paid_at < $2 + 1
         GROUP BY method ORDER BY method",
    )
    .bind(tenant)
    .bind(date)
    .fetch_all(&mut *conn)
    .await?;
    let total: i64 = rows.iter().map(|r| r.1).sum();
    let (refunded,): (i64,) = sqlx::query_as(
        "SELECT coalesce(sum(amount_minor),0)::bigint FROM fee_refunds
         WHERE institution_id = $1 AND status = 'processed'
           AND processed_at >= $2 AND processed_at < $2 + 1",
    )
    .bind(tenant)
    .bind(date)
    .fetch_one(conn)
    .await?;
    Ok(DayBook {
        business_date: date,
        by_method: rows,
        total_collected_minor: total,
        total_refunded_minor: refunded,
    })
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct RefundRow {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub receipt_number: String,
    pub student_name: String,
    pub amount_minor: i64,
    pub reason: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_refunds(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<RefundRow>> {
    Ok(sqlx::query_as::<_, RefundRow>(
        "SELECT r.id, r.payment_id, p.receipt_number, s.full_name AS student_name,
                r.amount_minor, r.reason, r.status, r.created_at
         FROM fee_refunds r
         JOIN fee_payments p ON p.id = r.payment_id
         JOIN students s ON s.id = p.student_id
         WHERE r.institution_id = $1
         ORDER BY r.created_at DESC
         LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

/// Requests a refund against a successful payment, capped at the unrefunded
/// balance of that payment.
pub async fn request_refund(
    conn: &mut PgConnection,
    tenant: Uuid,
    payment_id: Uuid,
    amount_minor: i64,
    reason: &str,
    requested_by: Uuid,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if amount_minor <= 0 {
        return Err(DbError::Domain(DomainError::validation(
            "refund amount must be positive",
        )));
    }
    if reason.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a refund needs a reason",
        )));
    }
    let remaining: Option<(i64,)> = sqlx::query_as(
        "SELECT (p.amount_minor - coalesce((
                    SELECT sum(r.amount_minor) FROM fee_refunds r
                    WHERE r.payment_id = p.id
                      AND r.status IN ('pending','approved','processed')
                ), 0))::bigint
         FROM fee_payments p
         WHERE p.institution_id = $1 AND p.id = $2 AND p.status = 'success'",
    )
    .bind(tenant)
    .bind(payment_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((remaining,)) = remaining else {
        return Err(DbError::Domain(DomainError::not_found(
            "refundable payment",
        )));
    };
    if amount_minor > remaining {
        return Err(DbError::Domain(DomainError::validation(format!(
            "refund exceeds the remaining {remaining} paise of this payment"
        ))));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO fee_refunds (institution_id, payment_id, amount_minor, reason, requested_by)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(tenant)
    .bind(payment_id)
    .bind(amount_minor)
    .bind(reason.trim())
    .bind(requested_by)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Approves (processing the refund) or rejects a pending refund.
///
/// Processing reduces the invoice's paid amount and recomputes its status;
/// the payment flips to `refunded` once its processed refunds cover it.
pub async fn decide_refund(
    conn: &mut PgConnection,
    tenant: Uuid,
    refund_id: Uuid,
    approve: bool,
    processed_by: Uuid,
) -> DbResult<bool> {
    let row: Option<(Uuid, i64, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT r.payment_id, r.amount_minor, r.status, p.invoice_id
         FROM fee_refunds r
         JOIN fee_payments p ON p.id = r.payment_id
         WHERE r.institution_id = $1 AND r.id = $2
         FOR UPDATE OF r",
    )
    .bind(tenant)
    .bind(refund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((payment_id, amount_minor, status, invoice_id)) = row else {
        return Err(DbError::NotFound);
    };
    if status != "pending" && status != "approved" {
        return Err(DbError::Conflict(format!("refund is already {status}")));
    }
    let new_status = if approve { "processed" } else { "rejected" };
    sqlx::query(
        "UPDATE fee_refunds
         SET status = $3, processed_by = $4, processed_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(refund_id)
    .bind(new_status)
    .bind(processed_by)
    .execute(&mut *conn)
    .await?;
    if !approve {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE fee_payments p
         SET status = CASE WHEN (
                SELECT coalesce(sum(r.amount_minor), 0) FROM fee_refunds r
                WHERE r.payment_id = p.id AND r.status = 'processed'
             ) >= p.amount_minor THEN 'refunded' ELSE p.status END
         WHERE p.institution_id = $1 AND p.id = $2",
    )
    .bind(tenant)
    .bind(payment_id)
    .execute(&mut *conn)
    .await?;
    if let Some(invoice_id) = invoice_id {
        sqlx::query(
            "UPDATE fee_invoices
             SET paid_minor = greatest(0, paid_minor - $3),
                 status = CASE
                    WHEN paid_minor - $3 <= 0 THEN
                        CASE WHEN due_on < CURRENT_DATE THEN 'overdue' ELSE 'issued' END
                    WHEN paid_minor - $3 >= total_minor THEN 'paid'
                    ELSE 'partially_paid' END,
                 version = version + 1,
                 updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(invoice_id)
        .bind(amount_minor)
        .execute(&mut *conn)
        .await?;
    }
    Ok(true)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ConcessionRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub name: String,
    pub kind: String,
    pub rate_bp: Option<i32>,
    pub fixed_minor: Option<i64>,
    pub scope: Option<String>,
    pub status: String,
    pub valid_from: Option<NaiveDate>,
    pub valid_to: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_concessions(
    conn: &mut PgConnection,
    tenant: Uuid,
    status: Option<&str>,
    limit: i64,
) -> DbResult<Vec<ConcessionRow>> {
    Ok(sqlx::query_as::<_, ConcessionRow>(
        "SELECT c.id, c.student_id, s.full_name AS student_name, s.admission_number,
                c.name, c.kind, c.rate_bp, c.fixed_minor, c.scope, c.status,
                c.valid_from, c.valid_to, c.created_at
         FROM fee_concessions c
         JOIN students s ON s.id = c.student_id
         WHERE c.institution_id = $1 AND ($2::text IS NULL OR c.status = $2)
         ORDER BY c.created_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn create_concession(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    name: &str,
    kind: &str,
    rate_bp: Option<i32>,
    fixed_minor: Option<i64>,
    valid_from: Option<NaiveDate>,
    valid_to: Option<NaiveDate>,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a concession needs a name",
        )));
    }
    match kind {
        "percent" => {
            let rate = rate_bp.unwrap_or(0);
            if rate <= 0 || rate > 10_000 {
                return Err(DbError::Domain(DomainError::validation(
                    "the percentage must be between 0.01% and 100%",
                )));
            }
        }
        "fixed" => {
            if fixed_minor.unwrap_or(0) <= 0 {
                return Err(DbError::Domain(DomainError::validation(
                    "the fixed amount must be positive",
                )));
            }
        }
        _ => {
            return Err(DbError::Domain(DomainError::validation(
                "kind must be percent or fixed",
            )));
        }
    }
    if let (Some(from), Some(to)) = (valid_from, valid_to)
        && to < from
    {
        return Err(DbError::Domain(DomainError::validation(
            "the validity ends before it starts",
        )));
    }
    let student: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM students WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if student.is_none() {
        return Err(DbError::Domain(DomainError::not_found("student")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO fee_concessions
           (institution_id, student_id, name, kind, rate_bp, fixed_minor,
            valid_from, valid_to)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(name.trim())
    .bind(kind)
    .bind(rate_bp)
    .bind(fixed_minor)
    .bind(valid_from)
    .bind(valid_to)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Approves or rejects a pending concession. Approval applies it to the
/// student's open invoices and returns the amount discounted in paise.
pub async fn decide_concession(
    conn: &mut PgConnection,
    tenant: Uuid,
    concession_id: Uuid,
    approve: bool,
    approved_by: Uuid,
) -> DbResult<i64> {
    let row: Option<(Uuid, String, Option<i32>, Option<i64>, String)> = sqlx::query_as(
        "SELECT student_id, kind, rate_bp, fixed_minor, status
         FROM fee_concessions
         WHERE institution_id = $1 AND id = $2
         FOR UPDATE",
    )
    .bind(tenant)
    .bind(concession_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((student_id, kind, rate_bp, fixed_minor, status)) = row else {
        return Err(DbError::NotFound);
    };
    if status != "pending" {
        return Err(DbError::Conflict(format!(
            "the concession is already {status}"
        )));
    }
    sqlx::query(
        "UPDATE fee_concessions
         SET status = $3, approved_by = $4, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(concession_id)
    .bind(if approve { "approved" } else { "rejected" })
    .bind(approved_by)
    .execute(&mut *conn)
    .await?;
    if !approve {
        return Ok(0);
    }

    let invoices: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "SELECT id, total_minor, paid_minor
         FROM fee_invoices
         WHERE institution_id = $1 AND student_id = $2
           AND status NOT IN ('paid', 'cancelled', 'refunded')
           AND total_minor > paid_minor
         ORDER BY due_on, invoice_number
         FOR UPDATE",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut remaining_fixed = fixed_minor.unwrap_or(0);
    let mut applied = 0i64;
    for (invoice_id, total_minor, paid_minor) in invoices {
        let outstanding = total_minor - paid_minor;
        if outstanding <= 0 {
            continue;
        }
        let discount = match kind.as_str() {
            "percent" => {
                let rate = i64::from(rate_bp.unwrap_or(0));
                (total_minor.saturating_mul(rate) / 10_000).clamp(0, outstanding)
            }
            _ => remaining_fixed.min(outstanding),
        };
        if discount <= 0 {
            continue;
        }
        if kind == "fixed" {
            remaining_fixed -= discount;
        }
        applied += discount;
        sqlx::query(
            "UPDATE fee_invoices
             SET concession_minor = concession_minor + $3,
                 total_minor = total_minor - $3,
                 status = CASE WHEN total_minor - $3 <= paid_minor THEN 'paid' ELSE status END,
                 version = version + 1,
                 updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(invoice_id)
        .bind(discount)
        .execute(&mut *conn)
        .await?;
        if kind == "fixed" && remaining_fixed <= 0 {
            break;
        }
    }
    Ok(applied)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct CashClosingRow {
    pub id: Uuid,
    pub business_date: NaiveDate,
    pub opening_minor: i64,
    pub collections_minor: i64,
    pub refunds_minor: i64,
    pub closing_minor: i64,
    pub counted_minor: Option<i64>,
    pub variance_minor: Option<i64>,
    pub closed_by_name: Option<String>,
    pub closed_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

pub async fn list_cash_closings(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<CashClosingRow>> {
    Ok(sqlx::query_as::<_, CashClosingRow>(
        "SELECT c.id, c.business_date, c.opening_minor, c.collections_minor,
                c.refunds_minor, c.closing_minor, c.counted_minor, c.variance_minor,
                u.display_name AS closed_by_name, c.closed_at, c.notes
         FROM cash_closings c
         LEFT JOIN users u ON u.id = c.closed_by
         WHERE c.institution_id = $1
         ORDER BY c.business_date DESC
         LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

/// Closes the cash drawer for a business date.
///
/// Opening is the previous closing (or zero), collections and refunds come
/// from the day book, and the variance is the counted amount minus the
/// expected closing. A date can only be closed once.
pub async fn close_cash_day(
    conn: &mut PgConnection,
    tenant: Uuid,
    date: NaiveDate,
    counted_minor: Option<i64>,
    notes: Option<&str>,
    closed_by: Uuid,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if counted_minor.is_some_and(|value| value < 0) {
        return Err(DbError::Domain(DomainError::validation(
            "the counted amount cannot be negative",
        )));
    }
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM cash_closings WHERE institution_id = $1 AND business_date = $2",
    )
    .bind(tenant)
    .bind(date)
    .fetch_optional(&mut *conn)
    .await?;
    if existing.is_some() {
        return Err(DbError::Conflict(format!("{date} is already closed")));
    }
    let (opening,): (i64,) = sqlx::query_as(
        "SELECT coalesce((
             SELECT closing_minor FROM cash_closings
             WHERE institution_id = $1 AND business_date < $2
             ORDER BY business_date DESC LIMIT 1
         ), 0)::bigint",
    )
    .bind(tenant)
    .bind(date)
    .fetch_one(&mut *conn)
    .await?;
    let (collections,): (i64,) = sqlx::query_as(
        "SELECT coalesce(sum(amount_minor), 0)::bigint FROM fee_payments
         WHERE institution_id = $1 AND status = 'success'
           AND paid_at >= $2 AND paid_at < $2 + 1",
    )
    .bind(tenant)
    .bind(date)
    .fetch_one(&mut *conn)
    .await?;
    let (refunds,): (i64,) = sqlx::query_as(
        "SELECT coalesce(sum(amount_minor), 0)::bigint FROM fee_refunds
         WHERE institution_id = $1 AND status = 'processed'
           AND processed_at >= $2 AND processed_at < $2 + 1",
    )
    .bind(tenant)
    .bind(date)
    .fetch_one(&mut *conn)
    .await?;
    let closing = opening + collections - refunds;
    let variance = counted_minor.map(|counted| counted - closing);
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO cash_closings
           (institution_id, business_date, opening_minor, collections_minor,
            refunds_minor, closing_minor, counted_minor, variance_minor,
            closed_by, closed_at, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now(), $10)
         RETURNING id",
    )
    .bind(tenant)
    .bind(date)
    .bind(opening)
    .bind(collections)
    .bind(refunds)
    .bind(closing)
    .bind(counted_minor)
    .bind(variance)
    .bind(closed_by)
    .bind(notes.map(str::trim).filter(|v| !v.is_empty()))
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "cash closing"))?;
    Ok(id)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct FeeStructureRow {
    pub id: Uuid,
    pub name: String,
    pub category: Option<String>,
    pub program_id: Option<Uuid>,
    pub program_name: Option<String>,
    pub academic_year_id: Option<Uuid>,
    pub components: serde_json::Value,
    pub is_active: bool,
    pub invoices: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StructureComponent {
    pub name: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct InvoiceLineRow {
    pub id: Uuid,
    pub name: String,
    pub base_minor: i64,
    pub concession_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
}

pub async fn list_structures(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<FeeStructureRow>> {
    Ok(sqlx::query_as::<_, FeeStructureRow>(
        "SELECT s.id, s.name, s.category, s.program_id, p.name AS program_name,
                s.academic_year_id, s.components, s.is_active,
                (SELECT count(*) FROM fee_invoices i WHERE i.structure_id = s.id)::bigint AS invoices
         FROM fee_structures s
         LEFT JOIN programs p ON p.id = s.program_id
         WHERE s.institution_id = $1
         ORDER BY s.is_active DESC, s.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_structure(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    category: Option<&str>,
    program_id: Option<Uuid>,
    academic_year_id: Option<Uuid>,
    components: &[StructureComponent],
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a fee structure needs a name",
        )));
    }
    if components.is_empty() || components.len() > 40 {
        return Err(DbError::Domain(DomainError::validation(
            "a fee structure needs between 1 and 40 components",
        )));
    }
    for component in components {
        if component.name.trim().is_empty() {
            return Err(DbError::Domain(DomainError::validation(
                "every component needs a name",
            )));
        }
        if component.amount_minor < 0 {
            return Err(DbError::Domain(DomainError::validation(
                "component amounts cannot be negative",
            )));
        }
    }
    if components.iter().all(|c| c.amount_minor == 0) {
        return Err(DbError::Domain(DomainError::validation(
            "the structure total cannot be zero",
        )));
    }
    let payload =
        serde_json::to_value(components).map_err(|e| DbError::Integrity(e.to_string()))?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO fee_structures
           (institution_id, program_id, academic_year_id, name, category, components)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant)
    .bind(program_id)
    .bind(academic_year_id)
    .bind(name.trim())
    .bind(category.map(str::trim).filter(|v| !v.is_empty()))
    .bind(&payload)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Generates one invoice per active student (optionally restricted to the
/// structure's programme) that does not yet have an invoice from this
/// structure. Returns the number of invoices created.
pub async fn generate_invoices(
    conn: &mut PgConnection,
    tenant: Uuid,
    structure_id: Uuid,
    due_on: NaiveDate,
    created_by: Uuid,
) -> DbResult<i64> {
    use campus_domain::DomainError;
    let structure: Option<(Uuid, serde_json::Value, Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT id, components, program_id, is_active
         FROM fee_structures
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(structure_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((_, components, program_id, active)) = structure else {
        return Err(DbError::Domain(DomainError::not_found("fee structure")));
    };
    if !active {
        return Err(DbError::Domain(DomainError::conflict(
            "the fee structure is inactive",
        )));
    }
    let parsed: Vec<StructureComponent> =
        serde_json::from_value(components).map_err(|e| DbError::Integrity(e.to_string()))?;
    let total: i64 = parsed.iter().map(|c| c.amount_minor).sum();
    if total <= 0 {
        return Err(DbError::Domain(DomainError::validation(
            "the structure total is zero",
        )));
    }

    let students: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT s.id FROM students s
         WHERE s.institution_id = $1 AND s.deleted_at IS NULL
           AND s.status = 'active'
           AND ($2::uuid IS NULL OR s.program_id = $2)
           AND NOT EXISTS (
               SELECT 1 FROM fee_invoices i
               WHERE i.institution_id = s.institution_id
                 AND i.student_id = s.id
                 AND i.structure_id = $3
           )
         ORDER BY s.admission_number",
    )
    .bind(tenant)
    .bind(program_id)
    .bind(structure_id)
    .fetch_all(&mut *conn)
    .await?;

    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1::text))")
        .bind(tenant.to_string())
        .execute(&mut *conn)
        .await?;
    let (start,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM fee_invoices WHERE institution_id = $1")
            .bind(tenant)
            .fetch_one(&mut *conn)
            .await?;
    let payload = serde_json::to_value(&parsed).map_err(|e| DbError::Integrity(e.to_string()))?;
    let mut created = 0i64;
    for (index, (student_id,)) in students.iter().enumerate() {
        let number = format!(
            "INV-{}-{:05}",
            due_on.format("%Y%m"),
            start + index as i64 + 1
        );
        let (invoice_id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO fee_invoices
               (institution_id, student_id, structure_id, installment_label, invoice_number,
                due_on, base_minor, total_minor, lines, created_by)
             VALUES ($1, $2, $3, 'Structure', $4, $5, $6, $6, $7, $8)
             RETURNING id",
        )
        .bind(tenant)
        .bind(student_id)
        .bind(structure_id)
        .bind(&number)
        .bind(due_on)
        .bind(total)
        .bind(&payload)
        .bind(created_by)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| DbError::from_sqlx(e, "invoice"))?;
        for component in &parsed {
            sqlx::query(
                "INSERT INTO fee_invoice_lines
                   (institution_id, invoice_id, name, base_minor, total_minor)
                 VALUES ($1, $2, $3, $4, $4)",
            )
            .bind(tenant)
            .bind(invoice_id)
            .bind(component.name.trim())
            .bind(component.amount_minor)
            .execute(&mut *conn)
            .await?;
        }
        created += 1;
    }
    Ok(created)
}

pub async fn list_invoice_lines(
    conn: &mut PgConnection,
    tenant: Uuid,
    invoice_id: Uuid,
) -> DbResult<Vec<InvoiceLineRow>> {
    Ok(sqlx::query_as::<_, InvoiceLineRow>(
        "SELECT id, name, base_minor, concession_minor, tax_minor, total_minor
         FROM fee_invoice_lines
         WHERE institution_id = $1 AND invoice_id = $2
         ORDER BY name",
    )
    .bind(tenant)
    .bind(invoice_id)
    .fetch_all(conn)
    .await?)
}

//! Fees, payments and accounting queries.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use campus_domain::fees::{FeeStructure, Invoice, JournalEntry};

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct FeeStructureRow {
    pub id: Uuid,
    pub program_id: Option<Uuid>,
    pub program_name: Option<String>,
    pub academic_year_id: Option<Uuid>,
    pub name: String,
    pub category: Option<String>,
    pub components: Value,
    pub tax_lines: Value,
    pub is_active: bool,
}

pub async fn list_fee_structures(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<FeeStructureRow>> {
    sqlx::query_as::<_, FeeStructureRow>(
        "SELECT f.id, f.program_id, p.name AS program_name, f.academic_year_id, f.name,
                f.category, f.components, f.tax_lines, f.is_active
         FROM fee_structures f
         LEFT JOIN programs p ON p.id = f.program_id
         WHERE f.institution_id = $1
         ORDER BY f.is_active DESC, f.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn create_fee_structure(
    conn: &mut PgConnection,
    tenant: Uuid,
    program_id: Option<Uuid>,
    academic_year_id: Option<Uuid>,
    name: &str,
    components: &Value,
    tax_lines: &Value,
) -> DbResult<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO fee_structures (institution_id, program_id, academic_year_id, name, components, tax_lines)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(tenant)
    .bind(program_id)
    .bind(academic_year_id)
    .bind(name)
    .bind(components)
    .bind(tax_lines)
    .fetch_one(conn)
    .await?;
    Ok(id)
}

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
    pub lines: Value,
    pub version: i64,
}

pub async fn list_invoices(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Option<Uuid>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<Vec<InvoiceRow>> {
    sqlx::query_as::<_, InvoiceRow>(
        "SELECT i.id, i.student_id, s.full_name AS student_name, s.admission_number,
                i.invoice_number, i.installment_label, i.issued_on, i.due_on,
                i.base_minor, i.concession_minor, i.tax_minor, i.fine_minor, i.total_minor,
                i.paid_minor, i.status, i.lines, i.version
         FROM fee_invoices i JOIN students s ON s.id = i.student_id
         WHERE i.institution_id = $1
           AND ($2::uuid IS NULL OR i.student_id = $2)
           AND ($3::text IS NULL OR i.status = $3)
         ORDER BY i.due_on DESC, i.created_at DESC
         LIMIT $4 OFFSET $5",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn get_invoice(
    conn: &mut PgConnection,
    tenant: Uuid,
    invoice_id: Uuid,
) -> DbResult<Option<InvoiceRow>> {
    sqlx::query_as::<_, InvoiceRow>(
        "SELECT i.id, i.student_id, s.full_name AS student_name, s.admission_number,
                i.invoice_number, i.installment_label, i.issued_on, i.due_on,
                i.base_minor, i.concession_minor, i.tax_minor, i.fine_minor, i.total_minor,
                i.paid_minor, i.status, i.lines, i.version
         FROM fee_invoices i JOIN students s ON s.id = i.student_id
         WHERE i.institution_id = $1 AND i.id = $2",
    )
    .bind(tenant)
    .bind(invoice_id)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

/// Creates an invoice from a computed domain invoice.
pub async fn insert_invoice(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    structure_id: Option<Uuid>,
    term_id: Option<Uuid>,
    installment_label: &str,
    invoice_number: &str,
    due_on: NaiveDate,
    invoice: &Invoice,
) -> DbResult<Uuid> {
    let lines = serde_json::to_value(&invoice.lines)
        .map_err(|e| DbError::Integrity(e.to_string()))?;
    let (id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO fee_invoices
             (institution_id, student_id, structure_id, term_id, installment_label, invoice_number,
              due_on, base_minor, concession_minor, tax_minor, total_minor, status, lines)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,'issued',$12)
           RETURNING id"#,
    )
    .bind(tenant)
    .bind(student_id)
    .bind(structure_id)
    .bind(term_id)
    .bind(installment_label)
    .bind(invoice_number)
    .bind(due_on)
    .bind(invoice.base_total.minor())
    .bind(invoice.concession_total.minor())
    .bind(invoice.tax_total.minor())
    .bind(invoice.total.minor())
    .bind(lines)
    .fetch_one(conn)
    .await?;
    Ok(id)
}

/// Next receipt number for a tenant (display only; the unique index is the
/// real guard).
pub async fn next_receipt_number(conn: &mut PgConnection, tenant: Uuid) -> DbResult<String> {
    let (count,): (i64,) = sqlx::query_as(
        "SELECT count(*)::bigint FROM fee_payments WHERE institution_id = $1",
    )
    .bind(tenant)
    .fetch_one(conn)
    .await?;
    Ok(format!("RCPT-{}-{:06}", chrono::Utc::now().format("%Y"), count + 1))
}

pub async fn next_invoice_number(conn: &mut PgConnection, tenant: Uuid) -> DbResult<String> {
    let (count,): (i64,) = sqlx::query_as(
        "SELECT count(*)::bigint FROM fee_invoices WHERE institution_id = $1",
    )
    .bind(tenant)
    .fetch_one(conn)
    .await?;
    Ok(format!("INV-{}-{:06}", chrono::Utc::now().format("%Y"), count + 1))
}

#[derive(Debug, Clone)]
pub struct NewPayment<'a> {
    pub invoice_id: Uuid,
    pub student_id: Uuid,
    pub receipt_number: &'a str,
    pub amount_minor: i64,
    pub method: &'a str,
    pub reference: Option<&'a str>,
    pub notes: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
    pub recorded_by: Option<Uuid>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PaymentReceipt {
    pub payment_id: Uuid,
    pub receipt_number: String,
    pub invoice_number: String,
    pub student_name: String,
    pub amount_minor: i64,
    pub method: String,
    pub paid_at: DateTime<Utc>,
    pub remaining_minor: i64,
}

/// Records a payment atomically: locks the invoice, inserts the payment,
/// updates paid/status. Idempotent when `idempotency_key` repeats.
pub async fn record_payment(conn: &mut PgConnection, tenant: Uuid, payment: &NewPayment<'_>) -> DbResult<PaymentReceipt> {
    if payment.amount_minor <= 0 {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "payment amount must be positive",
        )));
    }
    if let Some(key) = payment.idempotency_key
        && let Some(existing) = sqlx::query_as::<_, (Uuid, String, i64, DateTime<Utc>)>(
            "SELECT id, receipt_number, amount_minor, paid_at FROM fee_payments
             WHERE institution_id = $1 AND idempotency_key = $2",
        )
        .bind(tenant)
        .bind(key)
        .fetch_optional(&mut *conn)
        .await?
    {
        let invoice = sqlx::query_as::<_, (String, String, i64) >(
            "SELECT i.invoice_number, s.full_name, i.total_minor - i.paid_minor
             FROM fee_invoices i JOIN students s ON s.id = i.student_id WHERE i.id = $1",
        )
        .bind(payment.invoice_id)
        .fetch_one(&mut *conn)
        .await?;
        return Ok(PaymentReceipt {
            payment_id: existing.0,
            receipt_number: existing.1,
            invoice_number: invoice.0,
            student_name: invoice.1,
            amount_minor: existing.2,
            method: payment.method.to_string(),
            paid_at: existing.3,
            remaining_minor: invoice.2,
        });
    }

    let invoice = sqlx::query_as::<_, (i64, i64, String, String)>(
        "SELECT total_minor, paid_minor, invoice_number, status FROM fee_invoices
         WHERE institution_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(payment.invoice_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(DbError::NotFound)?;
    if invoice.3 == "cancelled" {
        return Err(DbError::Conflict("invoice is cancelled".into()));
    }
    let remaining = invoice.0 - invoice.1;
    if payment.amount_minor > remaining {
        return Err(DbError::Conflict(format!(
            "payment exceeds outstanding balance of {} paise",
            remaining
        )));
    }
    let (payment_id, paid_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"INSERT INTO fee_payments
             (institution_id, invoice_id, student_id, receipt_number, amount_minor, method,
              reference, notes, idempotency_key, recorded_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
           RETURNING id, paid_at"#,
    )
    .bind(tenant)
    .bind(payment.invoice_id)
    .bind(payment.student_id)
    .bind(payment.receipt_number)
    .bind(payment.amount_minor)
    .bind(payment.method)
    .bind(payment.reference)
    .bind(payment.notes)
    .bind(payment.idempotency_key)
    .bind(payment.recorded_by)
    .fetch_one(&mut *conn)
    .await?;

    let new_paid = invoice.1 + payment.amount_minor;
    let status = if new_paid >= invoice.0 { "paid" } else { "partially_paid" };
    sqlx::query(
        "UPDATE fee_invoices SET paid_minor = $3, status = $4, version = version + 1
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(payment.invoice_id)
    .bind(new_paid)
    .bind(status)
    .execute(&mut *conn)
    .await?;

    let (student_name,): (String,) = sqlx::query_as("SELECT full_name FROM students WHERE id = $1")
        .bind(payment.student_id)
        .fetch_one(&mut *conn)
        .await?;
    Ok(PaymentReceipt {
        payment_id,
        receipt_number: payment.receipt_number.to_string(),
        invoice_number: invoice.2,
        student_name,
        amount_minor: payment.amount_minor,
        method: payment.method.to_string(),
        paid_at,
        remaining_minor: remaining - payment.amount_minor,
    })
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct PaymentRow {
    pub id: Uuid,
    pub receipt_number: String,
    pub student_name: String,
    pub admission_number: String,
    pub invoice_number: Option<String>,
    pub amount_minor: i64,
    pub method: String,
    pub reference: Option<String>,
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
    sqlx::query_as::<_, PaymentRow>(
        "SELECT pm.id, pm.receipt_number, s.full_name AS student_name, s.admission_number,
                i.invoice_number, pm.amount_minor, pm.method, pm.reference, pm.status, pm.paid_at
         FROM fee_payments pm
         JOIN students s ON s.id = pm.student_id
         LEFT JOIN fee_invoices i ON i.id = pm.invoice_id
         WHERE pm.institution_id = $1
           AND ($2::date IS NULL OR pm.paid_at >= $2)
           AND ($3::date IS NULL OR pm.paid_at < $3 + 1)
         ORDER BY pm.paid_at DESC
         LIMIT $4",
    )
    .bind(tenant)
    .bind(from)
    .bind(to)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DayBook {
    pub business_date: NaiveDate,
    pub by_method: Vec<(String, i64, i64)>,
    pub total_collected_minor: i64,
    pub total_refunded_minor: i64,
}

/// Collections grouped by payment method for a day.
pub async fn day_book(conn: &mut PgConnection, tenant: Uuid, date: NaiveDate) -> DbResult<DayBook> {
    let rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT method, sum(amount_minor)::bigint, count(*)::bigint
         FROM fee_payments
         WHERE institution_id = $1 AND status = 'success' AND paid_at >= $2 AND paid_at < $2 + 1
         GROUP BY method ORDER BY method",
    )
    .bind(tenant)
    .bind(date)
    .fetch_all(&mut *conn)
    .await?;
    let total: i64 = rows.iter().map(|r| r.1).sum();
    let (refunded,): (i64,) = sqlx::query_as(
        "SELECT coalesce(sum(amount_minor),0)::bigint FROM fee_refunds
         WHERE institution_id = $1 AND status = 'processed' AND processed_at >= $2 AND processed_at < $2 + 1",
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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DuesSummary {
    pub total_billed_minor: i64,
    pub total_collected_minor: i64,
    pub outstanding_minor: i64,
    pub overdue_minor: i64,
    pub students_with_dues: i64,
}

pub async fn dues_summary(conn: &mut PgConnection, tenant: Uuid) -> DbResult<DuesSummary> {
    let row: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT coalesce(sum(total_minor),0)::bigint,
                coalesce(sum(paid_minor),0)::bigint,
                coalesce(sum(total_minor - paid_minor),0)::bigint,
                coalesce(sum((total_minor - paid_minor)) FILTER (WHERE due_on < CURRENT_DATE),0)::bigint,
                count(DISTINCT student_id) FILTER (WHERE total_minor > paid_minor)::bigint
         FROM fee_invoices WHERE institution_id = $1 AND status NOT IN ('cancelled','refunded')",
    )
    .bind(tenant)
    .fetch_one(conn)
    .await?;
    Ok(DuesSummary {
        total_billed_minor: row.0,
        total_collected_minor: row.1,
        outstanding_minor: row.2,
        overdue_minor: row.3,
        students_with_dues: row.4,
    })
}

/// Posts a balanced journal entry.
pub async fn post_journal(
    conn: &mut PgConnection,
    tenant: Uuid,
    voucher_number: &str,
    voucher_date: NaiveDate,
    entry: &JournalEntry,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    campus_domain::fees::validate_journal(entry)?;
    let total: i64 = entry
        .lines
        .iter()
        .map(|l| l.debit.minor())
        .sum();
    let (voucher,): (Uuid,) = sqlx::query_as(
        "INSERT INTO vouchers (institution_id, voucher_number, voucher_date, narration, total_minor, created_by)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(tenant)
    .bind(voucher_number)
    .bind(voucher_date)
    .bind(&entry.narration)
    .bind(total)
    .bind(actor)
    .fetch_one(&mut *conn)
    .await?;
    for line in &entry.lines {
        let head: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM account_heads WHERE institution_id = $1 AND name = $2 LIMIT 1",
        )
        .bind(tenant)
        .bind(&line.account)
        .fetch_optional(&mut *conn)
        .await?;
        let head_id = match head {
            Some((id,)) => id,
            None => {
                let (id,): (Uuid,) = sqlx::query_as(
                    "INSERT INTO account_heads (institution_id, code, name, kind)
                     VALUES ($1, upper(substr(md5($2),1,8)), $2, 'income') RETURNING id",
                )
                .bind(tenant)
                .bind(&line.account)
                .fetch_one(&mut *conn)
                .await?;
                id
            }
        };
        sqlx::query(
            "INSERT INTO voucher_lines (institution_id, voucher_id, account_head_id, debit_minor, credit_minor)
             VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(tenant)
        .bind(voucher)
        .bind(head_id)
        .bind(line.debit.minor())
        .bind(line.credit.minor())
        .execute(&mut *conn)
        .await?;
    }
    Ok(voucher)
}

/// Parses stored fee components into the domain structure.
pub fn structure_from_row(row: &FeeStructureRow) -> DbResult<FeeStructure> {
    let components: Vec<campus_domain::fees::FeeComponent> =
        serde_json::from_value(row.components.clone())
            .map_err(|e| DbError::Integrity(format!("invalid fee components: {e}")))?;
    let taxes: Vec<campus_domain::fees::TaxLine> = serde_json::from_value(row.tax_lines.clone())
        .map_err(|e| DbError::Integrity(format!("invalid tax lines: {e}")))?;
    Ok(FeeStructure {
        name: row.name.clone(),
        components,
        tax_lines: taxes,
    })
}

/// Trial balance across posted vouchers.
pub async fn trial_balance(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<(String, String, i64, i64)>> {
    let rows = sqlx::query_as(
        "SELECT h.kind, h.name, sum(l.debit_minor)::bigint, sum(l.credit_minor)::bigint
         FROM voucher_lines l JOIN account_heads h ON h.id = l.account_head_id
         WHERE l.institution_id = $1
         GROUP BY h.kind, h.name ORDER BY h.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

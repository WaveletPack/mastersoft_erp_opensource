//! Fee server functions: invoices, dues, collection and receipts.

use dioxus::prelude::*;

use crate::dto::{
    CollectPaymentInput, DuesSummaryView, InvoiceListItem, ListResponse, PaymentListItem, Receipt,
};
use crate::server_fns::api_err;

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid identifier"))
}

#[server]
pub async fn fees_invoices(
    student_id: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<InvoiceListItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let sid = student_id.as_deref().map(parse_id).transpose()?;
    let limit = limit.unwrap_or(50);
    let offset = offset.unwrap_or(0);
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::fees::list_invoices(
        &mut tx,
        context.institution.id,
        sid,
        status.as_deref(),
        limit,
        offset,
    )
    .await
    .map_err(api_err)?;
    let (total,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM fee_invoices
         WHERE institution_id = $1
           AND ($2::uuid IS NULL OR student_id = $2)
           AND ($3::text IS NULL OR status = $3)",
    )
    .bind(context.institution.id)
    .bind(sid)
    .bind(status.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(ListResponse::new(
        rows.into_iter()
            .map(|r| InvoiceListItem {
                id: r.id.to_string(),
                student_id: r.student_id.to_string(),
                student_name: r.student_name,
                admission_number: r.admission_number,
                invoice_number: r.invoice_number,
                installment_label: r.installment_label,
                issued_on: r.issued_on,
                due_on: r.due_on,
                total_minor: r.total_minor,
                paid_minor: r.paid_minor,
                status: r.status,
            })
            .collect(),
        None,
        Some(total),
    ))
}

#[server]
pub async fn fees_dues() -> Result<DuesSummaryView, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let dues = campus_db::fees::dues_summary(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(DuesSummaryView {
        billed_minor: dues.billed_minor,
        collected_minor: dues.collected_minor,
        outstanding_minor: dues.outstanding_minor,
        overdue_minor: dues.overdue_minor,
        students_with_dues: dues.students_with_dues,
    })
}

#[server]
pub async fn fees_collect(input: CollectPaymentInput) -> Result<Receipt, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Create)).await?;
    let invoice_id = parse_id(&input.invoice_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let receipt = campus_db::fees::collect_payment(
        &mut tx,
        context.institution.id,
        &campus_db::fees::NewPayment {
            invoice_id,
            amount_minor: input.amount_minor,
            method: &input.method,
            reference: input.reference.as_deref(),
            notes: input.notes.as_deref(),
            client_ref: input.client_ref.as_deref(),
            recorded_by: context.user.id,
        },
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "collect",
        "fee_payment",
        Some(&receipt.payment_id.to_string()),
        None,
        Some(&serde_json::json!({
            "amount_minor": receipt.amount_minor,
            "invoice": receipt.invoice_number,
        })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(Receipt {
        payment_id: receipt.payment_id.to_string(),
        receipt_number: receipt.receipt_number,
        invoice_number: receipt.invoice_number,
        student_name: receipt.student_name,
        amount_minor: receipt.amount_minor,
        method: receipt.method,
        paid_at: receipt.paid_at.to_rfc3339(),
        remaining_minor: receipt.remaining_minor,
    })
}

#[server]
pub async fn fees_payments(
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<PaymentListItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::fees::list_payments(
        &mut tx,
        context.institution.id,
        None,
        None,
        limit.unwrap_or(50),
    )
    .await
    .map_err(api_err)?;
    let _ = offset;
    tx.commit().await.map_err(api_err)?;
    Ok(ListResponse::new(
        rows.into_iter()
            .map(|r| PaymentListItem {
                id: r.id.to_string(),
                receipt_number: r.receipt_number,
                student_name: r.student_name,
                invoice_number: r.invoice_number,
                amount_minor: r.amount_minor,
                method: r.method,
                status: r.status,
                paid_at: r.paid_at.to_rfc3339(),
            })
            .collect(),
        None,
        None,
    ))
}

/// Renders a fee receipt as a base64-encoded PDF for download.
#[server]
pub async fn fee_receipt_pdf(payment_id: String) -> Result<String, ServerFnError> {
    use crate::server::{auth, documents::ReceiptDocument};
    use base64::Engine;
    use campus_domain::Money;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let id = parse_id(&payment_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(
        String,
        String,
        String,
        String,
        i64,
        String,
        chrono::DateTime<chrono::Utc>,
        Option<String>,
        i64,
    )> = sqlx::query_as(
        r#"SELECT p.receipt_number, s.full_name, s.admission_number,
                      coalesce(i.invoice_number, ''), p.amount_minor, p.method, p.paid_at,
                      u.display_name, coalesce(i.total_minor - i.paid_minor, 0)::bigint
               FROM fee_payments p
               JOIN students s ON s.id = p.student_id
               LEFT JOIN fee_invoices i ON i.id = p.invoice_id
               LEFT JOIN users u ON u.id = p.recorded_by
               WHERE p.institution_id = $1 AND p.id = $2"#,
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(api_err)?;
    let Some(row) = row else {
        return Err(ServerFnError::new("payment not found"));
    };
    tx.commit().await.map_err(api_err)?;
    let pdf = crate::server::documents::receipt_pdf(&ReceiptDocument {
        institution: context.institution.name.clone(),
        address: context.institution.short_name.clone().unwrap_or_default(),
        receipt_number: row.0,
        student_name: row.1,
        admission_number: row.2,
        invoice_number: row.3,
        amount: Money::from_minor(row.4),
        method: row.5,
        paid_at: row.6,
        recorded_by: row.7,
        remaining: Money::from_minor(row.8),
    });
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

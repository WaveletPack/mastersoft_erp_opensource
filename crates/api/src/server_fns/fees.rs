//! Fee server functions: invoices, dues, collection and receipts.

use dioxus::prelude::*;

use crate::dto::{
    CashClosingItem, CollectPaymentInput, DuesSummaryView, FeeComponentItem, FeeConcessionItem,
    FeeRefundItem, FeeStructureItem, InvoiceLineItem, InvoiceListItem, ListResponse,
    PaymentListItem, PaymentOrderView, Receipt,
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
    type ReceiptSource = (
        String,
        String,
        String,
        String,
        i64,
        String,
        chrono::DateTime<chrono::Utc>,
        Option<String>,
        i64,
    );
    let row: Option<ReceiptSource> = sqlx::query_as(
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

/// Creates a gateway order for the invoice's outstanding balance.
#[server]
pub async fn payment_create_order(invoice_id: String) -> Result<PaymentOrderView, ServerFnError> {
    use crate::server::auth;
    use crate::server::payments::{OrderRequest, gateway};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Create)).await?;
    let id = parse_id(&invoice_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let invoice: Option<(String, i64, i64)> = sqlx::query_as(
        "SELECT invoice_number, total_minor, paid_minor FROM fee_invoices
         WHERE institution_id = $1 AND id = $2 AND status <> 'cancelled'",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(api_err)?;
    let Some((invoice_number, total, paid)) = invoice else {
        return Err(ServerFnError::new("invoice not found"));
    };
    let balance = total - paid;
    if balance <= 0 {
        return Err(ServerFnError::new("invoice is already settled"));
    }
    let payment_gateway = gateway();
    let order = payment_gateway
        .create_order(&OrderRequest {
            amount_minor: balance,
            currency: "INR".into(),
            receipt: invoice_number,
            notes: Some(format!("invoice {id}")),
        })
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    let sandbox_payment_id = format!("pay_{}", order.id);
    let sandbox_signature = payment_gateway.sandbox_signature(&order.id, &sandbox_payment_id);
    tx.commit().await.map_err(api_err)?;
    Ok(PaymentOrderView {
        order_id: order.id,
        amount_minor: order.amount_minor,
        gateway: payment_gateway.name().to_string(),
        key_id: order.key_id,
        sandbox_payment_id: Some(sandbox_payment_id),
        sandbox_signature,
    })
}

/// Verifies the gateway signature and posts the payment to the invoice.
#[server]
pub async fn payment_settle(
    invoice_id: String,
    order_id: String,
    payment_id: String,
    signature: String,
) -> Result<Receipt, ServerFnError> {
    use crate::server::auth;
    use crate::server::payments::gateway;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Create)).await?;
    let id = parse_id(&invoice_id)?;
    gateway()
        .verify(&order_id, &payment_id, &signature)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let invoice: Option<(uuid::Uuid, i64)> = sqlx::query_as(
        "SELECT student_id, total_minor - paid_minor FROM fee_invoices
         WHERE institution_id = $1 AND id = $2 AND status <> 'cancelled'",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(api_err)?;
    let Some((student_id, balance)) = invoice else {
        return Err(ServerFnError::new("invoice not found"));
    };
    if balance <= 0 {
        return Err(ServerFnError::new("invoice is already settled"));
    }
    let receipt = campus_db::fees::collect_payment(
        &mut tx,
        context.institution.id,
        &campus_db::fees::NewPayment {
            invoice_id: id,
            amount_minor: balance,
            method: "gateway",
            reference: Some(&payment_id),
            notes: Some("Online payment"),
            client_ref: Some(&payment_id),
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
        "settle",
        "fee_payment",
        Some(&receipt.payment_id.to_string()),
        None,
        Some(&serde_json::json!({ "order_id": order_id, "payment_id": payment_id, "amount": balance })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    let _ = student_id;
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
pub async fn fee_refunds(limit: Option<i64>) -> Result<Vec<FeeRefundItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::fees::list_refunds(&mut tx, context.institution.id, limit.unwrap_or(50))
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| FeeRefundItem {
            id: r.id.to_string(),
            payment_id: r.payment_id.to_string(),
            receipt_number: r.receipt_number,
            student_name: r.student_name,
            amount_minor: r.amount_minor,
            reason: r.reason,
            status: r.status,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn fee_refund_request(
    payment_id: String,
    amount_minor: i64,
    reason: String,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Update)).await?;
    let payment = parse_id(&payment_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::fees::request_refund(
        &mut tx,
        context.institution.id,
        payment,
        amount_minor,
        &reason,
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "request",
        "fee_refund",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "payment_id": payment_id, "amount_minor": amount_minor, "reason": reason })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn fee_refund_decide(refund_id: String, approve: bool) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Approve)).await?;
    let id = parse_id(&refund_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let processed = campus_db::fees::decide_refund(
        &mut tx,
        context.institution.id,
        id,
        approve,
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        if approve { "refund" } else { "reject_refund" },
        "fee_refund",
        Some(&refund_id),
        None,
        Some(&serde_json::json!({ "approve": approve })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(processed)
}

#[server]
pub async fn fee_concessions(
    status: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<FeeConcessionItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::fees::list_concessions(
        &mut tx,
        context.institution.id,
        status.as_deref(),
        limit.unwrap_or(100),
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| FeeConcessionItem {
            id: row.id.to_string(),
            student_id: row.student_id.to_string(),
            student_name: row.student_name,
            admission_number: row.admission_number,
            name: row.name,
            kind: row.kind,
            rate_bp: row.rate_bp,
            fixed_minor: row.fixed_minor,
            scope: row.scope,
            status: row.status,
            valid_from: row.valid_from.map(|d| d.to_string()),
            valid_to: row.valid_to.map(|d| d.to_string()),
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn fee_concession_create(
    student_id: String,
    name: String,
    kind: String,
    rate_bp: Option<i32>,
    fixed_minor: Option<i64>,
    valid_from: Option<String>,
    valid_to: Option<String>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Create)).await?;
    let student = parse_id(&student_id)?;
    let from = valid_from
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| ServerFnError::new("invalid start date"))?;
    let to = valid_to
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| ServerFnError::new("invalid end date"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::fees::create_concession(
        &mut tx,
        context.institution.id,
        student,
        &name,
        &kind,
        rate_bp,
        fixed_minor,
        from,
        to,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        "fee_concession",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "student_id": student_id, "name": name, "kind": kind })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

/// Approves (applying it to open invoices) or rejects a concession. Returns
/// the amount discounted in paise.
#[server]
pub async fn fee_concession_decide(
    concession_id: String,
    approve: bool,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Approve)).await?;
    let id = parse_id(&concession_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let applied = campus_db::fees::decide_concession(
        &mut tx,
        context.institution.id,
        id,
        approve,
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        if approve { "approve" } else { "reject" },
        "fee_concession",
        Some(&concession_id),
        None,
        Some(&serde_json::json!({ "approve": approve, "applied_minor": applied })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(applied)
}

#[server]
pub async fn fee_cash_closings(limit: Option<i64>) -> Result<Vec<CashClosingItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows =
        campus_db::fees::list_cash_closings(&mut tx, context.institution.id, limit.unwrap_or(30))
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| CashClosingItem {
            id: row.id.to_string(),
            business_date: row.business_date.to_string(),
            opening_minor: row.opening_minor,
            collections_minor: row.collections_minor,
            refunds_minor: row.refunds_minor,
            closing_minor: row.closing_minor,
            counted_minor: row.counted_minor,
            variance_minor: row.variance_minor,
            closed_by_name: row.closed_by_name,
            closed_at: row.closed_at.map(|d| d.to_rfc3339()),
            notes: row.notes,
        })
        .collect())
}

#[server]
pub async fn fee_cash_close(
    date: String,
    counted_minor: Option<i64>,
    notes: Option<String>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Approve)).await?;
    let day = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid date"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::fees::close_cash_day(
        &mut tx,
        context.institution.id,
        day,
        counted_minor,
        notes.as_deref(),
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "close",
        "cash_closing",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "date": date, "counted_minor": counted_minor })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn fee_structures() -> Result<Vec<FeeStructureItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::fees::list_structures(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let components: Vec<FeeComponentItem> =
                serde_json::from_value(row.components).unwrap_or_default();
            let total_minor = components.iter().map(|c| c.amount_minor).sum();
            FeeStructureItem {
                id: row.id.to_string(),
                name: row.name,
                category: row.category,
                program_id: row.program_id.map(|id| id.to_string()),
                program_name: row.program_name,
                academic_year_id: row.academic_year_id.map(|id| id.to_string()),
                components,
                total_minor,
                is_active: row.is_active,
                invoices: row.invoices,
            }
        })
        .collect())
}

#[server]
pub async fn fee_structure_create(
    name: String,
    category: Option<String>,
    program_id: Option<String>,
    components: Vec<FeeComponentItem>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Create)).await?;
    let program = program_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerFnError::new("invalid programme"))?;
    let parsed = components
        .into_iter()
        .map(|component| campus_db::fees::StructureComponent {
            name: component.name,
            amount_minor: component.amount_minor,
        })
        .collect::<Vec<_>>();
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let id = campus_db::fees::create_structure(
        &mut tx,
        context.institution.id,
        &name,
        category.as_deref(),
        program,
        None,
        &parsed,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "create",
        "fee_structure",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "name": name })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

/// Generates invoices for every eligible student and returns how many.
#[server]
pub async fn fee_structure_generate(
    structure_id: String,
    due_on: String,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::Create)).await?;
    let structure = parse_id(&structure_id)?;
    let due = chrono::NaiveDate::parse_from_str(&due_on, "%Y-%m-%d")
        .map_err(|_| ServerFnError::new("invalid due date"))?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let created = campus_db::fees::generate_invoices(
        &mut tx,
        context.institution.id,
        structure,
        due,
        context.user.id,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "generate",
        "fee_invoice",
        Some(&structure_id),
        None,
        Some(&serde_json::json!({ "created": created, "due_on": due_on })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(created)
}

#[server]
pub async fn fee_invoice_lines(invoice_id: String) -> Result<Vec<InvoiceLineItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Fees, Action::View)).await?;
    let invoice = parse_id(&invoice_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::fees::list_invoice_lines(&mut tx, context.institution.id, invoice)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| InvoiceLineItem {
            id: row.id.to_string(),
            name: row.name,
            base_minor: row.base_minor,
            concession_minor: row.concession_minor,
            tax_minor: row.tax_minor,
            total_minor: row.total_minor,
        })
        .collect())
}

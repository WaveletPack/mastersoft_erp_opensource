//! Core data server functions: dashboard, students, master data, fees,
//! attendance, examinations, notifications and audit.

use dioxus::prelude::*;

use crate::dto::*;
use crate::server_fns::api_err;

// ------------------------------------------------------------------ helpers

#[cfg(feature = "server")]
pub(crate) async fn tenant_tx(
    context: &crate::server::auth::AuthContext,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, ServerFnError> {
    use crate::server::state;
    let app = state::state().await?;
    app.db
        .begin_tenant(context.institution.id)
        .await
        .map_err(api_err)
}

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid identifier"))
}

#[cfg(feature = "server")]
fn parse_opt_id(value: Option<String>) -> Result<Option<uuid::Uuid>, ServerFnError> {
    value.as_deref().map(parse_id).transpose()
}

// ---------------------------------------------------------------- dashboard

#[server]
pub async fn dashboard_summary() -> Result<DashboardSummary, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Dashboard, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let data = campus_db::dashboard::summary(&mut tx, context.institution.id, context.user.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(DashboardSummary {
        students_total: data.students_total,
        students_active: data.students_active,
        staff_total: data.staff_total,
        admissions_open: data.admissions_open,
        fee_billed_minor: data.fee_billed_minor,
        fee_collected_minor: data.fee_collected_minor,
        fee_outstanding_minor: data.fee_outstanding_minor,
        overdue_invoices: data.overdue_invoices,
        library_issued: data.library_issued,
        open_tickets: data.open_tickets,
        unread_notifications: data.unread_notifications,
        upcoming_exams: data.upcoming_exams,
        attendance_today_bp: data.attendance_today_bp,
        collection_trend: data
            .fee_trend
            .into_iter()
            .map(|(label, value)| TrendPoint { label, value })
            .collect(),
        admission_funnel: data
            .admission_funnel
            .into_iter()
            .map(|(stage, count)| FunnelStage { stage, count })
            .collect(),
        attendance_heatmap: data
            .attendance_heatmap
            .into_iter()
            .map(|(date, value)| HeatmapCell {
                date: date.format("%d %b").to_string(),
                value: value.unwrap_or(0),
            })
            .collect(),
        recent_activity: Vec::new(),
    })
}

// ----------------------------------------------------------------- students

#[server]
pub async fn students_list(
    query: StudentQuery,
) -> Result<ListResponse<StudentListItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let filter = campus_db::students::StudentFilter {
        query: query.query,
        status: query.status,
        program_id: parse_opt_id(query.program_id)?,
        section_id: parse_opt_id(query.section_id)?,
        batch_id: parse_opt_id(query.batch_id)?,
    };
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);
    let mut tx = tenant_tx(&context).await?;
    let (rows, total) = campus_db::students::list_students(
        &mut tx,
        context.institution.id,
        &filter,
        limit,
        offset,
        true,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(ListResponse::new(
        rows.into_iter()
            .map(|r| StudentListItem {
                id: r.id.to_string(),
                admission_number: r.admission_number,
                roll_number: r.roll_number,
                full_name: r.full_name,
                email: r.email,
                phone: r.phone,
                status: r.status,
                program_name: r.program_name,
                section_name: r.section_name,
                batch_name: r.batch_name,
                category: r.category,
                admitted_on: r.admitted_on,
            })
            .collect(),
        None,
        total,
    ))
}

#[server]
pub async fn student_get(id: String) -> Result<Option<StudentDetail>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let student_id = parse_id(&id)?;
    let mut tx = tenant_tx(&context).await?;
    let detail = campus_db::students::get_student(&mut tx, context.institution.id, student_id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(detail.map(|s| StudentDetail {
        id: s.id.to_string(),
        admission_number: s.admission_number,
        roll_number: s.roll_number,
        full_name: s.full_name,
        email: s.email,
        phone: s.phone,
        date_of_birth: s.date_of_birth,
        gender: s.gender,
        category: s.category,
        status: s.status,
        admitted_on: s.admitted_on,
        program_id: s.program_id.map(|id| id.to_string()),
        program_name: s.program_name,
        batch_name: s.batch_name,
        section_name: s.section_name,
        guardian_name: s.guardian_name,
        guardian_phone: s.guardian_phone,
        address: s.address,
        photo_url: s.photo_url,
    }))
}

#[server]
pub async fn student_create(input: NewStudentInput) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Create)).await?;
    if input.full_name.trim().is_empty() {
        return Err(ServerFnError::new("full name is required"));
    }
    let dob = input.date_of_birth;
    let mut tx = tenant_tx(&context).await?;
    let id = campus_db::students::create_student(
        &mut tx,
        context.institution.id,
        &campus_db::students::NewStudent {
            full_name: &input.full_name,
            admission_number: &input.admission_number,
            roll_number: input.roll_number.as_deref(),
            email: input.email.as_deref(),
            phone: input.phone.as_deref(),
            date_of_birth: dob,
            gender: input.gender.as_deref(),
            category: input.category.as_deref().unwrap_or("general"),
            program_id: parse_opt_id(input.program_id)?,
            batch_id: parse_opt_id(input.batch_id)?,
            section_id: parse_opt_id(input.section_id)?,
            admitted_on: chrono::Utc::now().date_naive(),
            guardian_name: input.guardian_name.as_deref().unwrap_or(""),
            guardian_phone: input.guardian_phone.as_deref().unwrap_or(""),
        },
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(id.to_string())
}

#[server]
pub async fn student_change_status(
    id: String,
    status: String,
    reason: String,
) -> Result<(), ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Update)).await?;
    let student_id = parse_id(&id)?;
    let mut tx = tenant_tx(&context).await?;
    campus_db::students::update_student_status(
        &mut tx,
        context.institution.id,
        student_id,
        &status,
        &reason,
        chrono::Utc::now().date_naive(),
        Some(context.user.id),
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "status_change",
        "student",
        Some(&student_id.to_string()),
        None,
        Some(&serde_json::json!({ "status": status, "reason": reason })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(())
}

#[server]
pub async fn student_lookup(query: Option<String>) -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let rows =
        campus_db::students::student_lookup(&mut tx, context.institution.id, query.as_deref(), 50)
            .await
            .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.label,
        })
        .collect())
}

// -------------------------------------------------------------- master data

#[server]
pub async fn master_programs() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Academic, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let rows = campus_db::academic::program_lookup(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.label,
        })
        .collect())
}

#[server]
pub async fn master_sections() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Academic, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let rows = campus_db::academic::section_lookup(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.label,
        })
        .collect())
}

#[server]
pub async fn master_subjects() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Academic, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let rows = campus_db::academic::subject_lookup(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.label,
        })
        .collect())
}

#[server]
pub async fn master_terms() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Academic, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let rows = campus_db::academic::list_terms(&mut tx, context.institution.id, None)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: format!("{} · {}", r.name, r.starts_on),
        })
        .collect())
}

#[server]
pub async fn master_academic_years() -> Result<Vec<LookupOption>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Academic, Action::View)).await?;
    let mut tx = tenant_tx(&context).await?;
    let rows = campus_db::academic::list_academic_years(&mut tx, context.institution.id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.label,
        })
        .collect())
}

/// Exports students (up to 5,000) as base64-encoded CSV.
#[server]
pub async fn students_export_csv(query: StudentQuery) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Export)).await?;
    let filter = campus_db::students::StudentFilter {
        query: query.query,
        status: query.status,
        program_id: parse_opt_id(query.program_id)?,
        section_id: parse_opt_id(query.section_id)?,
        batch_id: parse_opt_id(query.batch_id)?,
    };
    let mut tx = tenant_tx(&context).await?;
    let mut rows = Vec::new();
    let mut offset = 0i64;
    loop {
        let (page, _) = campus_db::students::list_students(
            &mut tx,
            context.institution.id,
            &filter,
            200,
            offset,
            false,
        )
        .await
        .map_err(api_err)?;
        let count = page.len() as i64;
        rows.extend(page);
        if count < 200 || rows.len() >= 5_000 {
            break;
        }
        offset += 200;
    }
    tx.commit().await.map_err(api_err)?;
    fn field(value: &str) -> String {
        if value.contains([',', '"', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    }
    let mut out = String::from(
        "admission_number,roll_number,full_name,email,phone,status,program,section,batch,category,admitted_on\n",
    );
    for r in rows {
        out.push_str(
            &[
                field(&r.admission_number),
                field(r.roll_number.as_deref().unwrap_or("")),
                field(&r.full_name),
                field(r.email.as_deref().unwrap_or("")),
                field(r.phone.as_deref().unwrap_or("")),
                field(&r.status),
                field(r.program_name.as_deref().unwrap_or("")),
                field(r.section_name.as_deref().unwrap_or("")),
                field(r.batch_name.as_deref().unwrap_or("")),
                field(&r.category),
                r.admitted_on.map(|d| d.to_string()).unwrap_or_default(),
            ]
            .join(","),
        );
        out.push('\n');
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(out))
}

/// Exports students (up to 5,000) as base64-encoded XLSX.
#[server]
pub async fn students_export_xlsx(query: StudentQuery) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Export)).await?;
    let filter = campus_db::students::StudentFilter {
        query: query.query,
        status: query.status,
        program_id: parse_opt_id(query.program_id)?,
        section_id: parse_opt_id(query.section_id)?,
        batch_id: parse_opt_id(query.batch_id)?,
    };
    let mut tx = tenant_tx(&context).await?;
    let mut rows = Vec::new();
    let mut offset = 0i64;
    loop {
        let (page, _) = campus_db::students::list_students(
            &mut tx,
            context.institution.id,
            &filter,
            200,
            offset,
            false,
        )
        .await
        .map_err(api_err)?;
        let count = page.len() as i64;
        rows.extend(page);
        if count < 200 || rows.len() >= 5_000 {
            break;
        }
        offset += 200;
    }
    tx.commit().await.map_err(api_err)?;

    let headers = [
        "Admission no",
        "Roll no",
        "Name",
        "Email",
        "Phone",
        "Status",
        "Program",
        "Section",
        "Batch",
        "Category",
        "Admitted on",
    ];
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet.set_name("Students").map_err(api_err)?;
    let header_format = rust_xlsxwriter::Format::new().set_bold();
    for (col, header) in headers.iter().enumerate() {
        worksheet
            .write_string_with_format(0, col as u16, *header, &header_format)
            .map_err(api_err)?;
    }
    for (row_index, r) in rows.iter().enumerate() {
        let row = row_index as u32 + 1;
        let values = [
            r.admission_number.clone(),
            r.roll_number.clone().unwrap_or_default(),
            r.full_name.clone(),
            r.email.clone().unwrap_or_default(),
            r.phone.clone().unwrap_or_default(),
            r.status.clone(),
            r.program_name.clone().unwrap_or_default(),
            r.section_name.clone().unwrap_or_default(),
            r.batch_name.clone().unwrap_or_default(),
            r.category.clone(),
            r.admitted_on.map(|d| d.to_string()).unwrap_or_default(),
        ];
        for (col, value) in values.iter().enumerate() {
            worksheet
                .write_string(row, col as u16, value)
                .map_err(api_err)?;
        }
    }
    worksheet.set_column_width(2, 28).map_err(api_err)?;
    worksheet.set_column_width(3, 32).map_err(api_err)?;
    let path = std::env::temp_dir().join(format!(
        "campusrs-export-{}.xlsx",
        uuid::Uuid::new_v4().simple()
    ));
    workbook.save(&path).map_err(api_err)?;
    let bytes = tokio::fs::read(&path).await.map_err(api_err)?;
    let _ = tokio::fs::remove_file(&path).await;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Bulk-imports students from CSV text with a header row. Required columns:
/// `full_name`, `admission_number`. Optional: `email`, `phone`, `category`.
/// Existing admission numbers are skipped, not overwritten.
#[server]
pub async fn students_import_csv(text: String) -> Result<ImportReport, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Import)).await?;
    if text.len() > 2 * 1024 * 1024 {
        return Err(ServerFnError::new("CSV is limited to 2 MB"));
    }
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers = reader.headers().map_err(api_err)?.clone();
    let index = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let name_col =
        index("full_name").ok_or_else(|| ServerFnError::new("missing full_name column"))?;
    let admission_col = index("admission_number")
        .ok_or_else(|| ServerFnError::new("missing admission_number column"))?;
    let email_col = index("email");
    let phone_col = index("phone");
    let category_col = index("category");

    let mut report = ImportReport::default();
    let mut tx = tenant_tx(&context).await?;
    for (row_index, record) in reader.records().enumerate() {
        let row = record.map_err(api_err)?;
        let row_number = row_index + 2;
        if row_index >= 5_000 {
            report.errors.push("import capped at 5000 rows".into());
            break;
        }
        let full_name = row.get(name_col).unwrap_or("").trim();
        let admission_number = row.get(admission_col).unwrap_or("").trim();
        if full_name.is_empty() || admission_number.is_empty() {
            report.errors.push(format!(
                "row {row_number}: full_name and admission_number are required"
            ));
            continue;
        }
        let email = email_col
            .and_then(|c| row.get(c))
            .map(str::trim)
            .filter(|v| !v.is_empty());
        let phone = phone_col
            .and_then(|c| row.get(c))
            .map(str::trim)
            .filter(|v| !v.is_empty());
        let category = category_col
            .and_then(|c| row.get(c))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("general");
        let inserted: Option<(uuid::Uuid,)> = sqlx::query_as(
            r#"INSERT INTO students
                 (institution_id, full_name, admission_number, email, phone, category, admitted_on)
               VALUES ($1,$2,$3,$4,$5,$6,CURRENT_DATE)
               ON CONFLICT (institution_id, admission_number) DO NOTHING
               RETURNING id"#,
        )
        .bind(context.institution.id)
        .bind(full_name)
        .bind(admission_number)
        .bind(email)
        .bind(phone)
        .bind(category)
        .fetch_optional(&mut *tx)
        .await
        .map_err(api_err)?;
        if inserted.is_some() {
            report.created += 1;
        } else {
            report.skipped += 1;
        }
    }
    tx.commit().await.map_err(api_err)?;
    Ok(report)
}

#[server]
pub async fn student_consents(student_id: String) -> Result<Vec<ConsentItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&student_id)?;
    let mut tx = tenant_tx(&context).await?;
    let rows = campus_db::privacy::list_consents(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| ConsentItem {
            id: row.id.to_string(),
            purpose: row.purpose,
            granted: row.granted,
            notes: row.notes,
            recorded_at: row.recorded_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn student_consent_record(
    student_id: String,
    purpose: String,
    granted: bool,
    notes: Option<String>,
) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Update)).await?;
    let id = parse_id(&student_id)?;
    let mut tx = tenant_tx(&context).await?;
    let consent = campus_db::privacy::record_consent(
        &mut tx,
        context.institution.id,
        id,
        &purpose,
        granted,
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
        "record",
        "consent",
        Some(&consent.to_string()),
        None,
        Some(&serde_json::json!({ "purpose": purpose, "granted": granted })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(consent.to_string())
}

/// The student's personal data as a JSON document.
#[server]
pub async fn student_data_export(student_id: String) -> Result<String, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&student_id)?;
    let mut tx = tenant_tx(&context).await?;
    let export = campus_db::privacy::export_student_data(&mut tx, context.institution.id, id)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    serde_json::to_string_pretty(&export).map_err(|_| ServerFnError::new("export failed"))
}

/// Hard-deletes long-soft-deleted students (administrators only).
#[server]
pub async fn retention_purge(older_than_days: i32) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Institution, Action::Manage)).await?;
    let mut tx = tenant_tx(&context).await?;
    let purged = campus_db::privacy::purge_soft_deleted_students(
        &mut tx,
        context.institution.id,
        older_than_days,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "purge",
        "student",
        None,
        None,
        Some(&serde_json::json!({ "older_than_days": older_than_days, "purged": purged })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(purged as i64)
}

#[server]
pub async fn student_promote(
    student_ids: Vec<String>,
    section_id: String,
) -> Result<i64, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Update)).await?;
    let section = parse_id(&section_id)?;
    let ids = student_ids
        .iter()
        .map(|value| parse_id(value))
        .collect::<Result<Vec<_>, _>>()?;
    let mut tx = tenant_tx(&context).await?;
    let changed =
        campus_db::students::promote_students(&mut tx, context.institution.id, &ids, section)
            .await
            .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "promote",
        "student",
        None,
        None,
        Some(&serde_json::json!({ "students": ids.len(), "changed": changed, "section_id": section_id })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(changed as i64)
}

#[server]
pub async fn student_transfer(
    student_id: String,
    program_id: Option<String>,
    section_id: Option<String>,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::Update)).await?;
    let student = parse_id(&student_id)?;
    let program = program_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(parse_id)
        .transpose()?;
    let section = section_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(parse_id)
        .transpose()?;
    let mut tx = tenant_tx(&context).await?;
    campus_db::students::transfer_student(
        &mut tx,
        context.institution.id,
        student,
        program,
        section,
    )
    .await
    .map_err(api_err)?;
    campus_db::auth::write_audit(
        &mut tx,
        context.institution.id,
        Some(context.user.id),
        context.impersonated_by,
        "transfer",
        "student",
        Some(&student_id),
        None,
        Some(&serde_json::json!({ "program_id": program_id, "section_id": section_id })),
        None,
        None,
    )
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(true)
}

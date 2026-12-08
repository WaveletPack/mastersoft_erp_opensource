//! Report builder service: saved filters and CSV execution.

use uuid::Uuid;

use campus_db::reports as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::SavedReport;
use crate::error::{ApiError, ApiResult};
use crate::server::request;

pub async fn saved() -> ApiResult<Vec<SavedReport>> {
    let mut scope = request::scope(Permission::view(Module::Reports)).await?;
    let rows = repo::list(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| SavedReport {
            id: r.id.to_string(),
            name: r.name,
            module: r.module,
            filters: r.filters,
            columns: r
                .columns
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            is_shared: r.is_shared,
        })
        .collect())
}

pub async fn save(name: String, module: String, filters: serde_json::Value) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Reports, Action::Create)).await?;
    let id = repo::save(
        &mut scope.tx,
        scope.ctx.institution.id,
        scope.ctx.user.id,
        &name,
        &module,
        &filters,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn delete(id: String) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Reports, Action::Delete)).await?;
    let id = Uuid::parse_str(&id).map_err(|_| ApiError::validation("id", "invalid id"))?;
    let removed = repo::delete(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(removed)
}

/// Runs a module report and returns base64-encoded CSV.
pub async fn run_csv(module: String, query: Option<String>) -> ApiResult<String> {
    use base64::Engine;
    let mut scope = request::scope(Permission::view(Module::Reports)).await?;
    let csv = repo::run_csv(
        &mut scope.tx,
        scope.ctx.institution.id,
        &module,
        query.as_deref(),
    )
    .await?;
    let rows = csv.lines().count().saturating_sub(1);
    repo::record_run(
        &mut scope.tx,
        scope.ctx.institution.id,
        &module,
        "csv",
        rows,
        scope.ctx.user.id,
    )
    .await?;
    scope.commit().await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(csv))
}

/// Records a finished export in its own tenant transaction.
async fn record_export(module: &str, format: &str, rows: usize) -> ApiResult<()> {
    let mut scope = request::scope(Permission::view(Module::Reports)).await?;
    repo::record_run(
        &mut scope.tx,
        scope.ctx.institution.id,
        module,
        format,
        rows,
        scope.ctx.user.id,
    )
    .await?;
    scope.commit().await?;
    Ok(())
}

pub async fn report_runs(limit: Option<i64>) -> ApiResult<Vec<crate::dto::ReportRunItem>> {
    let mut scope = request::scope(Permission::view(Module::Reports)).await?;
    let rows =
        repo::list_runs(&mut scope.tx, scope.ctx.institution.id, limit.unwrap_or(30)).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| crate::dto::ReportRunItem {
            id: row.id.to_string(),
            module: row.module,
            format: row.format,
            status: row.status,
            row_count: row.row_count,
            created_at: row.created_at.to_rfc3339(),
            created_by_name: row.created_by_name,
        })
        .collect())
}

use campus_db::directory::{DirectoryRecord, export as directory_export};

/// Directory rows for a module filtered by a case-insensitive term.
async fn filtered(module: &str, query: Option<&str>) -> ApiResult<Vec<DirectoryRecord>> {
    let mut scope = request::scope(Permission::view(Module::Reports)).await?;
    let records = directory_export(&mut scope.tx, scope.ctx.institution.id, module, 5_000).await?;
    scope.commit().await?;
    let needle = query.map(|q| q.to_lowercase()).filter(|q| !q.is_empty());
    Ok(match needle {
        None => records,
        Some(needle) => records
            .into_iter()
            .filter(|r| {
                format!(
                    "{} {} {}",
                    r.title.to_lowercase(),
                    r.subtitle.to_lowercase(),
                    r.status.to_lowercase()
                )
                .contains(&needle)
            })
            .collect(),
    })
}

/// Excel export of a module report.
pub async fn run_xlsx(module: String, query: Option<String>) -> ApiResult<String> {
    use base64::Engine;
    use rust_xlsxwriter::{Format, Workbook};
    let rows = filtered(&module, query.as_deref()).await?;
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Report")
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let header = Format::new().set_bold();
    for (col, label) in ["Id", "Title", "Subtitle", "Status"].iter().enumerate() {
        sheet
            .write_string_with_format(0, col as u16, *label, &header)
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    for (index, record) in rows.iter().enumerate() {
        let row = index as u32 + 1;
        for (col, value) in [
            record.id.to_string(),
            record.title.clone(),
            record.subtitle.clone(),
            record.status.clone(),
        ]
        .iter()
        .enumerate()
        {
            sheet
                .write_string(row, col as u16, value)
                .map_err(|e| ApiError::internal(e.to_string()))?;
        }
    }
    sheet
        .set_column_width(1, 30)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    sheet
        .set_column_width(2, 40)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let path = std::env::temp_dir().join(format!(
        "campus-report-{}.xlsx",
        uuid::Uuid::new_v4().simple()
    ));
    workbook
        .save(&path)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let bytes = tokio::fs::read(&path).await?;
    let _ = tokio::fs::remove_file(&path).await;
    record_export(&module, "xlsx", rows.len()).await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Single-page PDF export (first 45 rows) of a module report.
pub async fn run_pdf(module: String, query: Option<String>) -> ApiResult<String> {
    use crate::server::documents::PdfBuilder;
    use base64::Engine;
    let rows = filtered(&module, query.as_deref()).await?;
    let mut pdf = PdfBuilder::new();
    pdf.text(50.0, 800.0, 16.0, true, "CampusRS report");
    pdf.text(
        50.0,
        782.0,
        9.0,
        false,
        &format!("Module: {module} · {} rows", rows.len()),
    );
    pdf.rule(50.0, 774.0, 545.0, 0.5);
    let mut y = 752.0;
    for record in rows.iter().take(45) {
        pdf.text(
            50.0,
            y,
            8.0,
            true,
            &record.title.chars().take(40).collect::<String>(),
        );
        pdf.text(
            300.0,
            y,
            8.0,
            false,
            &record.subtitle.chars().take(45).collect::<String>(),
        );
        pdf.text(
            500.0,
            y,
            8.0,
            false,
            &record.status.chars().take(10).collect::<String>(),
        );
        y -= 14.0;
        if y < 70.0 {
            break;
        }
    }
    if rows.len() > 45 {
        pdf.text(
            50.0,
            60.0,
            8.0,
            false,
            "Truncated to the first 45 rows; use CSV or XLSX for the full set.",
        );
    }
    record_export(&module, "pdf", rows.len()).await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf.build()))
}

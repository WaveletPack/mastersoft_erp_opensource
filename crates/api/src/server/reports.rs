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
    scope.commit().await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(csv))
}

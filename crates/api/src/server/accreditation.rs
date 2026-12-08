//! Accreditation service.

use uuid::Uuid;

use campus_db::accreditation as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{AccreditationDataItem, AccreditationFrameworkItem};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

pub async fn frameworks() -> ApiResult<Vec<AccreditationFrameworkItem>> {
    let mut scope = request::scope(Permission::view(Module::Accreditation)).await?;
    let rows = repo::list_frameworks(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|f| AccreditationFrameworkItem {
            id: f.id.to_string(),
            name: f.name,
            version: f.version,
            is_active: f.is_active,
            entries: f.entries,
        })
        .collect())
}

pub async fn data(framework_id: &str) -> ApiResult<Vec<AccreditationDataItem>> {
    let mut scope = request::scope(Permission::view(Module::Accreditation)).await?;
    let framework = parse_id(framework_id, "framework_id")?;
    let rows = repo::list_data(&mut scope.tx, scope.ctx.institution.id, framework).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|d| AccreditationDataItem {
            id: d.id.to_string(),
            section: d.section,
            metric: d.metric,
            academic_year: d.academic_year,
            value: d.value,
            verified: d.verified,
            collected_at: d.collected_at.to_rfc3339(),
        })
        .collect())
}

pub async fn save(
    framework_id: String,
    section: String,
    metric: String,
    academic_year_id: Option<String>,
    value: String,
) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Accreditation, Action::Create)).await?;
    let framework = parse_id(&framework_id, "framework_id")?;
    let year = academic_year_id
        .as_deref()
        .map(|v| parse_id(v, "academic_year_id"))
        .transpose()?;
    let parsed: serde_json::Value = serde_json::from_str(&value)
        .map_err(|_| ApiError::validation("value", "must be valid JSON"))?;
    let id = repo::upsert_data(
        &mut scope.tx,
        scope.ctx.institution.id,
        framework,
        &section,
        &metric,
        year,
        &parsed,
        Some(scope.ctx.user.id),
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn delete(id: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Accreditation, Action::Delete)).await?;
    let id = parse_id(id, "id")?;
    let removed = repo::delete_data(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(removed)
}

pub async fn verify(id: &str, verified: bool) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Accreditation, Action::Approve)).await?;
    let id = parse_id(id, "id")?;
    let changed = repo::set_verified(&mut scope.tx, scope.ctx.institution.id, id, verified).await?;
    scope.commit().await?;
    Ok(changed)
}

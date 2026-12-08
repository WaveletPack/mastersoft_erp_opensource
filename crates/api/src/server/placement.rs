//! Placement service.

use uuid::Uuid;

use campus_db::placement as repo;
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{PlacementApplicationItem, PlacementDriveItem};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

pub async fn drives() -> ApiResult<Vec<PlacementDriveItem>> {
    let mut scope = request::scope(Permission::view(Module::Placement)).await?;
    let rows = repo::list_drives(&mut scope.tx, scope.ctx.institution.id, 100).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|d| PlacementDriveItem {
            id: d.id.to_string(),
            title: d.title,
            company_name: d.company_name,
            drive_date: d.drive_date,
            status: d.status,
            applications: d.applications,
            offers: d.offers,
        })
        .collect())
}

pub async fn applications(drive_id: &str) -> ApiResult<Vec<PlacementApplicationItem>> {
    let mut scope = request::scope(Permission::view(Module::Placement)).await?;
    let drive =
        Uuid::parse_str(drive_id).map_err(|_| ApiError::validation("drive_id", "invalid id"))?;
    let rows = repo::list_applications(&mut scope.tx, scope.ctx.institution.id, drive).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|a| PlacementApplicationItem {
            id: a.id.to_string(),
            student_name: a.student_name,
            admission_number: a.admission_number,
            status: a.status,
            current_round: a.current_round,
            offer_minor: a.offer_minor,
            applied_at: a.applied_at.to_rfc3339(),
        })
        .collect())
}

pub async fn update_application(
    id: &str,
    status: &str,
    round: Option<String>,
    offer_minor: Option<i64>,
) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Placement, Action::Update)).await?;
    let application = Uuid::parse_str(id).map_err(|_| ApiError::validation("id", "invalid id"))?;
    let changed = repo::update_application(
        &mut scope.tx,
        scope.ctx.institution.id,
        application,
        status,
        round.as_deref(),
        offer_minor,
    )
    .await?;
    scope.commit().await?;
    Ok(changed)
}

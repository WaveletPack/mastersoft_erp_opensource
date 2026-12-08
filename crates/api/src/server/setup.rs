//! Academic setup service: generic master-data listing and creation.

use std::collections::BTreeMap;

use campus_db::academic as repo;
use campus_domain::rbac::{Action, Module, Permission};
use uuid::Uuid;

use crate::dto::{LookupOption, SetupRow};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn required(values: &BTreeMap<String, String>, key: &str) -> ApiResult<String> {
    values
        .get(key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::validation(key, "required"))
}

fn optional(values: &BTreeMap<String, String>, key: &str) -> Option<String> {
    values
        .get(key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn parse_uuid(values: &BTreeMap<String, String>, key: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(&required(values, key)?).map_err(|_| ApiError::validation(key, "invalid id"))
}

fn parse_number<T: std::str::FromStr>(
    values: &BTreeMap<String, String>,
    key: &str,
) -> ApiResult<T> {
    required(values, key)?
        .parse()
        .map_err(|_| ApiError::validation(key, "invalid number"))
}

fn parse_date(values: &BTreeMap<String, String>, key: &str) -> ApiResult<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(&required(values, key)?, "%Y-%m-%d")
        .map_err(|_| ApiError::validation(key, "use YYYY-MM-DD"))
}

pub async fn rows(kind: &str) -> ApiResult<Vec<SetupRow>> {
    let mut scope = request::scope(Permission::view(Module::Academic)).await?;
    let tenant = scope.ctx.institution.id;
    let rows = match kind {
        "department" => repo::list_departments(&mut scope.tx, tenant)
            .await?
            .into_iter()
            .map(|r| SetupRow {
                id: r.id.to_string(),
                primary: r.name,
                secondary: r.code,
                meta: String::new(),
            })
            .collect(),
        "program" => repo::list_programs(&mut scope.tx, tenant)
            .await?
            .into_iter()
            .map(|r| SetupRow {
                id: r.id.to_string(),
                primary: r.name,
                secondary: r.code,
                meta: r.level,
            })
            .collect(),
        "subject" => repo::list_subjects(&mut scope.tx, tenant)
            .await?
            .into_iter()
            .map(|r| SetupRow {
                id: r.id.to_string(),
                primary: r.name,
                secondary: r.code,
                meta: format!("{} credits", r.credits),
            })
            .collect(),
        "section" => repo::list_sections(&mut scope.tx, tenant)
            .await?
            .into_iter()
            .map(|r| SetupRow {
                id: r.id.to_string(),
                primary: r.name,
                secondary: r.batch_id.to_string(),
                meta: format!("capacity {}", r.capacity),
            })
            .collect(),
        "holiday" => repo::list_holidays(&mut scope.tx, tenant)
            .await?
            .into_iter()
            .map(|r| SetupRow {
                id: r.id.to_string(),
                primary: r.name,
                secondary: r.holiday_on.to_string(),
                meta: r.kind,
            })
            .collect(),
        _ => return Err(ApiError::validation("kind", "unknown setup kind")),
    };
    scope.commit().await?;
    Ok(rows)
}

pub async fn create(kind: &str, values: Vec<(String, String)>) -> ApiResult<String> {
    let map: BTreeMap<String, String> = values.into_iter().collect();
    let mut scope = request::scope(Permission::new(Module::Academic, Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let id = match kind {
        "department" => {
            repo::create_department(
                &mut scope.tx,
                tenant,
                &required(&map, "name")?,
                &required(&map, "code")?,
            )
            .await?
        }
        "program" => {
            let department = parse_uuid(&map, "department_id")?;
            let duration: i16 = parse_number(&map, "duration_terms")?;
            let credits: i32 = parse_number(&map, "credits_required")?;
            repo::create_program(
                &mut scope.tx,
                tenant,
                department,
                &required(&map, "name")?,
                &required(&map, "code")?,
                optional(&map, "level")
                    .as_deref()
                    .unwrap_or("undergraduate"),
                duration,
                credits,
            )
            .await?
        }
        "subject" => {
            let credits: i16 = parse_number(&map, "credits")?;
            let program = optional(&map, "program_id")
                .map(|value| Uuid::parse_str(&value))
                .transpose()
                .map_err(|_| ApiError::validation("program_id", "invalid id"))?;
            repo::create_subject(
                &mut scope.tx,
                tenant,
                program,
                &required(&map, "name")?,
                &required(&map, "code")?,
                credits,
                optional(&map, "subject_type").as_deref().unwrap_or("core"),
            )
            .await?
        }
        "section" => {
            let batch = parse_uuid(&map, "batch_id")?;
            let capacity: i32 = parse_number(&map, "capacity")?;
            repo::create_section(
                &mut scope.tx,
                tenant,
                batch,
                &required(&map, "name")?,
                capacity,
            )
            .await?
        }
        "holiday" => {
            let date = parse_date(&map, "holiday_on")?;
            repo::create_holiday(
                &mut scope.tx,
                tenant,
                &required(&map, "name")?,
                date,
                optional(&map, "kind").as_deref().unwrap_or("public"),
            )
            .await?
        }
        _ => return Err(ApiError::validation("kind", "unknown setup kind")),
    };
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        &format!("setup_{kind}"),
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({ "values": map })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn departments() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Academic)).await?;
    let rows = repo::list_departments(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.name,
        })
        .collect())
}

pub async fn batches() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Academic)).await?;
    let rows = repo::list_batches(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| LookupOption {
            id: r.id.to_string(),
            label: r.name,
        })
        .collect())
}

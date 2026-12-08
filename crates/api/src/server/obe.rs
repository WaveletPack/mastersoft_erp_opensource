//! OBE service: outcomes, mapping matrix and PO attainment summary.

use std::collections::BTreeMap;

use uuid::Uuid;

use campus_db::obe as repo;
use campus_domain::BasisPoints;
use campus_domain::obe::{CoPoMapping, po_attainment};
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    ObeAttainmentItem, ObeMappingItem, ObeOutcomeItem, ObeOutcomeSet, ObePoAttainmentItem,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

pub async fn outcomes(
    program_id: Option<String>,
    subject_id: Option<String>,
) -> ApiResult<ObeOutcomeSet> {
    let mut scope = request::scope(Permission::view(Module::Obe)).await?;
    let tenant = scope.ctx.institution.id;
    let program = program_id
        .as_deref()
        .map(|v| parse_id(v, "program_id"))
        .transpose()?;
    let subject = subject_id
        .as_deref()
        .map(|v| parse_id(v, "subject_id"))
        .transpose()?;
    let pos = repo::list_program_outcomes(&mut scope.tx, tenant, program).await?;
    let cos = repo::list_course_outcomes(&mut scope.tx, tenant, subject).await?;
    scope.commit().await?;
    Ok(ObeOutcomeSet {
        program_outcomes: pos
            .into_iter()
            .map(|p| ObeOutcomeItem {
                id: p.id.to_string(),
                code: p.code,
                statement: p.statement,
            })
            .collect(),
        course_outcomes: cos
            .into_iter()
            .map(|c| ObeOutcomeItem {
                id: c.id.to_string(),
                code: c.code,
                statement: c.statement,
            })
            .collect(),
    })
}

pub async fn mappings(subject_id: &str) -> ApiResult<Vec<ObeMappingItem>> {
    let mut scope = request::scope(Permission::view(Module::Obe)).await?;
    let subject = parse_id(subject_id, "subject_id")?;
    let rows = repo::list_mappings(&mut scope.tx, scope.ctx.institution.id, subject).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|m| ObeMappingItem {
            course_outcome_id: m.course_outcome_id.to_string(),
            program_outcome_id: m.program_outcome_id.to_string(),
            level: m.level,
        })
        .collect())
}

pub async fn set_mapping(co_id: &str, po_id: &str, level: i16) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Obe, Action::Update)).await?;
    let co = parse_id(co_id, "course_outcome_id")?;
    let po = parse_id(po_id, "program_outcome_id")?;
    let changed = repo::set_mapping(&mut scope.tx, scope.ctx.institution.id, co, po, level).await?;
    scope.commit().await?;
    Ok(changed)
}

pub async fn attainment(
    subject_id: &str,
    term_id: Option<String>,
) -> ApiResult<Vec<ObeAttainmentItem>> {
    let mut scope = request::scope(Permission::view(Module::Obe)).await?;
    let subject = parse_id(subject_id, "subject_id")?;
    let term = term_id
        .as_deref()
        .map(|v| parse_id(v, "term_id"))
        .transpose()?;
    let rows =
        repo::list_attainment(&mut scope.tx, scope.ctx.institution.id, subject, term).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|a| ObeAttainmentItem {
            course_outcome_id: a.course_outcome_id.to_string(),
            attainment_bp: a.attainment_bp,
        })
        .collect())
}

pub async fn save_attainment(term_id: &str, co_id: &str, attainment_bp: i32) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Obe, Action::Update)).await?;
    let tenant = scope.ctx.institution.id;
    let term = parse_id(term_id, "term_id")?;
    let co = parse_id(co_id, "course_outcome_id")?;
    let subject: Option<(Uuid,)> = sqlx::query_as(
        "SELECT subject_id FROM obe_course_outcomes WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(co)
    .fetch_optional(&mut *scope.tx)
    .await
    .map_err(ApiError::from)?;
    let (subject,) = subject.ok_or(ApiError::NotFound)?;
    let id =
        repo::upsert_attainment(&mut scope.tx, tenant, term, subject, co, attainment_bp).await?;
    scope.commit().await?;
    Ok(id.to_string())
}

/// Computes PO attainment from the current mappings and CO attainment.
pub async fn po_summary(
    subject_id: &str,
    term_id: Option<String>,
) -> ApiResult<Vec<ObePoAttainmentItem>> {
    let mut scope = request::scope(Permission::view(Module::Obe)).await?;
    let tenant = scope.ctx.institution.id;
    let subject = parse_id(subject_id, "subject_id")?;
    let term = term_id
        .as_deref()
        .map(|v| parse_id(v, "term_id"))
        .transpose()?;
    let mappings = repo::list_mappings(&mut scope.tx, tenant, subject).await?;
    let attainment = repo::list_attainment(&mut scope.tx, tenant, subject, term).await?;
    let pos = repo::list_program_outcomes(&mut scope.tx, tenant, None).await?;
    scope.commit().await?;

    let co_scores: BTreeMap<String, BasisPoints> = attainment
        .into_iter()
        .map(|a| {
            (
                a.course_outcome_id.to_string(),
                BasisPoints::new(a.attainment_bp.clamp(0, 10_000)),
            )
        })
        .collect();
    let domain_mappings: Vec<CoPoMapping> = mappings
        .iter()
        .map(|m| CoPoMapping {
            course_outcome: m.course_outcome_id.to_string(),
            program_outcome: m.program_outcome_id.to_string(),
            level: u8::try_from(m.level).unwrap_or(1),
        })
        .collect();
    let result = po_attainment(&domain_mappings, &co_scores);
    Ok(pos
        .into_iter()
        .filter_map(|p| {
            result
                .get(&p.id.to_string())
                .map(|score| ObePoAttainmentItem {
                    program_outcome_id: p.id.to_string(),
                    program_outcome_code: p.code,
                    attainment_bp: score.get(),
                })
        })
        .collect())
}

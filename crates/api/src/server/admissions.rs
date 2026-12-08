//! Admissions service: merit generation, offers and admission confirmation.

use uuid::Uuid;

use campus_db::admissions as repo;
use campus_domain::BasisPoints;
use campus_domain::admissions::{
    Applicant, MeritWeights, ReservationCategory, SeatMatrix, rank_merit,
};
use campus_domain::rbac::{Action, Module, Permission};

use crate::dto::{
    AdmissionCycleItem, ApplicantItem, ApplicationFieldInput, ApplicationFieldItem, ListResponse,
    SeatCategoryCount, SeatMatrixItem,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

fn category(value: &str) -> ReservationCategory {
    match value.to_ascii_lowercase().as_str() {
        "ews" => ReservationCategory::Ews,
        "obc" => ReservationCategory::Obc,
        "sc" => ReservationCategory::Sc,
        "st" => ReservationCategory::St,
        "pwd" => ReservationCategory::Pwd,
        _ => ReservationCategory::General,
    }
}

pub async fn cycles() -> ApiResult<Vec<AdmissionCycleItem>> {
    let mut scope = request::scope(Permission::view(Module::Admissions)).await?;
    let rows = repo::list_cycles(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|c| AdmissionCycleItem {
            id: c.id.to_string(),
            name: c.name,
            program_name: c.program_name,
            academic_year: c.academic_year,
            opens_on: c.opens_on,
            closes_on: c.closes_on,
            status: c.status,
            applicant_count: c.applicant_count,
        })
        .collect())
}

pub async fn applicants(
    cycle_id: &str,
    query: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> ApiResult<ListResponse<ApplicantItem>> {
    let mut scope = request::scope(Permission::view(Module::Admissions)).await?;
    let cycle = parse_id(cycle_id, "cycle_id")?;
    let (rows, total) = repo::list_applicants(
        &mut scope.tx,
        scope.ctx.institution.id,
        cycle,
        query.as_deref(),
        status.as_deref(),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await?;
    scope.commit().await?;
    Ok(ListResponse::new(
        rows.into_iter()
            .map(|a| ApplicantItem {
                id: a.id.to_string(),
                application_no: a.application_no,
                full_name: a.full_name,
                email: a.email,
                category: a.category,
                status: a.status,
                academic_bp: a.academic_bp,
                entrance_score: a.entrance_score,
                interview_score: a.interview_score,
                merit_score_bp: a.merit_score_bp,
                merit_rank: a.merit_rank,
                custom_fields: a
                    .custom_fields
                    .as_object()
                    .map(|fields| {
                        fields
                            .iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect(),
        None,
        Some(total),
    ))
}

/// Ranks applicants by the cycle's configured weights and stores the merit
/// list. Returns the number of applicants ranked.
pub async fn generate_merit(cycle_id: &str) -> ApiResult<i64> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Approve)).await?;
    let tenant = scope.ctx.institution.id;
    let cycle = parse_id(cycle_id, "cycle_id")?;
    let rules = repo::merit_rules(&mut scope.tx, tenant, cycle).await?;
    let weight = |key: &str, default: i32| {
        rules
            .get(key)
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or(default)
    };
    let weights = MeritWeights {
        academic: BasisPoints::new(weight("academic", 4_000)),
        entrance: BasisPoints::new(weight("entrance", 4_000)),
        interview: BasisPoints::new(weight("interview", 2_000)),
    };
    weights.validate()?;
    let candidates = repo::merit_candidates(&mut scope.tx, tenant, cycle).await?;
    if candidates.is_empty() {
        return Err(ApiError::validation("cycle", "no eligible applicants"));
    }
    let applicants: Vec<Applicant> = candidates
        .into_iter()
        .map(|c| Applicant {
            id: c.id,
            application_no: c.application_no,
            name: c.full_name,
            academic_percent: BasisPoints::new(c.academic_bp.clamp(0, 10_000)),
            entrance_percent: BasisPoints::new(c.entrance_score.clamp(0, 10_000)),
            interview_percent: BasisPoints::new(c.interview_score.clamp(0, 10_000)),
            category: category(&c.category),
        })
        .collect();
    let ranked = rank_merit(&applicants, &weights)?;
    let updates: Vec<(Uuid, i32, i32)> = ranked
        .iter()
        .enumerate()
        .map(|(index, scored)| {
            (
                scored.applicant.id,
                i32::try_from(index + 1).unwrap_or(i32::MAX),
                scored.score.get(),
            )
        })
        .collect();
    let count = repo::apply_merit(&mut scope.tx, tenant, cycle, &updates).await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "generate_merit",
        "admission_cycle",
        Some(&cycle.to_string()),
        None,
        Some(&serde_json::json!({ "ranked": count, "weights": {
            "academic": weights.academic.get(),
            "entrance": weights.entrance.get(),
            "interview": weights.interview.get(),
        } })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(i64::try_from(count).unwrap_or(i64::MAX))
}

pub async fn set_status(applicant_id: &str, status: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Update)).await?;
    let id = parse_id(applicant_id, "applicant_id")?;
    let changed =
        repo::set_applicant_status(&mut scope.tx, scope.ctx.institution.id, id, status).await?;
    scope.commit().await?;
    Ok(changed)
}

/// Issues an offer using the applicant's reservation category.
pub async fn offer(applicant_id: &str) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Approve)).await?;
    let tenant = scope.ctx.institution.id;
    let id = parse_id(applicant_id, "applicant_id")?;
    let (category_value,): (String,) =
        sqlx::query_as("SELECT category FROM applicants WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(id)
            .fetch_optional(&mut *scope.tx)
            .await
            .map_err(crate::error::ApiError::from)?
            .ok_or_else(|| ApiError::NotFound)?;
    let offer = repo::create_offer(&mut scope.tx, tenant, id, &category_value).await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "create",
        "admission_offer",
        Some(&offer.to_string()),
        None,
        Some(&serde_json::json!({ "applicant_id": id, "seat_category": category_value })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(offer.to_string())
}

/// Converts an offered applicant into a student.
pub async fn admit(applicant_id: &str, section_id: Option<String>) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Approve)).await?;
    let tenant = scope.ctx.institution.id;
    let id = parse_id(applicant_id, "applicant_id")?;
    let section = section_id
        .as_deref()
        .map(|v| parse_id(v, "section_id"))
        .transpose()?;
    let student = repo::confirm_admission(&mut scope.tx, tenant, id, section).await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "admit",
        "student",
        Some(&student.to_string()),
        None,
        Some(&serde_json::json!({ "applicant_id": id })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(student.to_string())
}

pub async fn seat_matrix(cycle_id: &str) -> ApiResult<SeatMatrixItem> {
    let mut scope = request::scope(Permission::view(Module::Admissions)).await?;
    let id = parse_id(cycle_id, "cycle_id")?;
    let matrix = repo::get_seat_matrix(&mut scope.tx, scope.ctx.institution.id, id).await?;
    let usage = repo::seat_usage(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    let offered = |category: &str| {
        usage
            .iter()
            .find(|(name, _)| name == category)
            .map(|(_, count)| *count)
            .unwrap_or(0)
    };
    let mut categories = vec![SeatCategoryCount {
        category: "general".into(),
        seats: matrix.open_seats(),
        offered: offered("general"),
    }];
    for (category, seats) in &matrix.reserved {
        categories.push(SeatCategoryCount {
            category: category.as_str().to_string(),
            seats: *seats,
            offered: offered(category.as_str()),
        });
    }
    Ok(SeatMatrixItem {
        total: matrix.total,
        open_seats: matrix.open_seats(),
        categories,
    })
}

pub async fn save_seat_matrix(
    cycle_id: &str,
    total: u32,
    reserved: Vec<(String, u32)>,
) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Update)).await?;
    let id = parse_id(cycle_id, "cycle_id")?;
    let mut matrix = SeatMatrix {
        total,
        reserved: std::collections::BTreeMap::new(),
    };
    for (category, seats) in reserved {
        let category = ReservationCategory::from_code(&category);
        if category != ReservationCategory::General && seats > 0 {
            matrix.reserved.insert(category, seats);
        }
    }
    let saved =
        repo::save_seat_matrix(&mut scope.tx, scope.ctx.institution.id, id, &matrix).await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        "update",
        "seat_matrix",
        Some(cycle_id),
        None,
        Some(&serde_json::json!({ "total": total })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(saved)
}

/// Maps a stored field row to the shared DTO.
pub(crate) fn field_item(row: campus_db::admissions::ApplicationFieldRow) -> ApplicationFieldItem {
    ApplicationFieldItem {
        id: row.id.to_string(),
        key: row.key,
        label: row.label,
        field_type: row.field_type,
        required: row.required,
        options: row
            .options
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        sort_order: row.sort_order,
        active: row.active,
    }
}

pub async fn application_fields() -> ApiResult<Vec<ApplicationFieldItem>> {
    let mut scope = request::scope(Permission::view(Module::Admissions)).await?;
    let rows =
        repo::list_application_fields(&mut scope.tx, scope.ctx.institution.id, false).await?;
    scope.commit().await?;
    Ok(rows.into_iter().map(field_item).collect())
}

pub async fn save_application_field(input: ApplicationFieldInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Update)).await?;
    let id = input
        .id
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(|value| parse_id(value, "id"))
        .transpose()?;
    let saved = repo::save_application_field(
        &mut scope.tx,
        scope.ctx.institution.id,
        id,
        &input.key,
        &input.label,
        &input.field_type,
        input.required,
        &input.options,
        input.sort_order,
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        scope.ctx.institution.id,
        Some(scope.ctx.user.id),
        scope.ctx.impersonated_by,
        if id.is_some() { "update" } else { "create" },
        "application_form_field",
        Some(&saved.to_string()),
        None,
        Some(&serde_json::json!({
            "key": input.key, "label": input.label, "field_type": input.field_type,
        })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(saved.to_string())
}

pub async fn set_application_field_active(id: &str, active: bool) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Admissions, Action::Update)).await?;
    let id = parse_id(id, "id")?;
    let changed =
        repo::set_application_field_active(&mut scope.tx, scope.ctx.institution.id, id, active)
            .await?;
    scope.commit().await?;
    Ok(changed)
}

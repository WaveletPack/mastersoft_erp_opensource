//! Student service functions used by the server-function layer.

use chrono::NaiveDate;
use uuid::Uuid;

use campus_db::students::{self as repo, NewStudent, StudentFilter};
use campus_domain::rbac::{Module, Permission};

use crate::dto::{
    ListResponse, LookupOption, NewStudentInput, StudentDetail, StudentListItem, StudentQuery,
};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

fn parse_optional(value: &Option<String>, field: &str) -> ApiResult<Option<Uuid>> {
    value
        .as_deref()
        .map(|v| parse_id(v, field))
        .transpose()
}

fn map_row(row: repo::StudentListRow) -> StudentListItem {
    StudentListItem {
        id: row.id.to_string(),
        admission_number: row.admission_number,
        roll_number: row.roll_number,
        full_name: row.full_name,
        email: row.email,
        phone: row.phone,
        status: row.status,
        program_name: row.program_name,
        section_name: row.section_name,
        batch_name: row.batch_name,
        category: row.category,
        admitted_on: row.admitted_on,
    }
}

pub async fn list(query: StudentQuery) -> ApiResult<ListResponse<StudentListItem>> {
    let mut scope = request::scope(Permission::view(Module::Students)).await?;
    let tenant = scope.ctx.institution.id;
    let filter = StudentFilter {
        query: query.query.clone(),
        status: query.status.clone(),
        program_id: parse_optional(&query.program_id, "program_id")?,
        section_id: parse_optional(&query.section_id, "section_id")?,
        batch_id: parse_optional(&query.batch_id, "batch_id")?,
    };
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);
    let (rows, total) =
        repo::list_students(&mut scope.tx, tenant, &filter, limit, offset, true).await?;
    scope.commit().await?;
    Ok(ListResponse::new(rows.into_iter().map(map_row).collect(), None, total))
}

pub async fn detail(student_id: &str) -> ApiResult<Option<StudentDetail>> {
    let mut scope = request::scope(Permission::view(Module::Students)).await?;
    let tenant = scope.ctx.institution.id;
    let id = parse_id(student_id, "student_id")?;
    let Some(student) = repo::get_student(&mut scope.tx, tenant, id).await? else {
        return Ok(None);
    };
    let guardians = repo::list_guardians(&mut scope.tx, tenant, id).await?;
    let documents = repo::list_documents(&mut scope.tx, tenant, id).await?;
    scope.commit().await?;
    Ok(Some(StudentDetail {
        id: student.id.to_string(),
        admission_number: student.admission_number,
        roll_number: student.roll_number,
        full_name: student.full_name,
        email: student.email,
        phone: student.phone,
        date_of_birth: student.date_of_birth,
        gender: student.gender,
        category: student.category,
        status: student.status,
        admitted_on: student.admitted_on,
        program_id: student.program_id.map(|id| id.to_string()),
        program_name: student.program_name,
        batch_name: student.batch_name,
        section_name: student.section_name,
        guardian_name: student.guardian_name,
        guardian_phone: student.guardian_phone,
        address: student.address,
        photo_url: student.photo_url,
        documents: documents
            .into_iter()
            .map(|d| crate::dto::StudentDocumentItem {
                id: d.id.to_string(),
                kind: d.kind,
                file_name: d.file_name,
                status: d.status,
                created_at: d.created_at.to_rfc3339(),
            })
            .collect(),
        guardians: guardians
            .into_iter()
            .map(|g| crate::dto::GuardianItem {
                id: g.id.to_string(),
                name: g.name,
                relation: g.relation,
                phone: g.phone,
                email: g.email,
                is_primary: g.is_primary,
            })
            .collect(),
    }))
}

pub async fn create(input: NewStudentInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Students, campus_domain::rbac::Action::Create)).await?;
    let tenant = scope.ctx.institution.id;
    let program_id = parse_optional(&input.program_id, "program_id")?;
    let batch_id = parse_optional(&input.batch_id, "batch_id")?;
    let section_id = parse_optional(&input.section_id, "section_id")?;
    let new_student = NewStudent {
        full_name: &input.full_name,
        admission_number: &input.admission_number,
        roll_number: input.roll_number.as_deref(),
        email: input.email.as_deref(),
        phone: input.phone.as_deref(),
        date_of_birth: input.date_of_birth,
        gender: input.gender.as_deref(),
        category: input.category.as_deref().unwrap_or("general"),
        program_id,
        batch_id,
        section_id,
        admitted_on: chrono::Utc::now().date_naive(),
        guardian_name: input.guardian_name.as_deref().unwrap_or(""),
        guardian_phone: input.guardian_phone.as_deref().unwrap_or(""),
    };
    let id = repo::create_student(&mut scope.tx, tenant, &new_student).await?;
    let after = serde_json::json!({
        "admission_number": input.admission_number,
        "full_name": input.full_name,
    });
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        None,
        "create",
        "student",
        Some(&id.to_string()),
        None,
        Some(&after),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn change_status(student_id: &str, status: &str, reason: &str) -> ApiResult<()> {
    let mut scope = request::scope(Permission::new(Module::Students, campus_domain::rbac::Action::Update)).await?;
    let tenant = scope.ctx.institution.id;
    let id = parse_id(student_id, "student_id")?;
    let valid = ["active", "withdrawn", "graduated", "suspended", "transferred", "alumni"];
    if !valid.contains(&status) {
        return Err(ApiError::validation("status", "unknown student status"));
    }
    let today: NaiveDate = chrono::Utc::now().date_naive();
    repo::update_student_status(&mut scope.tx, tenant, id, status, reason, today, Some(scope.ctx.user.id))
        .await?;
    let after = serde_json::json!({ "status": status, "reason": reason });
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        None,
        "update",
        "student",
        Some(&id.to_string()),
        None,
        Some(&after),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(())
}

pub async fn program_options() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Academic)).await?;
    let tenant = scope.ctx.institution.id;
    let rows = campus_db::academic::program_lookup(&mut scope.tx, tenant).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|l| LookupOption {
            id: l.id.to_string(),
            label: l.label,
        })
        .collect())
}

pub async fn section_options() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Academic)).await?;
    let tenant = scope.ctx.institution.id;
    let rows = campus_db::academic::section_lookup(&mut scope.tx, tenant).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|l| LookupOption {
            id: l.id.to_string(),
            label: l.label,
        })
        .collect())
}

pub async fn subject_options() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::view(Module::Academic)).await?;
    let tenant = scope.ctx.institution.id;
    let rows = campus_db::academic::subject_lookup(&mut scope.tx, tenant).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|l| LookupOption {
            id: l.id.to_string(),
            label: l.label,
        })
        .collect())
}

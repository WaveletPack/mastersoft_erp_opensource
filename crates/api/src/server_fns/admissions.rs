//! Admissions server functions.

use dioxus::prelude::*;

use crate::server_fns::api_err;

use crate::dto::{
    AdmissionCycleItem, ApplicantItem, ApplicationFieldInput, ApplicationFieldItem, ListResponse,
    PublicAdmissionCycle, PublicApplicationInput, SeatMatrixItem,
};

#[server]
pub async fn admission_cycles() -> Result<Vec<AdmissionCycleItem>, ServerFnError> {
    crate::server::admissions::cycles()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_applicants(
    cycle_id: String,
    query: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<ListResponse<ApplicantItem>, ServerFnError> {
    crate::server::admissions::applicants(&cycle_id, query, status, limit, offset)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_generate_merit(cycle_id: String) -> Result<i64, ServerFnError> {
    crate::server::admissions::generate_merit(&cycle_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_set_status(
    applicant_id: String,
    status: String,
) -> Result<bool, ServerFnError> {
    crate::server::admissions::set_status(&applicant_id, &status)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_offer(applicant_id: String) -> Result<String, ServerFnError> {
    crate::server::admissions::offer(&applicant_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_admit(
    applicant_id: String,
    section_id: Option<String>,
) -> Result<String, ServerFnError> {
    crate::server::admissions::admit(&applicant_id, section_id)
        .await
        .map_err(Into::into)
}

/// Resolves an institution by its public slug and begins a tenant transaction.
#[cfg(feature = "server")]
pub(crate) async fn public_tenant(
    institution_code: &str,
) -> Result<(uuid::Uuid, sqlx::Transaction<'static, sqlx::Postgres>), ServerFnError> {
    use crate::server::state;
    let app = state().await?;
    let code = institution_code.trim().to_lowercase();
    if code.is_empty() || code.len() > 80 {
        return Err(ServerFnError::new("institution code is required"));
    }
    let mut conn = app.db.pool().acquire().await.map_err(api_err)?;
    let institution: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM institutions WHERE slug = $1 AND is_active")
            .bind(&code)
            .fetch_optional(&mut *conn)
            .await
            .map_err(api_err)?;
    drop(conn);
    let Some((institution_id,)) = institution else {
        return Err(ServerFnError::new("unknown institution code"));
    };
    let tx = app.db.begin_tenant(institution_id).await.map_err(api_err)?;
    Ok((institution_id, tx))
}

/// Open admission cycles for the public application form.
#[server]
pub async fn public_admission_cycles(
    institution_code: String,
) -> Result<Vec<PublicAdmissionCycle>, ServerFnError> {
    let (institution_id, mut tx) = public_tenant(&institution_code).await?;
    let rows: Vec<(uuid::Uuid, String, Option<String>, chrono::NaiveDate)> = sqlx::query_as(
        "SELECT c.id, c.name, p.name, c.closes_on
         FROM admission_cycles c
         LEFT JOIN programs p ON p.id = c.program_id
         WHERE c.institution_id = $1 AND c.status = 'open'
         ORDER BY c.closes_on",
    )
    .bind(institution_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(|(id, name, program, closes_on)| PublicAdmissionCycle {
            id: id.to_string(),
            name,
            program_name: program.unwrap_or_default(),
            closes_on: closes_on.to_string(),
        })
        .collect())
}

/// Submits a public application and returns its application number.
#[server]
pub async fn public_admission_apply(
    input: PublicApplicationInput,
) -> Result<String, ServerFnError> {
    let (institution_id, mut tx) = public_tenant(&input.institution_code).await?;
    let idempotency = input
        .idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if let Some(key) = idempotency {
        match campus_db::idempotency::claim(&mut tx, institution_id, None, key)
            .await
            .map_err(api_err)?
        {
            campus_db::idempotency::Claim::Replay(value) => {
                tx.commit().await.map_err(api_err)?;
                return Ok(value
                    .get("application_no")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string());
            }
            campus_db::idempotency::Claim::InFlight => {
                return Err(ServerFnError::new(
                    "the application is still being submitted; please retry",
                ));
            }
            campus_db::idempotency::Claim::Fresh => {}
        }
    }
    let full_name = input.full_name.trim();
    let email = input.email.trim().to_lowercase();
    if full_name.is_empty() || full_name.chars().count() > 120 {
        return Err(ServerFnError::new(
            "a full name of up to 120 characters is required",
        ));
    }
    if !email.contains('@') || email.len() > 200 {
        return Err(ServerFnError::new("a valid email is required"));
    }
    let phone = input
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if phone.map(|v| v.len() > 20).unwrap_or(false) {
        return Err(ServerFnError::new("phone number is too long"));
    }
    let category = input.category.trim().to_lowercase();
    let category = if category.is_empty() {
        "general".to_string()
    } else {
        category
    };
    if category.len() > 40 {
        return Err(ServerFnError::new("unknown category"));
    }
    let statement = input
        .statement
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if statement.map(|v| v.chars().count() > 2000).unwrap_or(false) {
        return Err(ServerFnError::new("statement is capped at 2000 characters"));
    }
    let cycle =
        uuid::Uuid::parse_str(&input.cycle_id).map_err(|_| ServerFnError::new("invalid cycle"))?;
    let cycle_row: Option<(uuid::Uuid,)> = sqlx::query_as(
        "SELECT id FROM admission_cycles
         WHERE institution_id = $1 AND id = $2 AND status = 'open'",
    )
    .bind(institution_id)
    .bind(cycle)
    .fetch_optional(&mut *tx)
    .await
    .map_err(api_err)?;
    if cycle_row.is_none() {
        return Err(ServerFnError::new("this admission cycle is not open"));
    }
    let duplicate: Option<(uuid::Uuid,)> = sqlx::query_as(
        "SELECT id FROM applicants
         WHERE institution_id = $1 AND cycle_id = $2 AND lower(email) = $3",
    )
    .bind(institution_id)
    .bind(cycle)
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await
    .map_err(api_err)?;
    if duplicate.is_some() {
        return Err(ServerFnError::new(
            "an application with this email already exists for this cycle",
        ));
    }
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1::text))")
        .bind(institution_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(api_err)?;
    let (sequence,): (i64,) =
        sqlx::query_as("SELECT count(*) + 1 FROM applicants WHERE institution_id = $1")
            .bind(institution_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(api_err)?;
    let application_no = format!("APP-{}-{sequence:04}", chrono::Utc::now().format("%Y"));
    // Configurable fields: validate against the institution's current
    // configuration and store only the known, non-empty answers.
    let field_rows = campus_db::admissions::list_application_fields(&mut tx, institution_id, true)
        .await
        .map_err(api_err)?;
    let fields = field_rows
        .iter()
        .map(campus_db::admissions::ApplicationFieldRow::to_field)
        .collect::<Vec<_>>();
    let answers = input
        .custom_fields
        .iter()
        .cloned()
        .collect::<std::collections::BTreeMap<_, _>>();
    campus_domain::admissions::validate_application_values(&fields, &answers)
        .map_err(|error| ServerFnError::new(error.to_string()))?;
    let custom_fields = serde_json::Value::Object(
        field_rows
            .iter()
            .filter_map(|row| {
                let value = answers.get(&row.key)?.trim();
                (!value.is_empty()).then(|| {
                    (
                        row.key.clone(),
                        serde_json::Value::String(value.to_string()),
                    )
                })
            })
            .collect(),
    );
    let scores = serde_json::json!({ "statement": statement });
    sqlx::query(
        "INSERT INTO applicants
           (institution_id, cycle_id, application_no, full_name, email, phone,
            category, academic_scores, custom_fields, status, submitted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'submitted', now())",
    )
    .bind(institution_id)
    .bind(cycle)
    .bind(&application_no)
    .bind(full_name)
    .bind(&email)
    .bind(phone)
    .bind(&category)
    .bind(&scores)
    .bind(&custom_fields)
    .execute(&mut *tx)
    .await
    .map_err(api_err)?;
    if let Some(key) = idempotency {
        campus_db::idempotency::complete(
            &mut tx,
            institution_id,
            key,
            &serde_json::json!({ "application_no": application_no }),
        )
        .await
        .map_err(api_err)?;
    }
    tx.commit().await.map_err(api_err)?;
    Ok(application_no)
}

#[server]
pub async fn admission_seat_matrix(cycle_id: String) -> Result<SeatMatrixItem, ServerFnError> {
    crate::server::admissions::seat_matrix(&cycle_id)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn admission_seat_matrix_save(
    cycle_id: String,
    total: u32,
    reserved: Vec<(String, u32)>,
) -> Result<bool, ServerFnError> {
    crate::server::admissions::save_seat_matrix(&cycle_id, total, reserved)
        .await
        .map_err(Into::into)
}

/// Fields the public application form should show. No account is needed.
#[server]
pub async fn public_application_fields(
    institution_code: String,
) -> Result<Vec<ApplicationFieldItem>, ServerFnError> {
    let (institution_id, mut tx) = public_tenant(&institution_code).await?;
    let rows = campus_db::admissions::list_application_fields(&mut tx, institution_id, true)
        .await
        .map_err(api_err)?;
    tx.commit().await.map_err(api_err)?;
    Ok(rows
        .into_iter()
        .map(crate::server::admissions::field_item)
        .collect())
}

#[server]
pub async fn application_fields() -> Result<Vec<ApplicationFieldItem>, ServerFnError> {
    crate::server::admissions::application_fields()
        .await
        .map_err(Into::into)
}

#[server]
pub async fn application_field_save(input: ApplicationFieldInput) -> Result<String, ServerFnError> {
    crate::server::admissions::save_application_field(input)
        .await
        .map_err(Into::into)
}

#[server]
pub async fn application_field_set_active(id: String, active: bool) -> Result<bool, ServerFnError> {
    crate::server::admissions::set_application_field_active(&id, active)
        .await
        .map_err(Into::into)
}

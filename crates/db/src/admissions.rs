//! Admissions: cycles, applicants, merit persistence, offers and conversion
//! to a student record.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct CycleRow {
    pub id: Uuid,
    pub name: String,
    pub program_id: Uuid,
    pub program_name: String,
    pub academic_year: String,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub status: String,
    pub applicant_count: i64,
    pub merit_rules: Value,
}

pub async fn list_cycles(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<CycleRow>> {
    sqlx::query_as::<_, CycleRow>(
        r#"SELECT c.id, c.name, c.program_id, p.name AS program_name, y.label AS academic_year,
                  c.opens_on, c.closes_on, c.status,
                  (SELECT count(*) FROM applicants a WHERE a.cycle_id = c.id)::bigint AS applicant_count,
                  c.merit_rules
           FROM admission_cycles c
           JOIN programs p ON p.id = c.program_id
           JOIN academic_years y ON y.id = c.academic_year_id
           WHERE c.institution_id = $1
           ORDER BY c.opens_on DESC"#,
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ApplicantRow {
    pub id: Uuid,
    pub application_no: String,
    pub full_name: String,
    pub email: String,
    pub category: String,
    pub status: String,
    pub academic_bp: i32,
    pub entrance_score: Option<i32>,
    pub interview_score: Option<i32>,
    pub merit_score_bp: Option<i32>,
    pub merit_rank: Option<i32>,
    pub custom_fields: Value,
}

pub async fn list_applicants(
    conn: &mut PgConnection,
    tenant: Uuid,
    cycle_id: Uuid,
    query: Option<&str>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> DbResult<(Vec<ApplicantRow>, i64)> {
    let search = query.map(crate::like_pattern);
    let rows = sqlx::query_as::<_, ApplicantRow>(
        r#"SELECT id, application_no, full_name, email, category, status,
                  coalesce((academic_scores->>'percentage')::int, 0) AS academic_bp,
                  entrance_score, interview_score, merit_score_bp, merit_rank,
                  custom_fields
           FROM applicants
           WHERE institution_id = $1 AND cycle_id = $2
             AND ($3::text IS NULL OR full_name ILIKE $3 ESCAPE '\' OR application_no ILIKE $3 ESCAPE '\')
             AND ($4::text IS NULL OR status = $4)
           ORDER BY merit_rank NULLS LAST, application_no
           LIMIT $5 OFFSET $6"#,
    )
    .bind(tenant)
    .bind(cycle_id)
    .bind(search.as_deref())
    .bind(status)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(&mut *conn)
    .await?;
    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT count(*) FROM applicants
           WHERE institution_id = $1 AND cycle_id = $2
             AND ($3::text IS NULL OR full_name ILIKE $3 ESCAPE '\' OR application_no ILIKE $3 ESCAPE '\')
             AND ($4::text IS NULL OR status = $4)"#,
    )
    .bind(tenant)
    .bind(cycle_id)
    .bind(search.as_deref())
    .bind(status)
    .fetch_one(conn)
    .await?;
    Ok((rows, total))
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MeritCandidate {
    pub id: Uuid,
    pub application_no: String,
    pub full_name: String,
    pub category: String,
    pub academic_bp: i32,
    pub entrance_score: i32,
    pub interview_score: i32,
}

pub async fn merit_candidates(
    conn: &mut PgConnection,
    tenant: Uuid,
    cycle_id: Uuid,
) -> DbResult<Vec<MeritCandidate>> {
    sqlx::query_as::<_, MeritCandidate>(
        r#"SELECT id, application_no, full_name, category,
                  coalesce((academic_scores->>'percentage')::int, 0) AS academic_bp,
                  coalesce(entrance_score, 0) AS entrance_score,
                  coalesce(interview_score, 0) AS interview_score
           FROM applicants
           WHERE institution_id = $1 AND cycle_id = $2
             AND status IN ('submitted','verified','merit_listed')
           ORDER BY application_no"#,
    )
    .bind(tenant)
    .bind(cycle_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn merit_rules(conn: &mut PgConnection, tenant: Uuid, cycle_id: Uuid) -> DbResult<Value> {
    let row: Option<(Value,)> = sqlx::query_as(
        "SELECT merit_rules FROM admission_cycles WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(cycle_id)
    .fetch_optional(conn)
    .await?;
    row.map(|r| r.0)
        .ok_or_else(|| DbError::Domain(campus_domain::DomainError::not_found("admission cycle")))
}

/// Persists merit ranks/scores and marks the cycle's merit list published.
pub async fn apply_merit(
    conn: &mut PgConnection,
    tenant: Uuid,
    cycle_id: Uuid,
    updates: &[(Uuid, i32, i32)],
) -> DbResult<u64> {
    let ids: Vec<Uuid> = updates.iter().map(|(id, _, _)| *id).collect();
    let ranks: Vec<i32> = updates.iter().map(|(_, rank, _)| *rank).collect();
    let scores: Vec<i32> = updates.iter().map(|(_, _, score)| *score).collect();
    let result = sqlx::query(
        r#"UPDATE applicants a
           SET merit_rank = u.rank, merit_score_bp = u.score,
               status = CASE WHEN a.status IN ('submitted','verified') THEN 'merit_listed' ELSE a.status END
           FROM unnest($2::uuid[], $3::int[], $4::int[]) AS u(id, rank, score)
           WHERE a.institution_id = $1 AND a.id = u.id"#,
    )
    .bind(tenant)
    .bind(&ids)
    .bind(&ranks)
    .bind(&scores)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE admission_cycles SET status = 'merit_published' WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(cycle_id)
        .execute(&mut *conn)
        .await?;
    Ok(result.rows_affected())
}

pub async fn set_applicant_status(
    conn: &mut PgConnection,
    tenant: Uuid,
    applicant_id: Uuid,
    status: &str,
) -> DbResult<bool> {
    let valid = [
        "submitted",
        "under_review",
        "documents_pending",
        "verified",
        "merit_listed",
        "offered",
        "admitted",
        "waitlisted",
        "rejected",
    ];
    if !valid.contains(&status) {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("status", "invalid applicant status"),
        ));
    }
    let result =
        sqlx::query("UPDATE applicants SET status = $3 WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(applicant_id)
            .bind(status)
            .execute(conn)
            .await?;
    Ok(result.rows_affected() > 0)
}

/// Issues (or updates) an admission offer for an applicant.
pub async fn create_offer(
    conn: &mut PgConnection,
    tenant: Uuid,
    applicant_id: Uuid,
    seat_category: &str,
) -> DbResult<Uuid> {
    // Enforce the seat matrix when one has been configured for the cycle.
    let matrix_row: Option<(Value,)> = sqlx::query_as(
        "SELECT c.seat_matrix
         FROM applicants a JOIN admission_cycles c ON c.id = a.cycle_id
         WHERE a.institution_id = $1 AND a.id = $2",
    )
    .bind(tenant)
    .bind(applicant_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((value,)) = matrix_row {
        let matrix: SeatMatrix = serde_json::from_value(value).unwrap_or(SeatMatrix {
            total: 0,
            reserved: std::collections::BTreeMap::new(),
        });
        if matrix.total > 0 {
            let category = ReservationCategory::from_code(seat_category);
            let cap = if category == ReservationCategory::General {
                i64::from(matrix.total)
                    - matrix.reserved.values().map(|v| i64::from(*v)).sum::<i64>()
            } else {
                matrix
                    .reserved
                    .get(&category)
                    .map(|v| i64::from(*v))
                    .unwrap_or(0)
            };
            let (used,): (i64,) = sqlx::query_as(
                "SELECT count(*)::bigint FROM admission_offers
                 WHERE institution_id = $1 AND seat_category = $2
                   AND applicant_id IN (SELECT id FROM applicants WHERE cycle_id = (
                       SELECT cycle_id FROM applicants WHERE institution_id = $1 AND id = $3
                   ))",
            )
            .bind(tenant)
            .bind(seat_category)
            .bind(applicant_id)
            .fetch_one(&mut *conn)
            .await?;
            if used >= cap {
                return Err(DbError::Domain(campus_domain::DomainError::conflict(
                    format!("no seats left in {seat_category}"),
                )));
            }
        }
    }

    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM admission_offers WHERE institution_id = $1 AND applicant_id = $2",
    )
    .bind(tenant)
    .bind(applicant_id)
    .fetch_optional(&mut *conn)
    .await?;
    let offer = if let Some((id,)) = existing {
        sqlx::query(
            "UPDATE admission_offers SET seat_category = $3, updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(id)
        .bind(seat_category)
        .execute(&mut *conn)
        .await?;
        id
    } else {
        let (id,): (Uuid,) = sqlx::query_as(
            r#"INSERT INTO admission_offers
                 (institution_id, applicant_id, program_id, seat_category, seat_kind, expires_at)
               SELECT $1, a.id, c.program_id, $3,
                      CASE WHEN $3 = 'general' THEN 'open' ELSE 'reserved' END,
                      now() + interval '14 days'
               FROM applicants a JOIN admission_cycles c ON c.id = a.cycle_id
               WHERE a.institution_id = $1 AND a.id = $2
               RETURNING id"#,
        )
        .bind(tenant)
        .bind(applicant_id)
        .bind(seat_category)
        .fetch_one(&mut *conn)
        .await?;
        id
    };
    sqlx::query("UPDATE applicants SET status = 'offered' WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(applicant_id)
        .execute(&mut *conn)
        .await?;
    Ok(offer)
}

/// Converts an offered applicant into a student record. Returns the new
/// student id. The caller supplies a transaction.
pub async fn confirm_admission(
    conn: &mut PgConnection,
    tenant: Uuid,
    applicant_id: Uuid,
    section_id: Option<Uuid>,
) -> DbResult<Uuid> {
    let applicant: Option<(String, String, Option<String>, String, Uuid)> = sqlx::query_as(
        r#"SELECT a.full_name, a.email, a.phone, a.category, c.program_id
           FROM applicants a JOIN admission_cycles c ON c.id = a.cycle_id
           WHERE a.institution_id = $1 AND a.id = $2
           FOR UPDATE OF a"#,
    )
    .bind(tenant)
    .bind(applicant_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (name, email, phone, category, program_id) = applicant
        .ok_or_else(|| DbError::Domain(campus_domain::DomainError::not_found("applicant")))?;

    let (student,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO students
             (institution_id, program_id, batch_id, section_id, admission_number, full_name,
              email, phone, category, status, admitted_on)
           VALUES ($1, $2,
                   (SELECT batch_id FROM sections WHERE id = $3),
                   $3,
                   'ADM-' || to_char(now(), 'YYYY') || '-' ||
                     upper(substr(replace(gen_random_uuid()::text, '-', ''), 1, 6)),
                   $4, $5, $6, $7, 'active', CURRENT_DATE)
           RETURNING id"#,
    )
    .bind(tenant)
    .bind(program_id)
    .bind(section_id)
    .bind(&name)
    .bind(&email)
    .bind(&phone)
    .bind(&category)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "student"))?;

    sqlx::query("UPDATE applicants SET status = 'admitted' WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(applicant_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE admission_offers SET status = 'accepted', accepted_at = now()
         WHERE institution_id = $1 AND applicant_id = $2",
    )
    .bind(tenant)
    .bind(applicant_id)
    .execute(&mut *conn)
    .await?;
    Ok(student)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ApplicantDocumentRow {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub kind: String,
    pub file_name: String,
    pub storage_key: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_applicant_document(
    conn: &mut PgConnection,
    tenant: Uuid,
    applicant_id: Uuid,
    kind: &str,
    file_name: &str,
    storage_key: &str,
    content_type: &str,
    size_bytes: i64,
    notes: Option<&str>,
) -> DbResult<Uuid> {
    let applicant: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM applicants WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(applicant_id)
            .fetch_optional(&mut *conn)
            .await?;
    if applicant.is_none() {
        return Err(DbError::Domain(campus_domain::DomainError::not_found(
            "applicant",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO applicant_documents
           (institution_id, applicant_id, kind, file_name, storage_key,
            content_type, size_bytes, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id",
    )
    .bind(tenant)
    .bind(applicant_id)
    .bind(kind)
    .bind(file_name)
    .bind(storage_key)
    .bind(content_type)
    .bind(size_bytes)
    .bind(notes)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn list_applicant_documents(
    conn: &mut PgConnection,
    tenant: Uuid,
    applicant_id: Uuid,
) -> DbResult<Vec<ApplicantDocumentRow>> {
    Ok(sqlx::query_as::<_, ApplicantDocumentRow>(
        "SELECT id, applicant_id, kind, file_name, storage_key, content_type,
                size_bytes, status, notes, created_at
         FROM applicant_documents
         WHERE institution_id = $1 AND applicant_id = $2
         ORDER BY created_at DESC",
    )
    .bind(tenant)
    .bind(applicant_id)
    .fetch_all(conn)
    .await?)
}

pub async fn get_applicant_document(
    conn: &mut PgConnection,
    tenant: Uuid,
    document_id: Uuid,
) -> DbResult<Option<ApplicantDocumentRow>> {
    Ok(sqlx::query_as::<_, ApplicantDocumentRow>(
        "SELECT id, applicant_id, kind, file_name, storage_key, content_type,
                size_bytes, status, notes, created_at
         FROM applicant_documents
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(document_id)
    .fetch_optional(conn)
    .await?)
}

/// Verifies or rejects a submitted applicant document.
pub async fn set_applicant_document_status(
    conn: &mut PgConnection,
    tenant: Uuid,
    document_id: Uuid,
    status: &str,
    notes: Option<&str>,
    verified_by: Uuid,
) -> DbResult<bool> {
    if !["verified", "rejected", "pending"].contains(&status) {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "unknown document status",
        )));
    }
    let result = sqlx::query(
        "UPDATE applicant_documents
         SET status = $3, notes = coalesce($4, notes),
             verified_by = CASE WHEN $3 = 'pending' THEN NULL ELSE $5 END,
             verified_at = CASE WHEN $3 = 'pending' THEN NULL ELSE now() END
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(document_id)
    .bind(status)
    .bind(notes)
    .bind(verified_by)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

use campus_domain::admissions::{ReservationCategory, SeatMatrix};

pub async fn get_seat_matrix(
    conn: &mut PgConnection,
    tenant: Uuid,
    cycle_id: Uuid,
) -> DbResult<SeatMatrix> {
    let row: Option<(Value,)> = sqlx::query_as(
        "SELECT seat_matrix FROM admission_cycles WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(cycle_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((value,)) = row else {
        return Err(DbError::NotFound);
    };
    Ok(serde_json::from_value(value).unwrap_or(SeatMatrix {
        total: 0,
        reserved: std::collections::BTreeMap::new(),
    }))
}

pub async fn save_seat_matrix(
    conn: &mut PgConnection,
    tenant: Uuid,
    cycle_id: Uuid,
    matrix: &SeatMatrix,
) -> DbResult<bool> {
    matrix.validate()?;
    let value = serde_json::to_value(matrix).map_err(|e| DbError::Integrity(e.to_string()))?;
    let result = sqlx::query(
        "UPDATE admission_cycles SET seat_matrix = $3, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(cycle_id)
    .bind(value)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Offers issued per seat category for a cycle.
pub async fn seat_usage(
    conn: &mut PgConnection,
    tenant: Uuid,
    cycle_id: Uuid,
) -> DbResult<Vec<(String, i64)>> {
    Ok(sqlx::query_as::<_, (String, i64)>(
        "SELECT o.seat_category, count(*)::bigint
         FROM admission_offers o
         JOIN applicants a ON a.id = o.applicant_id
         WHERE o.institution_id = $1 AND a.cycle_id = $2
         GROUP BY o.seat_category",
    )
    .bind(tenant)
    .bind(cycle_id)
    .fetch_all(conn)
    .await?)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ApplicationFieldRow {
    pub id: Uuid,
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub required: bool,
    pub options: Value,
    pub sort_order: i32,
    pub active: bool,
}

impl ApplicationFieldRow {
    /// The domain shape used for validation.
    pub fn to_field(&self) -> campus_domain::admissions::ApplicationField {
        campus_domain::admissions::ApplicationField {
            key: self.key.clone(),
            label: self.label.clone(),
            field_type: self.field_type.clone(),
            required: self.required,
            options: self
                .options
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

pub async fn list_application_fields(
    conn: &mut PgConnection,
    tenant: Uuid,
    only_active: bool,
) -> DbResult<Vec<ApplicationFieldRow>> {
    Ok(sqlx::query_as::<_, ApplicationFieldRow>(
        "SELECT id, key, label, field_type, required, options, sort_order, active
         FROM application_form_fields
         WHERE institution_id = $1 AND (NOT $2 OR active)
         ORDER BY sort_order, label",
    )
    .bind(tenant)
    .bind(only_active)
    .fetch_all(conn)
    .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn save_application_field(
    conn: &mut PgConnection,
    tenant: Uuid,
    id: Option<Uuid>,
    key: &str,
    label: &str,
    field_type: &str,
    required: bool,
    options: &[String],
    sort_order: i32,
) -> DbResult<Uuid> {
    let field = campus_domain::admissions::ApplicationField {
        key: key.trim().to_string(),
        label: label.trim().to_string(),
        field_type: field_type.to_string(),
        required,
        options: options.to_vec(),
    };
    field.validate()?;
    let options =
        serde_json::to_value(&field.options).map_err(|e| DbError::Integrity(e.to_string()))?;
    let saved = if let Some(id) = id {
        sqlx::query(
            "UPDATE application_form_fields
             SET key = $3, label = $4, field_type = $5, required = $6,
                 options = $7, sort_order = $8, updated_at = now()
             WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(id)
        .bind(&field.key)
        .bind(&field.label)
        .bind(&field.field_type)
        .bind(field.required)
        .bind(options)
        .bind(sort_order)
        .execute(&mut *conn)
        .await?;
        id
    } else {
        sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO application_form_fields
               (institution_id, key, label, field_type, required, options, sort_order)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id",
        )
        .bind(tenant)
        .bind(&field.key)
        .bind(&field.label)
        .bind(&field.field_type)
        .bind(field.required)
        .bind(options)
        .bind(sort_order)
        .fetch_one(&mut *conn)
        .await?
    };
    Ok(saved)
}

pub async fn set_application_field_active(
    conn: &mut PgConnection,
    tenant: Uuid,
    id: Uuid,
    active: bool,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE application_form_fields SET active = $3, updated_at = now()
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(id)
    .bind(active)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Finds an applicant for the applicant-facing document upload. The
/// application number plus the email it was filed with act as the credential.
pub async fn find_public_applicant(
    conn: &mut PgConnection,
    tenant: Uuid,
    application_no: &str,
    email: &str,
) -> DbResult<Option<(Uuid, String)>> {
    Ok(sqlx::query_as(
        "SELECT id, full_name FROM applicants
         WHERE institution_id = $1 AND application_no = $2
           AND lower(email) = lower($3)",
    )
    .bind(tenant)
    .bind(application_no.trim())
    .bind(email.trim())
    .fetch_optional(conn)
    .await?)
}

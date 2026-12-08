//! Academic master data: campuses, years, terms, departments, programs,
//! batches, sections, subjects and holidays.

use chrono::NaiveDate;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct CampusRow {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AcademicYearRow {
    pub id: Uuid,
    pub label: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub is_current: bool,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct TermRow {
    pub id: Uuid,
    pub academic_year_id: Uuid,
    pub name: String,
    pub sequence: i16,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub is_current: bool,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DepartmentRow {
    pub id: Uuid,
    pub campus_id: Option<Uuid>,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ProgramRow {
    pub id: Uuid,
    pub department_id: Uuid,
    pub name: String,
    pub code: String,
    pub level: String,
    pub duration_terms: i16,
    pub credits_required: i32,
    pub is_active: bool,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct BatchRow {
    pub id: Uuid,
    pub program_id: Uuid,
    pub academic_year_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SectionRow {
    pub id: Uuid,
    pub batch_id: Uuid,
    pub name: String,
    pub capacity: i32,
    pub room_id: Option<Uuid>,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SubjectRow {
    pub id: Uuid,
    pub program_id: Option<Uuid>,
    pub name: String,
    pub code: String,
    pub credits: i16,
    pub subject_type: String,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct HolidayRow {
    pub id: Uuid,
    pub name: String,
    pub holiday_on: NaiveDate,
    pub kind: String,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct Lookup {
    pub id: Uuid,
    pub label: String,
}

pub async fn list_campuses(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<CampusRow>> {
    sqlx::query_as::<_, CampusRow>(
        "SELECT id, name, code, is_active FROM campuses WHERE institution_id = $1 ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn list_academic_years(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<AcademicYearRow>> {
    sqlx::query_as::<_, AcademicYearRow>(
        "SELECT id, label, starts_on, ends_on, is_current FROM academic_years
         WHERE institution_id = $1 ORDER BY starts_on DESC",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn list_terms(
    conn: &mut PgConnection,
    tenant: Uuid,
    academic_year_id: Option<Uuid>,
) -> DbResult<Vec<TermRow>> {
    sqlx::query_as::<_, TermRow>(
        "SELECT id, academic_year_id, name, sequence, starts_on, ends_on, is_current
         FROM terms
         WHERE institution_id = $1 AND ($2::uuid IS NULL OR academic_year_id = $2)
         ORDER BY starts_on",
    )
    .bind(tenant)
    .bind(academic_year_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn current_term(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Option<TermRow>> {
    sqlx::query_as::<_, TermRow>(
        "SELECT id, academic_year_id, name, sequence, starts_on, ends_on, is_current
         FROM terms WHERE institution_id = $1 AND is_current LIMIT 1",
    )
    .bind(tenant)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

pub async fn list_departments(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<DepartmentRow>> {
    sqlx::query_as::<_, DepartmentRow>(
        "SELECT id, campus_id, name, code FROM departments WHERE institution_id = $1 ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn list_programs(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<ProgramRow>> {
    sqlx::query_as::<_, ProgramRow>(
        "SELECT id, department_id, name, code, level, duration_terms, credits_required, is_active
         FROM programs WHERE institution_id = $1 ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn create_program(
    conn: &mut PgConnection,
    tenant: Uuid,
    department_id: Uuid,
    name: &str,
    code: &str,
    level: &str,
    duration_terms: i16,
    credits_required: i32,
) -> DbResult<Uuid> {
    if name.trim().is_empty() || code.trim().is_empty() {
        return Err(DbError::Domain(campus_domain::DomainError::validation(
            "program name and code are required",
        )));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO programs (institution_id, department_id, name, code, level, duration_terms, credits_required)
         VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(tenant)
    .bind(department_id)
    .bind(name.trim())
    .bind(code.trim().to_uppercase())
    .bind(level)
    .bind(duration_terms)
    .bind(credits_required)
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "program"))?;
    Ok(row.0)
}

pub async fn list_batches(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<BatchRow>> {
    sqlx::query_as::<_, BatchRow>(
        "SELECT id, program_id, academic_year_id, name FROM batches
         WHERE institution_id = $1 ORDER BY name DESC",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn list_sections(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<SectionRow>> {
    sqlx::query_as::<_, SectionRow>(
        "SELECT id, batch_id, name, capacity, room_id FROM sections
         WHERE institution_id = $1 ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn list_subjects(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<SubjectRow>> {
    sqlx::query_as::<_, SubjectRow>(
        "SELECT id, program_id, name, code, credits, subject_type FROM subjects
         WHERE institution_id = $1 ORDER BY code",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn create_subject(
    conn: &mut PgConnection,
    tenant: Uuid,
    program_id: Option<Uuid>,
    name: &str,
    code: &str,
    credits: i16,
    subject_type: &str,
) -> DbResult<Uuid> {
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO subjects (institution_id, program_id, name, code, credits, subject_type)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(tenant)
    .bind(program_id)
    .bind(name.trim())
    .bind(code.trim().to_uppercase())
    .bind(credits)
    .bind(subject_type)
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "subject"))?;
    Ok(row.0)
}

pub async fn list_holidays(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<HolidayRow>> {
    sqlx::query_as::<_, HolidayRow>(
        "SELECT id, name, holiday_on, kind FROM holidays
         WHERE institution_id = $1 ORDER BY holiday_on",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn create_holiday(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    holiday_on: NaiveDate,
    kind: &str,
) -> DbResult<Uuid> {
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO holidays (institution_id, name, holiday_on, kind) VALUES ($1,$2,$3,$4) RETURNING id",
    )
    .bind(tenant)
    .bind(name.trim())
    .bind(holiday_on)
    .bind(kind)
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "holiday"))?;
    Ok(row.0)
}

/// Small key/value lookups used by forms.
pub async fn program_lookup(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT id, name || ' (' || code || ')' AS label FROM programs
         WHERE institution_id = $1 AND is_active ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn subject_lookup(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT id, code || ' · ' || name AS label FROM subjects
         WHERE institution_id = $1 ORDER BY code",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

pub async fn section_lookup(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT s.id, b.name || ' / ' || s.name AS label
         FROM sections s JOIN batches b ON b.id = s.batch_id
         WHERE s.institution_id = $1 ORDER BY b.name, s.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Institution header used by sessions and every screen.
#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct InstitutionRow {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_name: Option<String>,
    pub timezone: String,
    pub currency: String,
    pub locale: String,
    pub term_label: String,
    pub is_active: bool,
}

pub async fn get_institution(
    conn: &mut PgConnection,
    id: Uuid,
) -> DbResult<Option<InstitutionRow>> {
    sqlx::query_as::<_, InstitutionRow>(
        "SELECT id, slug, name, short_name, timezone, currency, locale, term_label, is_active
         FROM institutions WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(conn)
    .await
    .map_err(DbError::from)
}

pub async fn create_department(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    code: &str,
) -> DbResult<Uuid> {
    if name.trim().is_empty() || code.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "department",
                "name and code are required",
            ),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO departments (institution_id, name, code) VALUES ($1,$2,$3) RETURNING id",
    )
    .bind(tenant)
    .bind(name.trim())
    .bind(code.trim().to_uppercase())
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "department"))?;
    Ok(row.0)
}

pub async fn create_section(
    conn: &mut PgConnection,
    tenant: Uuid,
    batch_id: Uuid,
    name: &str,
    capacity: i32,
) -> DbResult<Uuid> {
    if name.trim().is_empty() || capacity <= 0 {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "section",
                "name is required and capacity must be positive",
            ),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO sections (institution_id, batch_id, name, capacity)
         VALUES ($1,$2,$3,$4) RETURNING id",
    )
    .bind(tenant)
    .bind(batch_id)
    .bind(name.trim())
    .bind(capacity)
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "section"))?;
    Ok(row.0)
}

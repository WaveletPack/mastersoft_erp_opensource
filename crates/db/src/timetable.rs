//! Timetable entries and faculty options.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::academic::Lookup;
use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct EntryRow {
    pub id: Uuid,
    pub term_id: Option<Uuid>,
    pub section_id: Uuid,
    pub section_name: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub faculty_user_id: Uuid,
    pub faculty_name: String,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    pub weekday: i16,
    pub start_minute: i16,
    pub end_minute: i16,
}

const ENTRY_COLUMNS: &str = "t.id, t.term_id, t.section_id, sec.name AS section_name,
    t.subject_id, sub.name AS subject_name, t.faculty_user_id, u.display_name AS faculty_name,
    t.room_id, r.name AS room_name, t.weekday, t.start_minute, t.end_minute";

const ENTRY_JOINS: &str = "FROM timetable_entries t
    JOIN sections sec ON sec.id = t.section_id
    JOIN subjects sub ON sub.id = t.subject_id
    JOIN users u ON u.id = t.faculty_user_id
    LEFT JOIN rooms r ON r.id = t.room_id";

pub async fn list_entries(
    conn: &mut PgConnection,
    tenant: Uuid,
    section_id: Option<Uuid>,
    term_id: Option<Uuid>,
) -> DbResult<Vec<EntryRow>> {
    let sql = format!(
        "SELECT {ENTRY_COLUMNS} {ENTRY_JOINS}
         WHERE t.institution_id = $1
           AND ($2::uuid IS NULL OR t.section_id = $2)
           AND ($3::uuid IS NULL OR t.term_id = $3)
         ORDER BY t.weekday, t.start_minute"
    );
    sqlx::query_as::<_, EntryRow>(&sql)
        .bind(tenant)
        .bind(section_id)
        .bind(term_id)
        .fetch_all(conn)
        .await
        .map_err(DbError::from)
}

/// All entries in the tenant, capped, for clash checking.
pub async fn all_entries(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<EntryRow>> {
    let sql = format!(
        "SELECT {ENTRY_COLUMNS} {ENTRY_JOINS}
         WHERE t.institution_id = $1
         ORDER BY t.weekday, t.start_minute LIMIT 5000"
    );
    sqlx::query_as::<_, EntryRow>(&sql)
        .bind(tenant)
        .fetch_all(conn)
        .await
        .map_err(DbError::from)
}

#[derive(Debug, Clone)]
pub struct NewEntry {
    pub term_id: Option<Uuid>,
    pub section_id: Uuid,
    pub subject_id: Uuid,
    pub faculty_user_id: Uuid,
    pub room_id: Option<Uuid>,
    pub weekday: i16,
    pub start_minute: i16,
    pub end_minute: i16,
}

pub async fn create_entry(
    conn: &mut PgConnection,
    tenant: Uuid,
    entry: &NewEntry,
) -> DbResult<Uuid> {
    if entry.weekday < 1 || entry.weekday > 7 {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("weekday", "must be 1-7"),
        ));
    }
    if entry.start_minute >= entry.end_minute || entry.end_minute > 1440 {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(
                "slot",
                "start must be before end and within the day",
            ),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO timetable_entries
           (institution_id, term_id, section_id, subject_id, faculty_user_id, room_id,
            weekday, start_minute, end_minute)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
         RETURNING id",
    )
    .bind(tenant)
    .bind(entry.term_id)
    .bind(entry.section_id)
    .bind(entry.subject_id)
    .bind(entry.faculty_user_id)
    .bind(entry.room_id)
    .bind(entry.weekday)
    .bind(entry.start_minute)
    .bind(entry.end_minute)
    .fetch_one(conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "timetable entry"))?;
    Ok(row.0)
}

pub async fn delete_entry(conn: &mut PgConnection, tenant: Uuid, id: Uuid) -> DbResult<bool> {
    let result = sqlx::query("DELETE FROM timetable_entries WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Users holding the faculty role template.
pub async fn faculty_options(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT DISTINCT u.id, u.display_name AS label
         FROM users u
         JOIN user_roles ur ON ur.user_id = u.id
         JOIN roles r ON r.id = ur.role_id
         WHERE u.institution_id = $1 AND u.deleted_at IS NULL
           AND (r.template = 'faculty' OR r.template = 'hod')
         ORDER BY u.display_name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

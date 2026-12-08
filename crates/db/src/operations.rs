//! Create operations for the read-only module pages, so each module has at
//! least one real write path. Field names are static per module.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

fn required<'a>(values: &'a BTreeMap<String, String>, key: &str) -> DbResult<&'a str> {
    values
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            DbError::Domain(campus_domain::DomainError::field_validation(
                key, "required",
            ))
        })
}

fn optional<'a>(values: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    values
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

fn parse_number<T: std::str::FromStr>(values: &BTreeMap<String, String>, key: &str) -> DbResult<T> {
    required(values, key)?.parse().map_err(|_| {
        DbError::Domain(campus_domain::DomainError::field_validation(
            key,
            "invalid number",
        ))
    })
}

fn parse_timestamp(values: &BTreeMap<String, String>, key: &str) -> DbResult<DateTime<Utc>> {
    let raw = required(values, key)?;
    if let Ok(parsed) = DateTime::parse_from_rfc3339(raw) {
        return Ok(parsed.with_timezone(&Utc));
    }
    NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M")
        .map(|naive| naive.and_utc())
        .map_err(|_| {
            DbError::Domain(campus_domain::DomainError::field_validation(
                key,
                "use YYYY-MM-DDTHH:MM",
            ))
        })
}

/// Inserts a record for `module` and returns its id.
pub async fn create(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    values: &BTreeMap<String, String>,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    let row: (Uuid,) = match module {
        "events" => {
            let starts = parse_timestamp(values, "starts_at")?;
            let ends = parse_timestamp(values, "ends_at")?;
            if ends < starts {
                return Err(DbError::Domain(
                    campus_domain::DomainError::field_validation(
                        "ends_at",
                        "must be after the start",
                    ),
                ));
            }
            sqlx::query_as(
                "INSERT INTO events (institution_id, title, description, starts_at, ends_at, venue, created_by)
                 VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
            )
            .bind(tenant)
            .bind(required(values, "title")?)
            .bind(optional(values, "description").unwrap_or(""))
            .bind(starts)
            .bind(ends)
            .bind(optional(values, "venue"))
            .bind(actor)
            .fetch_one(&mut *conn)
            .await?
        }
        "helpdesk" => {
            let priority = optional(values, "priority").unwrap_or("normal");
            if !["low", "normal", "high", "urgent"].contains(&priority) {
                return Err(DbError::Domain(
                    campus_domain::DomainError::field_validation("priority", "invalid priority"),
                ));
            }
            sqlx::query_as(
                "INSERT INTO helpdesk_tickets
                   (institution_id, requester_user_id, category, subject, description, priority, sla_due_at)
                 VALUES ($1,$2,$3,$4,$5,$6, now() + interval '24 hours') RETURNING id",
            )
            .bind(tenant)
            .bind(actor)
            .bind(optional(values, "category").unwrap_or("general"))
            .bind(required(values, "subject")?)
            .bind(optional(values, "description").unwrap_or(""))
            .bind(priority)
            .fetch_one(&mut *conn)
            .await?
        }
        "library" => {
            sqlx::query_as(
                "INSERT INTO library_books (institution_id, isbn, title, author, publisher)
                 VALUES ($1,$2,$3,$4,$5) RETURNING id",
            )
            .bind(tenant)
            .bind(optional(values, "isbn"))
            .bind(required(values, "title")?)
            .bind(optional(values, "author").unwrap_or(""))
            .bind(optional(values, "publisher"))
            .fetch_one(&mut *conn)
            .await?
        }
        "transport" => {
            let fee: i64 = if optional(values, "fee_minor").is_some() {
                parse_number(values, "fee_minor")?
            } else {
                0
            };
            if fee < 0 {
                return Err(DbError::Domain(
                    campus_domain::DomainError::field_validation("fee_minor", "cannot be negative"),
                ));
            }
            sqlx::query_as(
                "INSERT INTO transport_routes (institution_id, name, code, fee_minor)
                 VALUES ($1,$2,$3,$4) RETURNING id",
            )
            .bind(tenant)
            .bind(required(values, "name")?)
            .bind(required(values, "code")?)
            .bind(fee)
            .fetch_one(&mut *conn)
            .await?
        }
        "lms" => {
            sqlx::query_as(
                "INSERT INTO lms_courses (institution_id, title, description, faculty_user_id)
                 VALUES ($1,$2,$3,$4) RETURNING id",
            )
            .bind(tenant)
            .bind(required(values, "title")?)
            .bind(optional(values, "description").unwrap_or(""))
            .bind(actor)
            .fetch_one(&mut *conn)
            .await?
        }
        "inventory" => {
            sqlx::query_as(
                "INSERT INTO inventory_items (institution_id, sku, name, category)
                 VALUES ($1,$2,$3,$4) RETURNING id",
            )
            .bind(tenant)
            .bind(required(values, "sku")?)
            .bind(required(values, "name")?)
            .bind(optional(values, "category"))
            .fetch_one(&mut *conn)
            .await?
        }
        "placement" => {
            sqlx::query_as(
                "INSERT INTO placement_companies (institution_id, name, sector)
                 VALUES ($1,$2,$3) RETURNING id",
            )
            .bind(tenant)
            .bind(required(values, "name")?)
            .bind(optional(values, "sector"))
            .fetch_one(&mut *conn)
            .await?
        }
        "accreditation" => {
            sqlx::query_as(
                "INSERT INTO accreditation_frameworks (institution_id, name, version)
                 VALUES ($1,$2,$3) RETURNING id",
            )
            .bind(tenant)
            .bind(required(values, "name")?)
            .bind(optional(values, "version").unwrap_or("v1"))
            .fetch_one(&mut *conn)
            .await?
        }
        other => {
            return Err(DbError::Domain(campus_domain::DomainError::validation(
                format!("module {other} has no create operation"),
            )));
        }
    };
    Ok(row.0)
}

/// Editable column per module page. Static allow-list; never user input.
fn editable(module: &str) -> Option<(&'static str, &'static str)> {
    match module {
        "events" => Some(("events", "title")),
        "inventory" => Some(("inventory_items", "name")),
        "lms" => Some(("lms_courses", "title")),
        "hr" => Some(("staff", "designation")),
        "alumni" => Some(("alumni_records", "current_company")),
        _ => None,
    }
}

/// Deletes one record from a module page.
pub async fn delete(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    id: Uuid,
) -> DbResult<bool> {
    let (table, _) = editable(module).ok_or_else(|| {
        DbError::Domain(campus_domain::DomainError::validation(format!(
            "module {module} has no delete operation"
        )))
    })?;
    let sql = format!("DELETE FROM {table} WHERE institution_id = $1 AND id = $2");
    let result = sqlx::query(&sql)
        .bind(tenant)
        .bind(id)
        .execute(conn)
        .await
        .map_err(|e| DbError::from_sqlx(e, module))?;
    Ok(result.rows_affected() > 0)
}

/// Updates the primary editable field of a module record.
pub async fn update(
    conn: &mut PgConnection,
    tenant: Uuid,
    module: &str,
    id: Uuid,
    value: &str,
) -> DbResult<bool> {
    let (table, column) = editable(module).ok_or_else(|| {
        DbError::Domain(campus_domain::DomainError::validation(format!(
            "module {module} has no update operation"
        )))
    })?;
    if value.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation(column, "cannot be empty"),
        ));
    }
    let sql = format!("UPDATE {table} SET {column} = $3 WHERE institution_id = $1 AND id = $2");
    let result = sqlx::query(&sql)
        .bind(tenant)
        .bind(id)
        .bind(value.trim())
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct EventRegistrationRow {
    pub id: Uuid,
    pub event_id: Uuid,
    pub event_title: String,
    pub starts_at: DateTime<Utc>,
    pub venue: Option<String>,
    pub user_name: String,
    pub registered_at: DateTime<Utc>,
    pub attended: bool,
}

/// Registers a user for an event. Idempotent: a repeat returns the existing
/// registration.
pub async fn register_event(
    conn: &mut PgConnection,
    tenant: Uuid,
    event_id: Uuid,
    user_id: Uuid,
) -> DbResult<Uuid> {
    let event: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM events WHERE institution_id = $1 AND id = $2")
            .bind(tenant)
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await?;
    if event.is_none() {
        return Err(DbError::NotFound);
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO event_registrations (institution_id, event_id, user_id)
         VALUES ($1, $2, $3)
         ON CONFLICT (event_id, user_id) DO UPDATE SET registered_at = event_registrations.registered_at
         RETURNING id",
    )
    .bind(tenant)
    .bind(event_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn unregister_event(
    conn: &mut PgConnection,
    tenant: Uuid,
    event_id: Uuid,
    user_id: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "DELETE FROM event_registrations
         WHERE institution_id = $1 AND event_id = $2 AND user_id = $3 AND NOT attended",
    )
    .bind(tenant)
    .bind(event_id)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn list_event_registrations(
    conn: &mut PgConnection,
    tenant: Uuid,
    event_id: Option<Uuid>,
    user_id: Option<Uuid>,
    limit: i64,
) -> DbResult<Vec<EventRegistrationRow>> {
    Ok(sqlx::query_as::<_, EventRegistrationRow>(
        "SELECT r.id, r.event_id, e.title AS event_title, e.starts_at, e.venue,
                u.display_name AS user_name, r.registered_at, r.attended
         FROM event_registrations r
         JOIN events e ON e.id = r.event_id
         JOIN users u ON u.id = r.user_id
         WHERE r.institution_id = $1
           AND ($2::uuid IS NULL OR r.event_id = $2)
           AND ($3::uuid IS NULL OR r.user_id = $3)
         ORDER BY e.starts_at DESC, r.registered_at
         LIMIT $4",
    )
    .bind(tenant)
    .bind(event_id)
    .bind(user_id)
    .bind(limit.clamp(1, 500))
    .fetch_all(conn)
    .await?)
}

pub async fn mark_event_attended(
    conn: &mut PgConnection,
    tenant: Uuid,
    registration_id: Uuid,
    attended: bool,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE event_registrations SET attended = $3
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(registration_id)
    .bind(attended)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

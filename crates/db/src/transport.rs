//! Transport routes, stops, vehicles and student allocations.

use chrono::{DateTime, NaiveTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::academic::Lookup;
use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct RouteRow {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub start_point: Option<String>,
    pub end_point: Option<String>,
    pub fee_minor: i64,
    pub is_active: bool,
    pub stops: i64,
    pub allocated: i64,
}

pub async fn list_routes(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<RouteRow>> {
    sqlx::query_as::<_, RouteRow>(
        r#"SELECT r.id, r.name, r.code, r.start_point, r.end_point, r.fee_minor, r.is_active,
                  (SELECT count(*) FROM transport_stops s WHERE s.route_id = r.id)::bigint AS stops,
                  (SELECT count(*) FROM transport_allocations a WHERE a.route_id = r.id AND a.status = 'active')::bigint AS allocated
           FROM transport_routes r
           WHERE r.institution_id = $1
           ORDER BY r.name"#,
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct StopRow {
    pub id: Uuid,
    pub name: String,
    pub sequence: i16,
    pub pickup_time: Option<NaiveTime>,
    pub drop_time: Option<NaiveTime>,
}

pub async fn list_stops(
    conn: &mut PgConnection,
    tenant: Uuid,
    route_id: Uuid,
) -> DbResult<Vec<StopRow>> {
    sqlx::query_as::<_, StopRow>(
        "SELECT id, name, sequence, pickup_time, drop_time
         FROM transport_stops
         WHERE institution_id = $1 AND route_id = $2
         ORDER BY sequence",
    )
    .bind(tenant)
    .bind(route_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AllocationRow {
    pub id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub route_name: String,
    pub stop_name: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_allocations(
    conn: &mut PgConnection,
    tenant: Uuid,
    active_only: bool,
    limit: i64,
) -> DbResult<Vec<AllocationRow>> {
    sqlx::query_as::<_, AllocationRow>(
        r#"SELECT a.id, st.full_name AS student_name, st.admission_number,
                  r.name AS route_name, s.name AS stop_name, a.status, a.created_at
           FROM transport_allocations a
           JOIN students st ON st.id = a.student_id
           JOIN transport_routes r ON r.id = a.route_id
           LEFT JOIN transport_stops s ON s.id = a.stop_id
           WHERE a.institution_id = $1 AND (NOT $2 OR a.status = 'active')
           ORDER BY a.created_at DESC LIMIT $3"#,
    )
    .bind(tenant)
    .bind(active_only)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Allocates a student to a route/stop for the current academic year.
pub async fn allocate(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    route_id: Uuid,
    stop_id: Option<Uuid>,
    academic_year_id: Option<Uuid>,
) -> DbResult<Uuid> {
    let route: Option<(bool,)> = sqlx::query_as(
        "SELECT is_active FROM transport_routes WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(route_id)
    .fetch_optional(&mut *conn)
    .await?;
    match route {
        Some((true,)) => {}
        Some(_) => return Err(DbError::Conflict("route is inactive".into())),
        None => return Err(DbError::NotFound),
    }
    if let Some(stop_id) = stop_id {
        let stop: Option<(Uuid,)> = sqlx::query_as(
            "SELECT route_id FROM transport_stops WHERE institution_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(stop_id)
        .fetch_optional(&mut *conn)
        .await?;
        match stop {
            Some((owner,)) if owner == route_id => {}
            Some(_) => return Err(DbError::Conflict("stop belongs to another route".into())),
            None => return Err(DbError::NotFound),
        }
    }
    let student: Option<(String,)> = sqlx::query_as(
        "SELECT status FROM students WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    match student {
        Some((status,)) if status == "active" => {}
        Some(_) => return Err(DbError::Conflict("student is not active".into())),
        None => return Err(DbError::NotFound),
    }
    if let Some(year) = academic_year_id {
        let existing: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM transport_allocations
             WHERE institution_id = $1 AND student_id = $2 AND academic_year_id = $3",
        )
        .bind(tenant)
        .bind(student_id)
        .bind(year)
        .fetch_optional(&mut *conn)
        .await?;
        if existing.is_some() {
            return Err(DbError::Conflict(
                "student already has a transport allocation this year".into(),
            ));
        }
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO transport_allocations
           (institution_id, student_id, route_id, stop_id, academic_year_id, status)
         VALUES ($1,$2,$3,$4,$5,'active') RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(route_id)
    .bind(stop_id)
    .bind(academic_year_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn cancel_allocation(
    conn: &mut PgConnection,
    tenant: Uuid,
    allocation_id: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE transport_allocations SET status = 'cancelled', updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'active'",
    )
    .bind(tenant)
    .bind(allocation_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn stop_options(
    conn: &mut PgConnection,
    tenant: Uuid,
    route_id: Uuid,
) -> DbResult<Vec<Lookup>> {
    sqlx::query_as::<_, Lookup>(
        "SELECT id, sequence || ' · ' || name AS label FROM transport_stops
         WHERE institution_id = $1 AND route_id = $2 ORDER BY sequence",
    )
    .bind(tenant)
    .bind(route_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct VehicleRow {
    pub id: Uuid,
    pub registration_no: String,
    pub capacity: i32,
    pub model: Option<String>,
    pub insurance_expiry: Option<chrono::NaiveDate>,
    pub fitness_expiry: Option<chrono::NaiveDate>,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct DriverRow {
    pub id: Uuid,
    pub name: String,
    pub phone: Option<String>,
    pub license_no: String,
    pub license_expiry: Option<chrono::NaiveDate>,
}

pub async fn list_vehicles(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<VehicleRow>> {
    Ok(sqlx::query_as::<_, VehicleRow>(
        "SELECT id, registration_no, capacity, model, insurance_expiry, fitness_expiry
         FROM transport_vehicles
         WHERE institution_id = $1
         ORDER BY registration_no",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_vehicle(
    conn: &mut PgConnection,
    tenant: Uuid,
    registration_no: &str,
    capacity: i32,
    model: Option<&str>,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if registration_no.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a vehicle needs a registration number",
        )));
    }
    if capacity <= 0 || capacity > 200 {
        return Err(DbError::Domain(DomainError::validation(
            "capacity must be between 1 and 200",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO transport_vehicles (institution_id, registration_no, capacity, model)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(registration_no.trim().to_uppercase())
    .bind(capacity)
    .bind(model.map(str::trim).filter(|v| !v.is_empty()))
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "vehicle"))?;
    Ok(id)
}

pub async fn list_drivers(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<DriverRow>> {
    Ok(sqlx::query_as::<_, DriverRow>(
        "SELECT id, name, phone, license_no, license_expiry
         FROM transport_drivers
         WHERE institution_id = $1
         ORDER BY name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_driver(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    phone: Option<&str>,
    license_no: &str,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() || license_no.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a driver needs a name and a licence number",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO transport_drivers (institution_id, name, phone, license_no)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(name.trim())
    .bind(phone.map(str::trim).filter(|v| !v.is_empty()))
    .bind(license_no.trim().to_uppercase())
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "driver"))?;
    Ok(id)
}

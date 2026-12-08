//! Hostel occupancy, allotment, vacating and visitor log.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct RoomRow {
    pub id: Uuid,
    pub building_name: String,
    pub room_number: String,
    pub room_type: String,
    pub capacity: i16,
    pub occupied: i64,
    pub fee_minor: i64,
}

pub async fn list_rooms(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<RoomRow>> {
    sqlx::query_as::<_, RoomRow>(
        r#"SELECT r.id, b.name AS building_name, r.room_number, r.room_type, r.capacity,
                  (SELECT count(*) FROM hostel_beds bed WHERE bed.room_id = r.id AND bed.status = 'occupied')::bigint AS occupied,
                  r.fee_minor
           FROM hostel_rooms r JOIN hostel_buildings b ON b.id = r.building_id
           WHERE r.institution_id = $1
           ORDER BY b.name, r.room_number"#,
    )
    .bind(tenant)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct BedRow {
    pub id: Uuid,
    pub bed_label: String,
    pub status: String,
    pub occupant_name: Option<String>,
    pub admission_number: Option<String>,
}

pub async fn list_beds(
    conn: &mut PgConnection,
    tenant: Uuid,
    room_id: Uuid,
) -> DbResult<Vec<BedRow>> {
    sqlx::query_as::<_, BedRow>(
        r#"SELECT bed.id, bed.bed_label, bed.status,
                  st.full_name AS occupant_name, st.admission_number
           FROM hostel_beds bed
           LEFT JOIN hostel_allotments a ON a.bed_id = bed.id AND a.status = 'active'
           LEFT JOIN students st ON st.id = a.student_id
           WHERE bed.institution_id = $1 AND bed.room_id = $2
           ORDER BY bed.bed_label"#,
    )
    .bind(tenant)
    .bind(room_id)
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

/// Allots a vacant bed. Locks the bed so two wardens cannot allot it twice.
pub async fn allot(
    conn: &mut PgConnection,
    tenant: Uuid,
    bed_id: Uuid,
    student_id: Uuid,
    academic_year_id: Option<Uuid>,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    let bed: Option<(String,)> = sqlx::query_as(
        "SELECT status FROM hostel_beds WHERE institution_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(bed_id)
    .fetch_optional(&mut *conn)
    .await?;
    match bed {
        Some((status,)) if status == "vacant" => {}
        Some(_) => return Err(DbError::Conflict("bed is not vacant".into())),
        None => return Err(DbError::NotFound),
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
    let (allotment,): (Uuid,) = sqlx::query_as(
        "INSERT INTO hostel_allotments (institution_id, student_id, bed_id, academic_year_id, allotted_on, status)
         VALUES ($1,$2,$3,$4,CURRENT_DATE,'active') RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(bed_id)
    .bind(academic_year_id)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query("UPDATE hostel_beds SET status = 'occupied' WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(bed_id)
        .execute(&mut *conn)
        .await?;
    let _ = actor;
    Ok(allotment)
}

/// Vacates an active allotment and frees its bed.
pub async fn vacate(conn: &mut PgConnection, tenant: Uuid, allotment_id: Uuid) -> DbResult<bool> {
    let bed: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE hostel_allotments
         SET status = 'vacated', vacated_on = CURRENT_DATE, updated_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'active'
         RETURNING bed_id",
    )
    .bind(tenant)
    .bind(allotment_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((bed_id,)) = bed else {
        return Ok(false);
    };
    sqlx::query("UPDATE hostel_beds SET status = 'vacant' WHERE institution_id = $1 AND id = $2")
        .bind(tenant)
        .bind(bed_id)
        .execute(&mut *conn)
        .await?;
    Ok(true)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AllotmentRow {
    pub id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub room_number: String,
    pub bed_label: String,
    pub allotted_on: NaiveDate,
    pub status: String,
}

pub async fn list_allotments(
    conn: &mut PgConnection,
    tenant: Uuid,
    active_only: bool,
    limit: i64,
) -> DbResult<Vec<AllotmentRow>> {
    sqlx::query_as::<_, AllotmentRow>(
        r#"SELECT a.id, st.full_name AS student_name, st.admission_number,
                  r.room_number, bed.bed_label, a.allotted_on, a.status
           FROM hostel_allotments a
           JOIN students st ON st.id = a.student_id
           JOIN hostel_beds bed ON bed.id = a.bed_id
           JOIN hostel_rooms r ON r.id = bed.room_id
           WHERE a.institution_id = $1 AND (NOT $2 OR a.status = 'active')
           ORDER BY a.allotted_on DESC LIMIT $3"#,
    )
    .bind(tenant)
    .bind(active_only)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct VisitorRow {
    pub id: Uuid,
    pub student_name: String,
    pub visitor_name: String,
    pub relation: Option<String>,
    pub purpose: Option<String>,
    pub in_at: DateTime<Utc>,
    pub out_at: Option<DateTime<Utc>>,
}

pub async fn list_visitors(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<VisitorRow>> {
    sqlx::query_as::<_, VisitorRow>(
        r#"SELECT v.id, st.full_name AS student_name, v.visitor_name, v.relation, v.purpose,
                  v.in_at, v.out_at
           FROM hostel_visitors v JOIN students st ON st.id = v.student_id
           WHERE v.institution_id = $1
           ORDER BY v.in_at DESC LIMIT $2"#,
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

#[allow(clippy::too_many_arguments)]
pub async fn log_visitor(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    visitor_name: &str,
    relation: Option<&str>,
    phone: Option<&str>,
    purpose: Option<&str>,
    actor: Option<Uuid>,
) -> DbResult<Uuid> {
    if visitor_name.trim().is_empty() {
        return Err(DbError::Domain(
            campus_domain::DomainError::field_validation("visitor_name", "required"),
        ));
    }
    let row: (Uuid,) = sqlx::query_as(
        "INSERT INTO hostel_visitors (institution_id, student_id, visitor_name, relation, phone, purpose, recorded_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(visitor_name.trim())
    .bind(relation)
    .bind(phone)
    .bind(purpose)
    .bind(actor)
    .fetch_one(&mut *conn)
    .await?;
    Ok(row.0)
}

pub async fn checkout_visitor(
    conn: &mut PgConnection,
    tenant: Uuid,
    visitor_id: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE hostel_visitors SET out_at = now()
         WHERE institution_id = $1 AND id = $2 AND out_at IS NULL",
    )
    .bind(tenant)
    .bind(visitor_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct OutpassRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub reason: String,
    pub from_at: DateTime<Utc>,
    pub to_at: DateTime<Utc>,
    pub status: String,
    pub decided_at: Option<DateTime<Utc>>,
}

pub async fn list_outpasses(
    conn: &mut PgConnection,
    tenant: Uuid,
    status: Option<&str>,
    limit: i64,
) -> DbResult<Vec<OutpassRow>> {
    Ok(sqlx::query_as::<_, OutpassRow>(
        "SELECT o.id, o.student_id, s.full_name AS student_name, s.admission_number,
                o.reason, o.from_at, o.to_at, o.status, o.decided_at
         FROM hostel_outpasses o
         JOIN students s ON s.id = o.student_id
         WHERE o.institution_id = $1 AND ($2::text IS NULL OR o.status = $2)
         ORDER BY o.from_at DESC
         LIMIT $3",
    )
    .bind(tenant)
    .bind(status)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

pub async fn request_outpass(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    reason: &str,
    from_at: DateTime<Utc>,
    to_at: DateTime<Utc>,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if to_at <= from_at {
        return Err(DbError::Domain(DomainError::validation(
            "the outpass ends before it starts",
        )));
    }
    if reason.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "an outpass needs a reason",
        )));
    }
    let exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM students WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if exists.is_none() {
        return Err(DbError::Domain(DomainError::not_found("student")));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO hostel_outpasses (institution_id, student_id, reason, from_at, to_at)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(reason.trim())
    .bind(from_at)
    .bind(to_at)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn decide_outpass(
    conn: &mut PgConnection,
    tenant: Uuid,
    id: Uuid,
    approve: bool,
    approved_by: Uuid,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE hostel_outpasses
         SET status = CASE WHEN $3 THEN 'approved' ELSE 'rejected' END,
             approved_by = $4,
             decided_at = now()
         WHERE institution_id = $1 AND id = $2 AND status = 'pending'",
    )
    .bind(tenant)
    .bind(id)
    .bind(approve)
    .bind(approved_by)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MessPlanRow {
    pub id: Uuid,
    pub name: String,
    pub monthly_minor: i64,
    pub is_active: bool,
    pub subscribers: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct MessSubscriptionRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub admission_number: String,
    pub plan_name: String,
    pub monthly_minor: i64,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub status: String,
}

pub async fn list_mess_plans(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<MessPlanRow>> {
    Ok(sqlx::query_as::<_, MessPlanRow>(
        "SELECT p.id, p.name, p.monthly_minor, p.is_active,
                (SELECT count(*) FROM mess_subscriptions s
                 WHERE s.mess_plan_id = p.id AND s.status = 'active')::bigint AS subscribers
         FROM mess_plans p
         WHERE p.institution_id = $1
         ORDER BY p.is_active DESC, p.name",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_mess_plan(
    conn: &mut PgConnection,
    tenant: Uuid,
    name: &str,
    monthly_minor: i64,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    if name.trim().is_empty() {
        return Err(DbError::Domain(DomainError::validation(
            "a mess plan needs a name",
        )));
    }
    if monthly_minor < 0 {
        return Err(DbError::Domain(DomainError::validation(
            "a mess plan fee cannot be negative",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO mess_plans (institution_id, name, monthly_minor)
         VALUES ($1, $2, $3)
         RETURNING id",
    )
    .bind(tenant)
    .bind(name.trim())
    .bind(monthly_minor)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn list_mess_subscriptions(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<MessSubscriptionRow>> {
    Ok(sqlx::query_as::<_, MessSubscriptionRow>(
        "SELECT s.id, s.student_id, st.full_name AS student_name, st.admission_number,
                p.name AS plan_name, p.monthly_minor, s.starts_on, s.ends_on, s.status
         FROM mess_subscriptions s
         JOIN students st ON st.id = s.student_id
         JOIN mess_plans p ON p.id = s.mess_plan_id
         WHERE s.institution_id = $1
         ORDER BY (s.status = 'active') DESC, s.starts_on DESC
         LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

/// Subscribes a student to a mess plan. A student has at most one active
/// subscription, so an existing active one must be cancelled first.
pub async fn subscribe_mess(
    conn: &mut PgConnection,
    tenant: Uuid,
    student_id: Uuid,
    mess_plan_id: Uuid,
    starts_on: NaiveDate,
) -> DbResult<Uuid> {
    use campus_domain::DomainError;
    let student: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM students WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if student.is_none() {
        return Err(DbError::Domain(DomainError::not_found("student")));
    }
    let plan: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM mess_plans WHERE institution_id = $1 AND id = $2 AND is_active",
    )
    .bind(tenant)
    .bind(mess_plan_id)
    .fetch_optional(&mut *conn)
    .await?;
    if plan.is_none() {
        return Err(DbError::Domain(DomainError::not_found("mess plan")));
    }
    let active: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM mess_subscriptions
         WHERE institution_id = $1 AND student_id = $2 AND status = 'active'",
    )
    .bind(tenant)
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await?;
    if active.is_some() {
        return Err(DbError::Domain(DomainError::conflict(
            "the student already has an active mess subscription",
        )));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO mess_subscriptions (institution_id, student_id, mess_plan_id, starts_on)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(student_id)
    .bind(mess_plan_id)
    .bind(starts_on)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn cancel_mess_subscription(
    conn: &mut PgConnection,
    tenant: Uuid,
    subscription_id: Uuid,
    ends_on: NaiveDate,
) -> DbResult<bool> {
    let result = sqlx::query(
        "UPDATE mess_subscriptions
         SET status = 'cancelled', ends_on = $3
         WHERE institution_id = $1 AND id = $2 AND status = 'active'",
    )
    .bind(tenant)
    .bind(subscription_id)
    .bind(ends_on)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

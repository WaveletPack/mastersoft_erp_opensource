//! Dashboard aggregates for role-specific home screens.

use chrono::NaiveDate;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DashboardData {
    pub students_total: i64,
    pub students_active: i64,
    pub staff_total: i64,
    pub admissions_open: i64,
    pub fee_billed_minor: i64,
    pub fee_collected_minor: i64,
    pub fee_outstanding_minor: i64,
    pub overdue_invoices: i64,
    pub library_issued: i64,
    pub open_tickets: i64,
    pub unread_notifications: i64,
    pub upcoming_exams: i64,
    pub attendance_today_bp: Option<i32>,
    pub fee_trend: Vec<(String, i64)>,
    pub admission_funnel: Vec<(String, i64)>,
    pub attendance_heatmap: Vec<(NaiveDate, Option<i32>)>,
}

pub async fn summary(
    conn: &mut PgConnection,
    tenant: Uuid,
    user_id: Uuid,
) -> DbResult<DashboardData> {
    let row: (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, Option<i32>) =
        sqlx::query_as(
            r#"SELECT
                 (SELECT count(*) FROM students WHERE institution_id = $1 AND deleted_at IS NULL)::bigint,
                 (SELECT count(*) FROM students WHERE institution_id = $1 AND deleted_at IS NULL AND status = 'active')::bigint,
                 (SELECT count(*) FROM staff WHERE institution_id = $1)::bigint,
                 (SELECT count(*) FROM admission_cycles WHERE institution_id = $1 AND status = 'open')::bigint,
                 (SELECT coalesce(sum(total_minor),0) FROM fee_invoices WHERE institution_id = $1 AND status <> 'cancelled')::bigint,
                 (SELECT coalesce(sum(paid_minor),0) FROM fee_invoices WHERE institution_id = $1 AND status <> 'cancelled')::bigint,
                 (SELECT coalesce(sum(total_minor - paid_minor),0) FROM fee_invoices WHERE institution_id = $1 AND status <> 'cancelled')::bigint,
                 (SELECT count(*) FROM fee_invoices WHERE institution_id = $1 AND due_on < CURRENT_DATE AND total_minor > paid_minor)::bigint,
                 (SELECT count(*) FROM library_loans WHERE institution_id = $1 AND status = 'issued')::bigint,
                 (SELECT count(*) FROM helpdesk_tickets WHERE institution_id = $1 AND status IN ('open','in_progress','waiting'))::bigint,
                 (SELECT count(*) FROM notifications WHERE institution_id = $1 AND recipient_user_id = $2 AND read_at IS NULL)::bigint,
                 (SELECT count(*) FROM exam_events WHERE institution_id = $1 AND exam_date >= CURRENT_DATE AND status <> 'cancelled')::bigint,
                 (SELECT avg(CASE mark WHEN 'present' THEN 10000 WHEN 'late' THEN 10000 WHEN 'absent' THEN 0 ELSE NULL END)::int
                  FROM attendance_records WHERE institution_id = $1 AND recorded_at >= CURRENT_DATE)"#,
        )
        .bind(tenant)
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?;

    let fee_trend: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT to_char(date_trunc('month', paid_at), 'Mon') AS label,
                  coalesce(sum(amount_minor), 0)::bigint
           FROM fee_payments
           WHERE institution_id = $1 AND status = 'success'
             AND paid_at >= date_trunc('month', now()) - interval '5 months'
           GROUP BY date_trunc('month', paid_at), 1
           ORDER BY date_trunc('month', paid_at)"#,
    )
    .bind(tenant)
    .fetch_all(&mut *conn)
    .await?;

    let admission_funnel: Vec<(String, i64)> = sqlx::query_as(
        "SELECT status, count(*)::bigint FROM applicants
         WHERE institution_id = $1 GROUP BY status ORDER BY count(*) DESC",
    )
    .bind(tenant)
    .fetch_all(&mut *conn)
    .await?;

    let attendance_heatmap: Vec<(NaiveDate, Option<i32>)> = sqlx::query_as(
        r#"SELECT day::date AS date,
                  (SELECT avg(CASE mark WHEN 'present' THEN 10000 WHEN 'late' THEN 10000
                                        WHEN 'absent' THEN 0 ELSE NULL END)::int
                   FROM attendance_records a
                   WHERE a.institution_id = $1 AND a.recorded_at::date = day::date) AS value
           FROM generate_series(CURRENT_DATE - 13, CURRENT_DATE, interval '1 day') AS day
           ORDER BY day"#,
    )
    .bind(tenant)
    .fetch_all(&mut *conn)
    .await?;

    Ok(DashboardData {
        students_total: row.0,
        students_active: row.1,
        staff_total: row.2,
        admissions_open: row.3,
        fee_billed_minor: row.4,
        fee_collected_minor: row.5,
        fee_outstanding_minor: row.6,
        overdue_invoices: row.7,
        library_issued: row.8,
        open_tickets: row.9,
        unread_notifications: row.10,
        upcoming_exams: row.11,
        attendance_today_bp: row.12,
        fee_trend,
        admission_funnel,
        attendance_heatmap,
    })
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct RecentActivity {
    pub id: i64,
    pub actor_name: Option<String>,
    pub action: String,
    pub entity: String,
    pub occurred_at: chrono::DateTime<chrono::Utc>,
}

pub async fn recent_activity(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<RecentActivity>> {
    sqlx::query_as::<_, RecentActivity>(
        "SELECT a.id, u.display_name AS actor_name, a.action, a.entity, a.occurred_at
         FROM audit_log a LEFT JOIN users u ON u.id = a.actor_user_id
         WHERE a.institution_id = $1
         ORDER BY a.occurred_at DESC, a.id DESC LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 50))
    .fetch_all(conn)
    .await
    .map_err(DbError::from)
}

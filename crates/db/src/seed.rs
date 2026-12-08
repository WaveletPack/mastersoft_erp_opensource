//! Idempotent demo seed. The dataset itself is literal SQL in
//! `seed/demo.sql`, which keeps UUID/JSON/numeric handling in Postgres and
//! avoids parameter-type churn.
//!
//! Demo credentials (password `Campus@123`):
//! admin, registrar, accountant, exam, hod, faculty, librarian, warden,
//! transport, hr, student, parent and applicant at `demo.campusrs.test`.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::DbResult;

pub const DEMO_SLUG: &str = "campusrs-demo";
pub const DEMO_PASSWORD: &str = "Campus@123";
pub const DEMO_EMAIL_DOMAIN: &str = "demo.campusrs.test";
pub const DEMO_INSTITUTION_ID: Uuid = Uuid::from_u128(0xaaaa_aaaa_0000_4000_8000_0000_0000_0001);

const DEMO_SQL: &str = include_str!("../../../seed/demo.sql");

#[derive(Debug, Clone)]
pub struct SeedSummary {
    pub institution_id: Uuid,
    pub students: i64,
    pub users: i64,
}

/// Creates the demo institution when absent. Safe to call on every startup.
pub async fn ensure_demo_data(conn: &mut PgConnection) -> DbResult<SeedSummary> {
    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM institutions WHERE slug = $1")
        .bind(DEMO_SLUG)
        .fetch_optional(&mut *conn)
        .await?;
    let institution_id = match existing {
        Some((id,)) => id,
        None => {
            sqlx::raw_sql(DEMO_SQL).execute(&mut *conn).await?;
            DEMO_INSTITUTION_ID
        }
    };
    // Admissions demo data is seeded once per institution.
    let (cycles,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM admission_cycles WHERE institution_id = $1")
            .bind(institution_id)
            .fetch_one(&mut *conn)
            .await?;
    if cycles == 0 {
        sqlx::raw_sql(include_str!("../../../seed/demo_admissions.sql"))
            .execute(&mut *conn)
            .await?;
    }

    // Staff/payroll demo data is seeded once per institution.
    let (staff_count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM staff WHERE institution_id = $1")
            .bind(institution_id)
            .fetch_one(&mut *conn)
            .await?;
    if staff_count == 0 {
        sqlx::raw_sql(include_str!("../../../seed/demo_hr.sql"))
            .execute(&mut *conn)
            .await?;
    }

    // OBE demo data is seeded once per institution.
    let (po_count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM obe_program_outcomes WHERE institution_id = $1")
            .bind(institution_id)
            .fetch_one(&mut *conn)
            .await?;
    if po_count == 0 {
        sqlx::raw_sql(include_str!("../../../seed/demo_obe.sql"))
            .execute(&mut *conn)
            .await?;
    }

    // Online-exam demo data is seeded once per institution.
    let (online_exam_count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM online_exams WHERE institution_id = $1")
            .bind(institution_id)
            .fetch_one(&mut *conn)
            .await?;
    if online_exam_count == 0 {
        sqlx::raw_sql(include_str!("../../../seed/demo_online_exams.sql"))
            .execute(&mut *conn)
            .await?;
    }

    // Question paper permissions, settings and extra faculty. Idempotent, so
    // it also upgrades an existing demo database.
    sqlx::raw_sql(include_str!("../../../seed/demo_qpms.sql"))
        .execute(&mut *conn)
        .await?;

    let (students,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM students WHERE institution_id = $1")
            .bind(institution_id)
            .fetch_one(&mut *conn)
            .await?;
    let (users,): (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE institution_id = $1")
        .bind(institution_id)
        .fetch_one(&mut *conn)
        .await?;
    Ok(SeedSummary {
        institution_id,
        students,
        users,
    })
}

//! Exercises every generic module directory query against the live database.
//! `DATABASE_URL=... cargo run -p campus-db --example directory_check`

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let db = campus_db::Db::connect(&url, 5).await?;
    let mut conn = db.pool().acquire().await?;
    let tenant = uuid::Uuid::parse_str("aaaaaaaa-0000-4000-8000-000000000001")?;
    let modules = [
        "admissions",
        "timetable",
        "library",
        "hostel",
        "transport",
        "lms",
        "placement",
        "hr",
        "payroll",
        "obe",
        "online_exams",
        "accreditation",
        "helpdesk",
        "events",
        "alumni",
        "inventory",
        "users",
        "roles",
        "notifications",
        "reports",
        "audit",
    ];
    let mut failures = 0;
    for module in modules {
        match campus_db::directory::overview(&mut conn, tenant, module, 5).await {
            Ok(overview) => println!("{module:<16} ok  count={}", overview.count),
            Err(error) => {
                failures += 1;
                println!("{module:<16} ERR {error}");
            }
        }
    }
    if failures > 0 {
        return Err(format!("{failures} module directories failed").into());
    }
    Ok(())
}

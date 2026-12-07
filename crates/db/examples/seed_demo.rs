//! Seeds the demo institution: `DATABASE_URL=... cargo run -p campus-db --example seed_demo`

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let db = campus_db::Db::connect(&url, 5).await?;
    let mut tx = db.pool().begin().await?;
    let summary = campus_db::seed::ensure_demo_data(&mut tx).await?;
    tx.commit().await?;
    println!(
        "seeded institution {} with {} students and {} users",
        summary.institution_id, summary.students, summary.users
    );
    Ok(())
}

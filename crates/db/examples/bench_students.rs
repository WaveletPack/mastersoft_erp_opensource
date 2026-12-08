//! Student directory benchmark against 50,000 students.
//!
//! Inserts 50k students inside a transaction, runs the list query 30 times for
//! several filter/offset combinations, prints p50/p95 latencies, then rolls
//! everything back. `DATABASE_URL=... cargo run --release -p campus-db --example bench_students`

use std::error::Error;
use std::time::Instant;

use campus_db::students::{StudentFilter, list_students};

fn percentile(mut samples: Vec<f64>, p: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(f64::total_cmp);
    let index = (((samples.len() - 1) as f64) * p).round() as usize;
    samples[index]
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let db = campus_db::Db::connect(&url, 5).await?;
    let mut tx = db.pool().begin().await?;
    let tenant = uuid::Uuid::parse_str("aaaaaaaa-0000-4000-8000-000000000001")?;
    sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await?;

    let inserted = sqlx::query(
        r#"INSERT INTO students
             (institution_id, program_id, batch_id, section_id, admission_number, roll_number,
              full_name, email, category, status, admitted_on)
           SELECT $1,
                  (SELECT id FROM programs WHERE institution_id = $1 LIMIT 1),
                  (SELECT id FROM batches WHERE institution_id = $1 LIMIT 1),
                  (SELECT id FROM sections WHERE institution_id = $1 LIMIT 1),
                  'BENCH' || lpad(g::text, 6, '0'),
                  'B' || g,
                  'Bench Student ' || g,
                  'bench' || g || '@example.test',
                  'general', 'active', CURRENT_DATE - 100
           FROM generate_series(1, 50000) AS g"#,
    )
    .bind(tenant)
    .execute(&mut *tx)
    .await?;
    println!("inserted {} benchmark students", inserted.rows_affected());

    let scenarios: Vec<(&str, StudentFilter, i64)> = vec![
        ("no filter, offset 0", StudentFilter::default(), 0),
        ("no filter, offset 25k", StudentFilter::default(), 25_000),
        (
            "search 'Bench Student 1', offset 0",
            StudentFilter {
                query: Some("Bench Student 1".into()),
                ..Default::default()
            },
            0,
        ),
        (
            "status=active + search 'bench42', offset 0",
            StudentFilter {
                query: Some("bench42".into()),
                status: Some("active".into()),
                ..Default::default()
            },
            0,
        ),
    ];

    for (label, filter, offset) in scenarios {
        // Warm-up.
        let _ = list_students(&mut tx, tenant, &filter, 50, offset, true).await?;
        let mut samples = Vec::with_capacity(30);
        for _ in 0..30 {
            let started = Instant::now();
            let (rows, total) = list_students(&mut tx, tenant, &filter, 50, offset, true).await?;
            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            samples.push(elapsed);
            std::hint::black_box((rows.len(), total));
        }
        println!(
            "{label:<42} p50={:>7.2} ms  p95={:>7.2} ms",
            percentile(samples.clone(), 0.50),
            percentile(samples, 0.95)
        );
    }

    tx.rollback().await?;
    println!("rolled back benchmark data");
    Ok(())
}

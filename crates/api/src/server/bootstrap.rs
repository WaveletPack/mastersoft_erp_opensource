//! Bootstrap shared by every server entrypoint: connect, migrate, seed.

use crate::error::ApiError;
use crate::server::state::AppState;

/// Connects to Postgres, applies migrations and seeds the demo institution
/// when configured and absent. Safe to call on every startup.
pub async fn bootstrap() -> Result<(), ApiError> {
    let app = AppState::get().await?;
    app.db
        .migrate()
        .await
        .map_err(|error| ApiError::Internal(format!("database migration failed: {error}")))?;
    if app.config.seed_demo {
        let mut conn = app.db.pool().acquire().await?;
        campus_db::seed::ensure_demo_data(&mut conn)
            .await
            .map_err(|error| ApiError::Internal(format!("demo seed failed: {error}")))?;
    }
    Ok(())
}

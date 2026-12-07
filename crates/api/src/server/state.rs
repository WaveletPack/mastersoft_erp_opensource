//! Process-wide API state.
//!
//! The state is initialized once from `DATABASE_URL` on first server-function
//! call, or injected by tests. It is cheap to clone (the pool is shared).

use campus_db::Db;
use tokio::sync::OnceCell;

use crate::error::ApiError;
use crate::server::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub config: Config,
}

static STATE: OnceCell<AppState> = OnceCell::const_new();

impl AppState {
    pub fn new(db: Db, config: Config) -> Self {
        Self { db, config }
    }

    /// Returns the process state, initializing it from the environment on
    /// first use.
    pub async fn get() -> Result<&'static AppState, ApiError> {
        STATE
            .get_or_try_init(|| async {
                let url = std::env::var("DATABASE_URL")
                    .map_err(|_| ApiError::Internal("DATABASE_URL is not configured".into()))?;
                let db = Db::connect(&url, 20)
                    .await
                    .map_err(|e| ApiError::Internal(format!("database connection failed: {e}")))?;
                Ok(AppState::new(db, Config::from_env()))
            })
            .await
    }

    /// Runs migrations and (when enabled) the idempotent demo seed. Called by
    /// the server entrypoint.
    pub async fn bootstrap(&self) -> Result<(), ApiError> {
        self.db
            .migrate()
            .await
            .map_err(|e| ApiError::Internal(format!("migration failed: {e}")))?;
        if self.config.seed_demo {
            let mut conn = self.db.pool().acquire().await?;
            campus_db::seed::ensure_demo_data(&mut conn)
                .await
                .map_err(|e| ApiError::Internal(format!("demo seed failed: {e}")))?;
        }
        Ok(())
    }

    /// Injects state for tests. Only the first call in a process wins.
    pub fn install(state: AppState) -> Result<(), ApiError> {
        STATE
            .set(state)
            .map_err(|_| ApiError::Internal("state already initialized".into()))
    }
}

/// Initializes the global state. Called by the server entrypoint after the
/// pool is ready.
pub fn init_state(state: AppState) -> Result<(), ApiError> {
    AppState::install(state)
}

/// Access the initialized state.
pub async fn state() -> Result<&'static AppState, ApiError> {
    AppState::get().await
}

//! Request scope helper: authenticated context plus a tenant-scoped
//! transaction for a server function.

use campus_domain::rbac::Permission;
use sqlx::{Postgres, Transaction};

use crate::error::ApiResult;
use crate::server::auth::{self, AuthContext};
use crate::server::state;

pub struct RequestScope {
    pub ctx: AuthContext,
    pub tx: Transaction<'static, Postgres>,
}

impl RequestScope {
    /// Commits the tenant transaction after a successful operation.
    pub async fn commit(self) -> ApiResult<AuthContext> {
        self.tx.commit().await?;
        Ok(self.ctx)
    }
}

/// Authenticates, enforces `permission`, and opens a tenant transaction.
pub async fn scope(permission: Permission) -> ApiResult<RequestScope> {
    let ctx = auth::require(permission).await?;
    let app = state().await?;
    let tx = app.db.begin_tenant(ctx.institution.id).await?;
    Ok(RequestScope { ctx, tx })
}

/// Authenticates without a transaction (used by read-only auth endpoints).
pub async fn user(permission: Permission) -> ApiResult<AuthContext> {
    auth::require(permission).await
}

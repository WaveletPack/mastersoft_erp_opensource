//! Tenant-scoped transaction helper.

use campus_domain::TenantId;
use sqlx::{Postgres, Transaction};

use crate::error::DbResult;
use crate::pool::Db;

/// A transaction with `app.tenant_id` set, proving RLS context is active.
#[derive(Debug)]
pub struct TenantTx<'a> {
    pub tenant: TenantId,
    pub tx: Transaction<'a, Postgres>,
}

impl Db {
    /// Begins a tenant-scoped transaction.
    pub async fn tenant_tx(&self, tenant: TenantId) -> DbResult<TenantTx<'_>> {
        let tx = self.begin_tenant(tenant).await?;
        Ok(TenantTx { tenant, tx })
    }
}

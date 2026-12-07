//! Identifier primitives shared by every module.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An entity identifier. UUIDs are used so records can be created offline and
/// synced without coordination.
pub type EntityId = Uuid;

/// The tenant (institution) an operation is scoped to.
///
/// A type alias is deliberate: every repository method takes a tenant id as an
/// explicit argument, and the SQL layer enforces it again with row-level
/// security. Wrapping it in a newtype would add conversion friction across
/// hundreds of query signatures without adding a safety guarantee the database
/// does not already provide.
pub type TenantId = Uuid;

/// Generates a random identifier for a new entity.
pub fn new_id() -> EntityId {
    Uuid::new_v4()
}

/// Phantom tenant marker for API types that carry it in a typed field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithTenant<T> {
    pub tenant_id: TenantId,
    pub value: T,
}

impl<T> WithTenant<T> {
    pub fn new(tenant_id: TenantId, value: T) -> Self {
        Self { tenant_id, value }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
    }
}

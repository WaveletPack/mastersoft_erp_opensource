//! Offline-first sync conflict rules.
//!
//! Policy: per-field last-writer-wins using version numbers, **except** for
//! sensitive fields (marks, fees, payments, payroll) where differing versions
//! always produce a conflict that a human must resolve in the conflict screen.
//! Nothing sensitive is silently overwritten.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Per-node version counters, merged by taking the maximum.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VersionVector(pub BTreeMap<String, u64>);

impl VersionVector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, node: impl Into<String>, version: u64) -> Self {
        self.0.insert(node.into(), version);
        self
    }

    pub fn get(&self, node: &str) -> u64 {
        self.0.get(node).copied().unwrap_or(0)
    }

    pub fn bump(&mut self, node: impl Into<String>) {
        let entry = self.0.entry(node.into()).or_insert(0);
        *entry += 1;
    }

    /// Element-wise maximum: the join of two vectors.
    pub fn merge(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        for (node, version) in &other.0 {
            let entry = merged.0.entry(node.clone()).or_insert(0);
            *entry = (*entry).max(*version);
        }
        Self(merged)
    }

    /// True when `self` has seen everything in `other`.
    pub fn dominates(&self, other: &Self) -> bool {
        other.0.iter().all(|(node, version)| self.get(node) >= *version)
    }

    /// True when neither side dominates: a true concurrent edit.
    pub fn concurrent_with(&self, other: &Self) -> bool {
        !self.dominates(other) && !other.dominates(self)
    }

    pub fn nodes(&self) -> BTreeSet<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}

/// Version metadata for a single field value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldVersion {
    /// Monotonic server version for the field.
    pub version: u64,
    /// Device/server that produced the value.
    pub actor: String,
    pub updated_at: DateTime<Utc>,
    /// Hash of the value, so conflicts can be detected without shipping it.
    pub value_hash: String,
}

/// A field update travelling between a device and the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldUpdate {
    pub field: String,
    pub version: FieldVersion,
    /// Serialized value (JSON text), kept opaque to the merge logic.
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergePolicy {
    /// Safe fields: highest version wins, then newest timestamp, then actor.
    LastWriterWins,
    /// Sensitive fields: human resolution required.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub field: String,
    pub local: FieldVersion,
    pub remote: FieldVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergeDecision {
    /// Keep the local value (remote is older).
    KeepLocal,
    /// Take the remote value.
    TakeRemote,
    /// Values are identical; nothing to do.
    NoChange,
    /// Requires human resolution.
    Conflict,
}

/// Fields whose values must never be silently overwritten.
pub fn is_sensitive_field(field: &str) -> bool {
    let field = field.to_ascii_lowercase();
    ["marks", "fee", "payment", "salary", "payroll", "grade", "attendance"]
        .iter()
        .any(|needle| field.contains(needle))
}

pub fn policy_for(field: &str) -> MergePolicy {
    if is_sensitive_field(field) {
        MergePolicy::Manual
    } else {
        MergePolicy::LastWriterWins
    }
}

/// Decides which value wins for one field.
pub fn merge_field(local: &FieldVersion, remote: &FieldVersion) -> MergeDecision {
    if local.value_hash == remote.value_hash {
        return MergeDecision::NoChange;
    }
    if local.version == remote.version {
        // Same version but different content: divergent edits without a
        // version bump. Never guess.
        return MergeDecision::Conflict;
    }
    MergeDecision::KeepLocal
}

/// Result of merging a local delta into a remote record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeOutcome {
    pub applied: Vec<FieldUpdate>,
    pub conflicts: Vec<Conflict>,
}

/// Merges `local` updates against `remote` state.
///
/// * Sensitive fields with differing hashes become conflicts (both versions
///   kept for the resolution screen).
/// * Non-sensitive fields are resolved deterministically: higher version,
///   then later `updated_at`, then actor id.
pub fn merge_record(
    local: &[FieldUpdate],
    remote: &BTreeMap<String, FieldUpdate>,
) -> MergeOutcome {
    let mut outcome = MergeOutcome::default();
    for update in local {
        let Some(existing) = remote.get(&update.field) else {
            outcome.applied.push(update.clone());
            continue;
        };
        if existing.version.value_hash == update.version.value_hash {
            continue;
        }
        match policy_for(&update.field) {
            MergePolicy::Manual => outcome.conflicts.push(Conflict {
                field: update.field.clone(),
                local: update.version.clone(),
                remote: existing.version.clone(),
            }),
            MergePolicy::LastWriterWins => {
                if last_writer_wins(&update.version, &existing.version) {
                    outcome.applied.push(update.clone());
                }
            }
        }
    }
    outcome
}

/// Deterministic total order for concurrent non-sensitive writes.
pub fn last_writer_wins(a: &FieldVersion, b: &FieldVersion) -> bool {
    (a.version, a.updated_at, &a.actor) > (b.version, b.updated_at, &b.actor)
}

/// Outbox lifecycle for a queued offline write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxState {
    Queued,
    Sending,
    Synced,
    Conflict,
    Failed,
}

impl OutboxState {
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (OutboxState::Queued, OutboxState::Sending)
                | (OutboxState::Sending, OutboxState::Synced)
                | (OutboxState::Sending, OutboxState::Conflict)
                | (OutboxState::Sending, OutboxState::Failed)
                | (OutboxState::Failed, OutboxState::Queued)
                | (OutboxState::Conflict, OutboxState::Queued)
                | (OutboxState::Conflict, OutboxState::Synced)
        )
    }

    pub fn transition(self, next: Self) -> Result<Self, crate::DomainError> {
        if self.can_transition_to(next) {
            Ok(next)
        } else {
            Err(crate::DomainError::InvalidTransition {
                from: format!("{self:?}"),
                to: format!("{next:?}"),
            })
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, OutboxState::Synced)
    }
}

/// A queued write from an offline device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxEntry {
    pub id: uuid::Uuid,
    pub entity: String,
    pub operation: String,
    pub payload: String,
    pub state: OutboxState,
    pub attempts: u32,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl OutboxEntry {
    pub fn can_retry(&self, max_attempts: u32) -> bool {
        self.attempts < max_attempts
            && matches!(self.state, OutboxState::Queued | OutboxState::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(secs: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(secs, 0).unwrap()
    }

    fn version(version: u64, actor: &str, hash: &str, secs: i64) -> FieldVersion {
        FieldVersion {
            version,
            actor: actor.into(),
            updated_at: at(secs),
            value_hash: hash.into(),
        }
    }

    fn update(field: &str, v: FieldVersion, value: &str) -> FieldUpdate {
        FieldUpdate {
            field: field.into(),
            version: v,
            value: value.into(),
        }
    }

    #[test]
    fn version_vectors_merge_and_detect_concurrency() {
        let a = VersionVector::new().with("device-a", 3).with("device-b", 1);
        let b = VersionVector::new().with("device-a", 2).with("device-b", 4);
        let merged = a.merge(&b);
        assert_eq!(merged.get("device-a"), 3);
        assert_eq!(merged.get("device-b"), 4);
        assert!(merged.dominates(&a));
        assert!(merged.dominates(&b));
        assert!(a.concurrent_with(&b));
        assert!(!a.dominates(&b));
    }

    #[test]
    fn safe_fields_resolve_last_writer() {
        let local = update("name", version(2, "device-a", "h2", 200), "New name");
        let remote = BTreeMap::from([(
            "name".to_string(),
            update("name", version(1, "device-b", "h1", 100), "Old name"),
        )]);
        let outcome = merge_record(&[local], &remote);
        assert!(outcome.conflicts.is_empty());
        assert_eq!(outcome.applied.len(), 1);
    }

    #[test]
    fn sensitive_fields_never_merge_silently() {
        let local = update("marks_obtained", version(2, "device-a", "h2", 200), "88");
        let remote = BTreeMap::from([(
            "marks_obtained".to_string(),
            update("marks_obtained", version(1, "server", "h1", 100), "80"),
        )]);
        let outcome = merge_record(&[local], &remote);
        assert!(outcome.applied.is_empty());
        assert_eq!(outcome.conflicts.len(), 1);
        assert_eq!(outcome.conflicts[0].field, "marks_obtained");
    }

    #[test]
    fn equal_hashes_are_noops() {
        let local = update("name", version(2, "a", "same", 200), "X");
        let remote = BTreeMap::from([("name".to_string(), update("name", version(2, "a", "same", 200), "X"))]);
        let outcome = merge_record(&[local], &remote);
        assert!(outcome.applied.is_empty());
        assert!(outcome.conflicts.is_empty());
    }

    #[test]
    fn same_version_different_content_conflicts() {
        let local = update("name", version(2, "a", "h2", 200), "X");
        let remote = BTreeMap::from([("name".to_string(), update("name", version(2, "b", "h3", 200), "Y"))]);
        let outcome = merge_record(&[local], &remote);
        assert_eq!(outcome.conflicts.len(), 1);
    }

    #[test]
    fn lww_is_total_and_deterministic() {
        let a = version(1, "a", "h", 10);
        let b = version(1, "b", "h", 10);
        assert_ne!(last_writer_wins(&a, &b), last_writer_wins(&b, &a));
        let newer = version(2, "a", "h", 5);
        assert!(last_writer_wins(&newer, &b));
    }

    #[test]
    fn sensitivity_classification() {
        assert!(is_sensitive_field("marks_obtained"));
        assert!(is_sensitive_field("fee_receipt_amount"));
        assert!(!is_sensitive_field("display_name"));
        assert!(matches!(policy_for("payment_status"), MergePolicy::Manual));
        assert!(matches!(policy_for("phone"), MergePolicy::LastWriterWins));
    }

    #[test]
    fn outbox_lifecycle() {
        let mut entry = OutboxEntry {
            id: uuid::Uuid::new_v4(),
            entity: "attendance".into(),
            operation: "create".into(),
            payload: "{}".into(),
            state: OutboxState::Queued,
            attempts: 0,
            last_error: None,
            created_at: Utc::now(),
        };
        entry.state = entry.state.transition(OutboxState::Sending).unwrap();
        entry.state = entry.state.transition(OutboxState::Failed).unwrap();
        entry.attempts += 1;
        assert!(entry.can_retry(5));
        entry.state = entry.state.transition(OutboxState::Queued).unwrap();
        entry.state = entry.state.transition(OutboxState::Sending).unwrap();
        entry.state = entry.state.transition(OutboxState::Synced).unwrap();
        assert!(entry.state.is_terminal());
        assert!(entry.state.transition(OutboxState::Sending).is_err());
    }
}

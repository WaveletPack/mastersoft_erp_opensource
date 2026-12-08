//! Native offline cache and outbox on SQLite.
//!
//! Desktop/mobile keep read models here and queue writes while disconnected.
//! The outbox is drained by the sync endpoint; sensitive entities (marks,
//! fees) surface conflicts for human resolution instead of being overwritten.

use serde_json::Value;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct OutboxRecord {
    pub id: String,
    pub entity: String,
    pub entity_id: String,
    pub operation: String,
    pub payload: String,
    pub state: String,
    pub attempts: i64,
    pub client_version: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct ConflictRecord {
    pub id: String,
    pub entity: String,
    pub entity_id: String,
    pub local_value: String,
    pub remote_value: String,
    pub local_version: i64,
    pub remote_version: i64,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct OfflineStore {
    pool: SqlitePool,
}

impl OfflineStore {
    /// Opens (or creates) the local database and applies the schema.
    pub async fn open(path: &str) -> DbResult<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect(path)
            .await?;
        let store = Self { pool };
        store.migrate().await?;
        Ok(store)
    }

    /// In-memory store for tests and single-session use.
    pub async fn in_memory() -> DbResult<Self> {
        Self::open("sqlite::memory:").await
    }

    async fn migrate(&self) -> DbResult<()> {
        for statement in [
            "CREATE TABLE IF NOT EXISTS cached_entities (
                entity TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                payload TEXT NOT NULL,
                version INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                PRIMARY KEY (entity, entity_id))",
            "CREATE TABLE IF NOT EXISTS outbox (
                id TEXT PRIMARY KEY,
                entity TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                operation TEXT NOT NULL,
                payload TEXT NOT NULL,
                state TEXT NOT NULL DEFAULT 'queued',
                attempts INTEGER NOT NULL DEFAULT 0,
                last_error TEXT,
                client_version INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)",
            "CREATE INDEX IF NOT EXISTS outbox_state_idx ON outbox (state, created_at)",
            "CREATE TABLE IF NOT EXISTS conflicts (
                id TEXT PRIMARY KEY,
                entity TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                local_value TEXT NOT NULL,
                remote_value TEXT NOT NULL,
                local_version INTEGER NOT NULL,
                remote_version INTEGER NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)",
            "CREATE INDEX IF NOT EXISTS conflicts_status_idx ON conflicts (status)",
        ] {
            sqlx::query(statement).execute(&self.pool).await?;
        }
        Ok(())
    }

    // ------------------------------------------------------------- read cache

    pub async fn cache_put(
        &self,
        entity: &str,
        entity_id: &str,
        payload: &Value,
        version: i64,
    ) -> DbResult<()> {
        sqlx::query(
            "INSERT INTO cached_entities (entity, entity_id, payload, version, updated_at)
             VALUES ($1,$2,$3,$4,CURRENT_TIMESTAMP)
             ON CONFLICT (entity, entity_id) DO UPDATE
             SET payload = excluded.payload, version = excluded.version,
                 updated_at = CURRENT_TIMESTAMP",
        )
        .bind(entity)
        .bind(entity_id)
        .bind(payload.to_string())
        .bind(version)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn cache_get(&self, entity: &str, entity_id: &str) -> DbResult<Option<(Value, i64)>> {
        let row: Option<(String, i64)> = sqlx::query_as(
            "SELECT payload, version FROM cached_entities WHERE entity = $1 AND entity_id = $2",
        )
        .bind(entity)
        .bind(entity_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|(payload, version)| {
            serde_json::from_str(&payload)
                .map(|value| (value, version))
                .map_err(|e| DbError::Integrity(format!("cached payload is not JSON: {e}")))
        })
        .transpose()
    }

    pub async fn cache_list(&self, entity: &str) -> DbResult<Vec<(String, Value)>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT entity_id, payload FROM cached_entities WHERE entity = $1 ORDER BY updated_at DESC",
        )
        .bind(entity)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|(id, payload)| {
                serde_json::from_str(&payload)
                    .map(|value| (id, value))
                    .map_err(|e| DbError::Integrity(format!("cached payload is not JSON: {e}")))
            })
            .collect()
    }

    // ---------------------------------------------------------------- outbox

    /// Queues a write for sync. Returns the operation id.
    pub async fn enqueue(
        &self,
        entity: &str,
        entity_id: &str,
        operation: &str,
        payload: &Value,
        client_version: i64,
    ) -> DbResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO outbox (id, entity, entity_id, operation, payload, client_version)
             VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(&id)
        .bind(entity)
        .bind(entity_id)
        .bind(operation)
        .bind(payload.to_string())
        .bind(client_version)
        .execute(&self.pool)
        .await?;
        Ok(id)
    }

    pub async fn pending(&self, limit: i64) -> DbResult<Vec<OutboxRecord>> {
        sqlx::query_as::<_, OutboxRecord>(
            "SELECT id, entity, entity_id, operation, payload, state, attempts, client_version
             FROM outbox WHERE state IN ('queued','failed')
             ORDER BY created_at LIMIT $1",
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(DbError::from)
    }

    pub async fn mark_synced(&self, id: &str) -> DbResult<()> {
        sqlx::query("UPDATE outbox SET state = 'synced', last_error = NULL WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn mark_failed(&self, id: &str, error: &str) -> DbResult<()> {
        sqlx::query(
            "UPDATE outbox SET state = 'failed', attempts = attempts + 1, last_error = $2 WHERE id = $1",
        )
        .bind(id)
        .bind(error)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Stores a conflict and parks the operation for the resolution screen.
    pub async fn mark_conflict(
        &self,
        record: &OutboxRecord,
        remote_value: &Value,
        remote_version: i64,
    ) -> DbResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO conflicts
               (id, entity, entity_id, local_value, remote_value, local_version, remote_version)
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(&id)
        .bind(&record.entity)
        .bind(&record.entity_id)
        .bind(&record.payload)
        .bind(remote_value.to_string())
        .bind(record.client_version)
        .bind(remote_version)
        .execute(&self.pool)
        .await?;
        sqlx::query("UPDATE outbox SET state = 'conflict' WHERE id = $1")
            .bind(&record.id)
            .execute(&self.pool)
            .await?;
        Ok(id)
    }

    pub async fn conflicts(&self) -> DbResult<Vec<ConflictRecord>> {
        sqlx::query_as::<_, ConflictRecord>(
            "SELECT id, entity, entity_id, local_value, remote_value, local_version,
                    remote_version, status
             FROM conflicts WHERE status = 'pending' ORDER BY created_at",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(DbError::from)
    }

    /// Resolves a conflict by keeping the local or the remote value.
    pub async fn resolve_conflict(&self, id: &str, keep_local: bool) -> DbResult<()> {
        let conflict: Option<ConflictRecord> = sqlx::query_as(
            "SELECT id, entity, entity_id, local_value, remote_value, local_version,
                    remote_version, status FROM conflicts WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(conflict) = conflict else {
            return Err(DbError::NotFound);
        };
        let (payload, version) = if keep_local {
            (conflict.local_value, conflict.local_version)
        } else {
            (conflict.remote_value, conflict.remote_version)
        };
        self.cache_put(
            &conflict.entity,
            &conflict.entity_id,
            &serde_json::from_str(&payload).unwrap_or(Value::Null),
            version,
        )
        .await?;
        sqlx::query("UPDATE conflicts SET status = 'resolved' WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn cache_roundtrip_and_upsert() {
        let store = OfflineStore::in_memory().await.unwrap();
        store
            .cache_put("student", "s1", &json!({"name":"A"}), 1)
            .await
            .unwrap();
        let (value, version) = store.cache_get("student", "s1").await.unwrap().unwrap();
        assert_eq!(value["name"], "A");
        assert_eq!(version, 1);
        store
            .cache_put("student", "s1", &json!({"name":"B"}), 2)
            .await
            .unwrap();
        let (value, version) = store.cache_get("student", "s1").await.unwrap().unwrap();
        assert_eq!(value["name"], "B");
        assert_eq!(version, 2);
        assert!(
            store
                .cache_get("student", "missing")
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(store.cache_list("student").await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn outbox_lifecycle() {
        let store = OfflineStore::in_memory().await.unwrap();
        let id = store
            .enqueue("attendance", "a1", "update", &json!({"mark":"present"}), 3)
            .await
            .unwrap();
        let pending = store.pending(10).await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, id);
        assert_eq!(pending[0].state, "queued");

        store.mark_failed(&id, "network").await.unwrap();
        let pending = store.pending(10).await.unwrap();
        assert_eq!(pending[0].attempts, 1);

        store.mark_synced(&id).await.unwrap();
        assert!(store.pending(10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn conflicts_require_resolution() {
        let store = OfflineStore::in_memory().await.unwrap();
        let id = store
            .enqueue("marks", "m1", "update", &json!({"obtained":88}), 2)
            .await
            .unwrap();
        let record = store
            .pending(10)
            .await
            .unwrap()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap();
        let conflict = store
            .mark_conflict(&record, &json!({"obtained":80}), 5)
            .await
            .unwrap();
        let open = store.conflicts().await.unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].remote_version, 5);

        store.resolve_conflict(&conflict, false).await.unwrap();
        assert!(store.conflicts().await.unwrap().is_empty());
        let (value, version) = store.cache_get("marks", "m1").await.unwrap().unwrap();
        assert_eq!(value["obtained"], 80);
        assert_eq!(version, 5);
    }
}

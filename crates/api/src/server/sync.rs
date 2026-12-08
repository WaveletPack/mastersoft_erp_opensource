//! Server side of offline sync: applies queued operations and records
//! conflicts for human resolution.
//!
//! Policy (mirrors `domain::sync`):
//! * ordinary fields use last-writer-wins by version;
//! * marks and fee/payment fields are sensitive: differing values always
//!   become a conflict, never a silent overwrite.

use chrono::Utc;
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::dto::{SyncConflict, SyncOperation, SyncPushResult};
use crate::error::{ApiError, ApiResult};

/// What to do with one incoming field update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Apply,
    KeepRemote,
    Conflict,
}

/// Pure conflict policy, unit tested.
pub fn decide(
    sensitive: bool,
    local_value: &str,
    remote_value: &str,
    client_version: i64,
    server_version: i64,
) -> Decision {
    if local_value == remote_value {
        return Decision::Apply;
    }
    if sensitive {
        return Decision::Conflict;
    }
    if client_version >= server_version {
        Decision::Apply
    } else {
        Decision::KeepRemote
    }
}

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

fn payload_str(payload: &Value, key: &str) -> ApiResult<String> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ApiError::validation(key, "required"))
}

/// Result of applying one operation.
pub enum Applied {
    Accepted,
    Conflict {
        entity_id: Uuid,
        field: String,
        local: Value,
        remote: Value,
        local_version: i64,
        remote_version: i64,
    },
    KeptRemote,
}

/// Applies one operation inside the caller's tenant transaction.
pub async fn apply_operation(
    conn: &mut PgConnection,
    tenant: Uuid,
    op: &SyncOperation,
) -> ApiResult<Applied> {
    match op.entity.as_str() {
        "attendance" => {
            let session = parse_id(&payload_str(&op.payload, "session_id")?, "session_id")?;
            let student = parse_id(&payload_str(&op.payload, "student_id")?, "student_id")?;
            let mark = payload_str(&op.payload, "mark")?;
            if !["present", "absent", "late", "excused"].contains(&mark.as_str()) {
                return Err(ApiError::validation("mark", "invalid attendance mark"));
            }
            let existing: Option<(String, i64)> = sqlx::query_as(
                "SELECT mark, version FROM attendance_records
                 WHERE institution_id = $1 AND session_id = $2 AND student_id = $3 FOR UPDATE",
            )
            .bind(tenant)
            .bind(session)
            .bind(student)
            .fetch_optional(&mut *conn)
            .await?;
            match existing {
                None => {
                    sqlx::query(
                        "INSERT INTO attendance_records
                           (institution_id, session_id, student_id, mark, recorded_by, client_id)
                         VALUES ($1,$2,$3,$4,$5,$6)",
                    )
                    .bind(tenant)
                    .bind(session)
                    .bind(student)
                    .bind(&mark)
                    .bind(None::<Uuid>)
                    .bind(&op.id)
                    .execute(&mut *conn)
                    .await?;
                    Ok(Applied::Accepted)
                }
                Some((remote, version)) => {
                    match decide(false, &mark, &remote, op.client_version, version) {
                        Decision::Apply => {
                            sqlx::query(
                                "UPDATE attendance_records SET mark = $4, version = version + 1,
                                        recorded_at = now()
                                 WHERE institution_id = $1 AND session_id = $2 AND student_id = $3",
                            )
                            .bind(tenant)
                            .bind(session)
                            .bind(student)
                            .bind(&mark)
                            .execute(&mut *conn)
                            .await?;
                            Ok(Applied::Accepted)
                        }
                        Decision::KeepRemote => Ok(Applied::KeptRemote),
                        Decision::Conflict => Ok(Applied::Conflict {
                            entity_id: student,
                            field: "mark".into(),
                            local: json!(mark),
                            remote: json!(remote),
                            local_version: op.client_version,
                            remote_version: version,
                        }),
                    }
                }
            }
        }
        "marks" => {
            let event = parse_id(&payload_str(&op.payload, "exam_event_id")?, "exam_event_id")?;
            let student = parse_id(&payload_str(&op.payload, "student_id")?, "student_id")?;
            let obtained = op
                .payload
                .get("obtained")
                .and_then(Value::as_f64)
                .ok_or_else(|| ApiError::validation("obtained", "required"))?;
            let existing: Option<(Option<f64>, i64)> = sqlx::query_as(
                "SELECT obtained::float8, version FROM marks
                 WHERE institution_id = $1 AND exam_event_id = $2 AND student_id = $3
                   AND component = 'theory' FOR UPDATE",
            )
            .bind(tenant)
            .bind(event)
            .bind(student)
            .fetch_optional(&mut *conn)
            .await?;
            match existing {
                None => {
                    sqlx::query(
                        "INSERT INTO marks
                           (institution_id, exam_event_id, student_id, component, obtained,
                            max_marks, entered_by, client_id)
                         SELECT $1,$2,$3,'theory',$4,max_marks,NULL,$5
                         FROM exam_events WHERE institution_id = $1 AND id = $2",
                    )
                    .bind(tenant)
                    .bind(event)
                    .bind(student)
                    .bind(obtained)
                    .bind(&op.id)
                    .execute(&mut *conn)
                    .await?;
                    Ok(Applied::Accepted)
                }
                Some((remote, version)) => {
                    let local_text = obtained.to_string();
                    let remote_text = remote.map(|v| v.to_string()).unwrap_or_default();
                    match decide(true, &local_text, &remote_text, op.client_version, version) {
                        Decision::Apply => {
                            sqlx::query(
                                "UPDATE marks SET obtained = $4, version = version + 1, updated_at = now()
                                 WHERE institution_id = $1 AND exam_event_id = $2 AND student_id = $3
                                   AND component = 'theory'",
                            )
                            .bind(tenant)
                            .bind(event)
                            .bind(student)
                            .bind(obtained)
                            .execute(&mut *conn)
                            .await?;
                            Ok(Applied::Accepted)
                        }
                        Decision::KeepRemote => Ok(Applied::KeptRemote),
                        _ => Ok(Applied::Conflict {
                            entity_id: student,
                            field: "obtained".into(),
                            local: json!(obtained),
                            remote: json!(remote),
                            local_version: op.client_version,
                            remote_version: version,
                        }),
                    }
                }
            }
        }
        other => Err(ApiError::validation(
            "entity",
            format!("unsupported sync entity {other}"),
        )),
    }
}

/// Pushes a batch of operations for the signed-in tenant.
pub async fn push(operations: Vec<SyncOperation>) -> ApiResult<SyncPushResult> {
    use crate::server::{auth, state};
    let context = auth::require_user().await?;
    let app = state::state().await?;
    let mut tx = app.db.begin_tenant(context.institution.id).await?;
    let mut accepted = Vec::new();
    let mut conflicts = Vec::new();
    for op in operations.into_iter().take(200) {
        let outbox_id = Uuid::parse_str(&op.id).unwrap_or_else(|_| Uuid::new_v4());
        match apply_operation(&mut tx, context.institution.id, &op).await? {
            Applied::Accepted => {
                sqlx::query(
                    "INSERT INTO sync_outbox
                       (id, institution_id, device_id, entity, operation, payload, state, client_version)
                     VALUES ($1,$2,'server',$3,$4,$5,'synced',$6)
                     ON CONFLICT (id) DO UPDATE SET state = 'synced', updated_at = now()",
                )
                .bind(outbox_id)
                .bind(context.institution.id)
                .bind(&op.entity)
                .bind(&op.operation)
                .bind(&op.payload)
                .bind(op.client_version)
                .execute(&mut *tx)
                .await?;
                accepted.push(op.id);
            }
            Applied::KeptRemote => {
                accepted.push(op.id);
            }
            Applied::Conflict {
                entity_id,
                field,
                local,
                remote,
                local_version,
                remote_version,
            } => {
                let (conflict_id,): (Uuid,) = sqlx::query_as(
                    "INSERT INTO sync_conflicts
                       (institution_id, entity, entity_id, field, local_value, remote_value,
                        local_version, remote_version)
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id",
                )
                .bind(context.institution.id)
                .bind(&op.entity)
                .bind(entity_id)
                .bind(&field)
                .bind(&local)
                .bind(&remote)
                .bind(local_version)
                .bind(remote_version)
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO sync_outbox
                       (id, institution_id, device_id, entity, operation, payload, state, client_version)
                     VALUES ($1,$2,'server',$3,$4,$5,'conflict',$6)
                     ON CONFLICT (id) DO UPDATE SET state = 'conflict', updated_at = now()",
                )
                .bind(outbox_id)
                .bind(context.institution.id)
                .bind(&op.entity)
                .bind(&op.operation)
                .bind(&op.payload)
                .bind(op.client_version)
                .execute(&mut *tx)
                .await?;
                conflicts.push(SyncConflict {
                    id: conflict_id.to_string(),
                    entity: op.entity.clone(),
                    entity_id: entity_id.to_string(),
                    field,
                    local_value: local,
                    remote_value: remote,
                    local_version,
                    remote_version,
                });
            }
        }
    }
    tx.commit().await?;
    Ok(SyncPushResult {
        accepted,
        conflicts,
        server_time: Utc::now().to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_values_always_apply() {
        assert_eq!(decide(true, "80", "80", 1, 9), Decision::Apply);
    }

    #[test]
    fn sensitive_fields_conflict_instead_of_overwriting() {
        assert_eq!(decide(true, "88", "80", 99, 1), Decision::Conflict);
        assert_eq!(decide(true, "80", "88", 1, 99), Decision::Conflict);
    }

    #[test]
    fn ordinary_fields_use_last_writer_wins() {
        assert_eq!(decide(false, "new", "old", 5, 3), Decision::Apply);
        assert_eq!(decide(false, "old", "new", 2, 4), Decision::KeepRemote);
        assert_eq!(
            decide(false, "same-version", "other", 3, 3),
            Decision::Apply
        );
    }
}

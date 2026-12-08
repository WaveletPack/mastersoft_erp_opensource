//! Timetable service: clash-checked create, list and delete.

use uuid::Uuid;

use campus_db::timetable as repo;
use campus_domain::rbac::{Action, Module, Permission};
use campus_domain::timetable::{ClashKind, TimeSlot, TimetableEntry, Weekday, detect_clashes};

use crate::dto::{LookupOption, TimetableInput, TimetableItem};
use crate::error::{ApiError, ApiResult};
use crate::server::request;

fn parse_id(value: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::validation(field, "invalid id"))
}

fn to_domain(row: &repo::EntryRow) -> TimetableEntry {
    TimetableEntry {
        id: row.id,
        subject: row.subject_name.clone(),
        faculty_id: row.faculty_user_id,
        room_id: row.room_id.unwrap_or(Uuid::nil()),
        section_id: row.section_id,
        weekday: Weekday(u8::try_from(row.weekday).unwrap_or(1)),
        slot: TimeSlot {
            start_minute: u16::try_from(row.start_minute).unwrap_or(0),
            end_minute: u16::try_from(row.end_minute).unwrap_or(0),
        },
    }
}

fn map_row(row: repo::EntryRow) -> TimetableItem {
    TimetableItem {
        id: row.id.to_string(),
        section_id: row.section_id.to_string(),
        section_name: row.section_name,
        subject_id: row.subject_id.to_string(),
        subject_name: row.subject_name,
        faculty_user_id: row.faculty_user_id.to_string(),
        faculty_name: row.faculty_name,
        room_name: row.room_name,
        weekday: row.weekday,
        start_minute: row.start_minute,
        end_minute: row.end_minute,
    }
}

pub async fn list(
    section_id: Option<String>,
    term_id: Option<String>,
) -> ApiResult<Vec<TimetableItem>> {
    let mut scope = request::scope(Permission::new(Module::Timetable, Action::View)).await?;
    let section = section_id
        .as_deref()
        .map(|v| parse_id(v, "section_id"))
        .transpose()?;
    let term = term_id
        .as_deref()
        .map(|v| parse_id(v, "term_id"))
        .transpose()?;
    let rows = repo::list_entries(&mut scope.tx, scope.ctx.institution.id, section, term).await?;
    scope.commit().await?;
    Ok(rows.into_iter().map(map_row).collect())
}

/// Creates an entry after checking faculty, room and section clashes against
/// the whole institution timetable.
pub async fn save(input: TimetableInput) -> ApiResult<String> {
    let mut scope = request::scope(Permission::new(Module::Timetable, Action::Update)).await?;
    let tenant = scope.ctx.institution.id;
    let section_id = parse_id(&input.section_id, "section_id")?;
    let subject_id = parse_id(&input.subject_id, "subject_id")?;
    let faculty_id = parse_id(&input.faculty_user_id, "faculty_user_id")?;
    let room_id = input
        .room_id
        .as_deref()
        .map(|v| parse_id(v, "room_id"))
        .transpose()?;
    let term_id = input
        .term_id
        .as_deref()
        .map(|v| parse_id(v, "term_id"))
        .transpose()?;

    if input.start_minute >= input.end_minute {
        return Err(ApiError::validation("slot", "start must be before end"));
    }
    let candidate_id = Uuid::new_v4();
    let candidate = TimetableEntry {
        id: candidate_id,
        subject: input
            .subject_name
            .clone()
            .unwrap_or_else(|| "New class".into()),
        faculty_id,
        room_id: room_id.unwrap_or(Uuid::nil()),
        section_id,
        weekday: Weekday(u8::try_from(input.weekday).unwrap_or(1)),
        slot: TimeSlot {
            start_minute: u16::try_from(input.start_minute).unwrap_or(0),
            end_minute: u16::try_from(input.end_minute).unwrap_or(0),
        },
    };
    let existing = repo::all_entries(&mut scope.tx, tenant).await?;
    let mut entries: Vec<TimetableEntry> = existing.iter().map(to_domain).collect();
    entries.push(candidate);
    let clashes: Vec<_> = detect_clashes(&entries)
        .into_iter()
        .filter(|clash| clash.first == candidate_id || clash.second == candidate_id)
        .collect();
    if let Some(clash) = clashes.first() {
        let kind = match clash.kind {
            ClashKind::Faculty => "faculty",
            ClashKind::Room => "room",
            ClashKind::Section => "section",
        };
        return Err(ApiError::Conflict(format!(
            "{kind} clash: {}",
            clash.message
        )));
    }

    let id = repo::create_entry(
        &mut scope.tx,
        tenant,
        &repo::NewEntry {
            term_id,
            section_id,
            subject_id,
            faculty_user_id: faculty_id,
            room_id,
            weekday: input.weekday,
            start_minute: input.start_minute,
            end_minute: input.end_minute,
        },
    )
    .await?;
    campus_db::auth::write_audit(
        &mut scope.tx,
        tenant,
        Some(scope.ctx.user.id),
        None,
        "create",
        "timetable_entry",
        Some(&id.to_string()),
        None,
        Some(&serde_json::json!({
            "section_id": section_id,
            "subject_id": subject_id,
            "weekday": input.weekday,
            "start": input.start_minute,
            "end": input.end_minute,
        })),
        None,
        None,
    )
    .await?;
    scope.commit().await?;
    Ok(id.to_string())
}

pub async fn remove(id: &str) -> ApiResult<bool> {
    let mut scope = request::scope(Permission::new(Module::Timetable, Action::Update)).await?;
    let id = parse_id(id, "id")?;
    let removed = repo::delete_entry(&mut scope.tx, scope.ctx.institution.id, id).await?;
    scope.commit().await?;
    Ok(removed)
}

pub async fn faculty() -> ApiResult<Vec<LookupOption>> {
    let mut scope = request::scope(Permission::new(Module::Timetable, Action::View)).await?;
    let rows = repo::faculty_options(&mut scope.tx, scope.ctx.institution.id).await?;
    scope.commit().await?;
    Ok(rows
        .into_iter()
        .map(|l| LookupOption {
            id: l.id.to_string(),
            label: l.label,
        })
        .collect())
}

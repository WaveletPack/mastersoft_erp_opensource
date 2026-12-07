//! Timetable clash detection across faculty, rooms and sections.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::DomainError;

/// Half-open time slot in minutes from midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSlot {
    pub start_minute: u16,
    pub end_minute: u16,
}

impl TimeSlot {
    pub fn new(start_minute: u16, end_minute: u16) -> Result<Self, DomainError> {
        if start_minute >= end_minute {
            return Err(DomainError::validation("slot start must be before end"));
        }
        if end_minute > 24 * 60 {
            return Err(DomainError::validation("slot ends after midnight"));
        }
        Ok(Self {
            start_minute,
            end_minute,
        })
    }

    pub fn overlaps(&self, other: &TimeSlot) -> bool {
        self.start_minute < other.end_minute && other.start_minute < self.end_minute
    }

    pub fn duration_minutes(&self) -> u16 {
        self.end_minute - self.start_minute
    }
}

/// 1 = Monday .. 7 = Sunday, matching `chrono::Weekday::number_from_monday`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Weekday(pub u8);

impl Weekday {
    pub fn validate(self) -> Result<Self, DomainError> {
        if (1..=7).contains(&self.0) {
            Ok(self)
        } else {
            Err(DomainError::validation("weekday must be 1..=7"))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimetableEntry {
    pub id: uuid::Uuid,
    pub subject: String,
    pub faculty_id: uuid::Uuid,
    pub room_id: uuid::Uuid,
    pub section_id: uuid::Uuid,
    pub weekday: Weekday,
    pub slot: TimeSlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClashKind {
    Faculty,
    Room,
    Section,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clash {
    pub kind: ClashKind,
    pub first: uuid::Uuid,
    pub second: uuid::Uuid,
    pub weekday: Weekday,
    pub message: String,
}

/// Finds every pairwise clash. O(n^2) is fine for a section's weekly grid and
/// is deliberately simple: timetables are small (tens of entries per section).
pub fn detect_clashes(entries: &[TimetableEntry]) -> Vec<Clash> {
    let mut clashes = Vec::new();
    for (i, a) in entries.iter().enumerate() {
        for b in entries.iter().skip(i + 1) {
            if a.weekday != b.weekday || !a.slot.overlaps(&b.slot) {
                continue;
            }
            let checks = [
                (a.faculty_id == b.faculty_id, ClashKind::Faculty, "faculty"),
                (a.room_id == b.room_id, ClashKind::Room, "room"),
                (a.section_id == b.section_id, ClashKind::Section, "section"),
            ];
            for (clashes_here, kind, label) in checks {
                if clashes_here {
                    clashes.push(Clash {
                        kind,
                        first: a.id,
                        second: b.id,
                        weekday: a.weekday,
                        message: format!(
                            "{label} clash on day {} between {} and {} ({:02}:{:02}-{:02}:{:02})",
                            a.weekday.0,
                            a.subject,
                            b.subject,
                            a.slot.start_minute / 60,
                            a.slot.start_minute % 60,
                            a.slot.end_minute / 60,
                            a.slot.end_minute % 60,
                        ),
                    });
                }
            }
        }
    }
    clashes
}

/// Groups entries per section and returns weekly minutes per subject.
pub fn weekly_minutes(entries: &[TimetableEntry]) -> HashMap<uuid::Uuid, u32> {
    let mut totals = HashMap::new();
    for entry in entries {
        *totals.entry(entry.section_id).or_insert(0) += u32::from(entry.slot.duration_minutes());
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn entry(faculty: Uuid, room: Uuid, section: Uuid, day: u8, start: u16) -> TimetableEntry {
        TimetableEntry {
            id: Uuid::new_v4(),
            subject: format!("Subject {start}"),
            faculty_id: faculty,
            room_id: room,
            section_id: section,
            weekday: Weekday(day),
            slot: TimeSlot::new(start, start + 60).unwrap(),
        }
    }

    #[test]
    fn adjacent_slots_do_not_clash() {
        let f = Uuid::new_v4();
        let r = Uuid::new_v4();
        let s = Uuid::new_v4();
        let entries = vec![entry(f, r, s, 1, 540), entry(f, r, s, 1, 600)];
        assert!(detect_clashes(&entries).is_empty());
    }

    #[test]
    fn overlapping_slots_report_each_resource() {
        let f = Uuid::new_v4();
        let r = Uuid::new_v4();
        let s = Uuid::new_v4();
        let entries = vec![entry(f, r, s, 1, 540), entry(f, r, s, 1, 570)];
        let clashes = detect_clashes(&entries);
        assert_eq!(clashes.len(), 3);
        assert!(clashes.iter().any(|c| c.kind == ClashKind::Faculty));
        assert!(clashes.iter().any(|c| c.kind == ClashKind::Room));
        assert!(clashes.iter().any(|c| c.kind == ClashKind::Section));
    }

    #[test]
    fn different_days_or_resources_do_not_clash() {
        let f = Uuid::new_v4();
        let r1 = Uuid::new_v4();
        let r2 = Uuid::new_v4();
        let s1 = Uuid::new_v4();
        let s2 = Uuid::new_v4();
        let entries = vec![
            entry(f, r1, s1, 1, 540),
            entry(f, r2, s2, 2, 540),
            entry(Uuid::new_v4(), r1, s2, 1, 560),
        ];
        // Only the room r1 overlaps on day 1 (entries 1 and 3).
        let clashes = detect_clashes(&entries);
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].kind, ClashKind::Room);
    }

    #[test]
    fn slot_validation() {
        assert!(TimeSlot::new(600, 540).is_err());
        assert!(TimeSlot::new(0, 2000).is_err());
        let slot = TimeSlot::new(540, 600).unwrap();
        assert_eq!(slot.duration_minutes(), 60);
        assert!(Weekday(0).validate().is_err());
        assert!(Weekday(7).validate().is_ok());
    }
}

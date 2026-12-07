//! Attendance percentages, shortage detection, recovery math and leave
//! balances.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{BasisPoints, DomainError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttendanceMark {
    Present,
    Absent,
    Late,
    /// Approved leave: excluded from the percentage denominator.
    Excused,
}

impl AttendanceMark {
    pub fn counts_as_attended(self) -> bool {
        matches!(self, AttendanceMark::Present | AttendanceMark::Late)
    }

    pub fn counts_in_denominator(self) -> bool {
        !matches!(self, AttendanceMark::Excused)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttendanceRecord {
    pub date: NaiveDate,
    pub mark: AttendanceMark,
}

/// Attendance percentage in basis points. Returns `None` without any
/// countable sessions.
pub fn attendance_percentage(records: &[AttendanceRecord]) -> Option<BasisPoints> {
    let counted: Vec<&AttendanceRecord> = records
        .iter()
        .filter(|r| r.mark.counts_in_denominator())
        .collect();
    if counted.is_empty() {
        return None;
    }
    let attended = counted
        .iter()
        .filter(|r| r.mark.counts_as_attended())
        .count();
    let bp = (attended as i64) * 10_000 / (counted.len() as i64);
    i32::try_from(bp).ok().map(BasisPoints::new)
}

pub fn is_shortage(percentage: BasisPoints, required: BasisPoints) -> bool {
    percentage < required
}

/// Minimum number of consecutive future classes that must all be attended to
/// reach the required percentage. `None` when it is impossible (requirement is
/// 100% but classes were missed, or overflow).
pub fn classes_to_recover(attended: u32, held: u32, required: BasisPoints) -> Option<u32> {
    if attended > held {
        return None;
    }
    if held == 0 {
        return Some(0);
    }
    let required = i128::from(required.get());
    if required >= 10_000 {
        return if attended == held { Some(0) } else { None };
    }
    let attended = i128::from(attended);
    let held = i128::from(held);
    let numerator = required * held - 10_000 * attended;
    if numerator <= 0 {
        return Some(0);
    }
    let denominator = 10_000 - required;
    let needed = (numerator + denominator - 1) / denominator;
    u32::try_from(needed).ok()
}

/// Leave entitlement for a type (e.g. medical leave).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaveBalance {
    pub entitled: u32,
    pub used: u32,
}

impl LeaveBalance {
    pub fn available(self) -> u32 {
        self.entitled.saturating_sub(self.used)
    }

    pub fn can_apply(self, days: u32) -> bool {
        days > 0 && days <= self.available()
    }

    pub fn apply(&mut self, days: u32) -> Result<(), DomainError> {
        if !self.can_apply(days) {
            return Err(DomainError::validation("insufficient leave balance"));
        }
        self.used += days;
        Ok(())
    }
}

/// Buckets records by month for a heatmap (`YYYY-MM` -> attendance bp).
pub fn monthly_heatmap(
    records: &[AttendanceRecord],
) -> std::collections::BTreeMap<String, BasisPoints> {
    use std::collections::BTreeMap;
    let mut buckets: BTreeMap<String, Vec<AttendanceRecord>> = BTreeMap::new();
    for record in records {
        buckets
            .entry(record.date.format("%Y-%m").to_string())
            .or_default()
            .push(record.clone());
    }
    buckets
        .into_iter()
        .filter_map(|(month, records)| attendance_percentage(&records).map(|bp| (month, bp)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn records(marks: &[AttendanceMark]) -> Vec<AttendanceRecord> {
        marks
            .iter()
            .enumerate()
            .map(|(i, mark)| AttendanceRecord {
                date: date(2026, 1, 1) + chrono::Duration::days(i as i64),
                mark: *mark,
            })
            .collect()
    }

    #[test]
    fn percentage_counts_present_and_late_but_not_excused() {
        use AttendanceMark::*;
        let r = records(&[Present, Absent, Late, Excused, Present]);
        // 3 attended of 4 countable = 75%
        assert_eq!(attendance_percentage(&r), Some(BasisPoints::new(7_500)));
        assert_eq!(attendance_percentage(&records(&[Excused])), None);
    }

    #[test]
    fn shortage_threshold() {
        assert!(is_shortage(
            BasisPoints::new(7_400),
            BasisPoints::new(7_500)
        ));
        assert!(!is_shortage(
            BasisPoints::new(7_500),
            BasisPoints::new(7_500)
        ));
    }

    #[test]
    fn recovery_math() {
        // 7 of 10 attended, need 75%: (7+x)/(10+x) >= .75 -> x >= 2
        assert_eq!(classes_to_recover(7, 10, BasisPoints::new(7_500)), Some(2));
        // Already above requirement.
        assert_eq!(classes_to_recover(9, 10, BasisPoints::new(7_500)), Some(0));
        // Impossible when 100% is required after a miss.
        assert_eq!(classes_to_recover(9, 10, BasisPoints::new(10_000)), None);
        assert_eq!(classes_to_recover(0, 0, BasisPoints::new(7_500)), Some(0));
        assert_eq!(classes_to_recover(5, 4, BasisPoints::new(7_500)), None);
    }

    #[test]
    fn leave_balance_is_enforced() {
        let mut balance = LeaveBalance {
            entitled: 5,
            used: 2,
        };
        assert_eq!(balance.available(), 3);
        assert!(balance.can_apply(3));
        assert!(!balance.can_apply(4));
        balance.apply(3).unwrap();
        assert!(balance.apply(1).is_err());
    }

    #[test]
    fn monthly_heatmap_buckets() {
        use AttendanceMark::*;
        let mut r = records(&[Present, Absent]);
        r.push(AttendanceRecord {
            date: date(2026, 2, 1),
            mark: Present,
        });
        let map = monthly_heatmap(&r);
        assert_eq!(map["2026-01"], BasisPoints::new(5_000));
        assert_eq!(map["2026-02"], BasisPoints::new(10_000));
    }
}

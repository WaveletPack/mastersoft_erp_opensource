//! Question paper management: reference numbers, workflow statuses and the
//! scrutiny/usage rules. Mirrors the exam-cell workflow of assigning papers to
//! faculty, reviewing them and recording their use in an exam session.

use chrono::{Datelike, NaiveDate};

use crate::DomainError;

/// Maximum faculty experts a department may nominate for one subject.
pub const MAX_EXPERTS: usize = 3;

/// Academic semester used to scope a paper cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Semester {
    Odd,
    Even,
}

impl Semester {
    pub const ALL: [Semester; 2] = [Semester::Odd, Semester::Even];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Odd => "odd",
            Self::Even => "even",
        }
    }

    /// Single digit used in reference numbers (odd = 1, even = 2).
    pub const fn code(self) -> u8 {
        match self {
            Self::Odd => 1,
            Self::Even => 2,
        }
    }

    pub fn from_code(value: &str) -> Self {
        if value.trim().eq_ignore_ascii_case("even") {
            Self::Even
        } else {
            Self::Odd
        }
    }
}

/// Degree level used in reference numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DegreeLevel {
    Ug,
    Pg,
}

impl DegreeLevel {
    pub const ALL: [DegreeLevel; 2] = [DegreeLevel::Ug, DegreeLevel::Pg];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ug => "ug",
            Self::Pg => "pg",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Ug => 1,
            Self::Pg => 2,
        }
    }

    pub fn from_code(value: &str) -> Self {
        if value.trim().eq_ignore_ascii_case("pg") {
            Self::Pg
        } else {
            Self::Ug
        }
    }
}

/// Whether the assigned faculty member is on the institution's payroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacultyType {
    Internal,
    External,
}

impl FacultyType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::External => "external",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Internal => 1,
            Self::External => 2,
        }
    }
}

/// Where a paper sits in the authoring → scrutiny workflow.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PaperStatus {
    Assigned,
    Uploaded,
    Completed,
    InScrutiny,
    ChangesCompleted,
    Cancelled,
}

impl PaperStatus {
    pub const ALL: [PaperStatus; 6] = [
        PaperStatus::Assigned,
        PaperStatus::Uploaded,
        PaperStatus::Completed,
        PaperStatus::InScrutiny,
        PaperStatus::ChangesCompleted,
        PaperStatus::Cancelled,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Assigned => "assigned",
            Self::Uploaded => "uploaded",
            Self::Completed => "completed",
            Self::InScrutiny => "in_scrutiny",
            Self::ChangesCompleted => "changes_completed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str().eq_ignore_ascii_case(value.trim()))
    }

    /// Allowed forward moves. Cancellation is possible until a paper is used.
    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Assigned, Self::Uploaded)
                | (Self::Assigned, Self::Cancelled)
                | (Self::Uploaded, Self::Completed)
                | (Self::Uploaded, Self::Cancelled)
                | (Self::Completed, Self::InScrutiny)
                | (Self::Completed, Self::Cancelled)
                | (Self::InScrutiny, Self::ChangesCompleted)
        )
    }

    /// The paper's file has been submitted and is awaiting review or use.
    pub const fn has_file(self) -> bool {
        matches!(
            self,
            Self::Uploaded | Self::Completed | Self::InScrutiny | Self::ChangesCompleted
        )
    }
}

/// Whether a paper has been consumed by an exam session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageStatus {
    Unused,
    Used,
}

impl UsageStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unused => "unused",
            Self::Used => "used",
        }
    }
}

/// `{YY}{semester}{degree}{faculty type}{sequence:03}` (for example
/// `26221003`). The academic year runs July–June, so a January date still
/// belongs to the previous year.
pub fn paper_reference_number(
    date: NaiveDate,
    semester: Semester,
    degree: DegreeLevel,
    faculty_type: FacultyType,
    sequence: u32,
) -> Result<String, DomainError> {
    if !(1..=999).contains(&sequence) {
        return Err(DomainError::validation(
            "the reference sequence is between 1 and 999",
        ));
    }
    Ok(format!(
        "{}{}{sequence:03}",
        reference_prefix(date, semester, degree),
        faculty_type.code()
    ))
}

/// The year/semester/degree portion shared by a batch of reference numbers.
pub fn reference_prefix(date: NaiveDate, semester: Semester, degree: DegreeLevel) -> String {
    let academic_year = if date.month() >= 7 {
        date.year()
    } else {
        date.year() - 1
    };
    format!(
        "{:02}{}{}",
        academic_year.rem_euclid(100),
        semester.code(),
        degree.code()
    )
}

/// The next sequence for a reference prefix, given existing reference numbers.
pub fn next_reference_sequence(existing: &[String], prefix: &str) -> u32 {
    existing
        .iter()
        // The last three digits are the sequence; the digit before them is
        // the faculty type, so it must not leak into the number.
        .filter(|reference| reference.starts_with(prefix) && reference.len() >= 3)
        .filter_map(|reference| reference[reference.len() - 3..].parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1
}

/// A paper can be used once, only after it has been authored (and optionally
/// scrutinized) and never after cancellation.
pub fn can_mark_used(status: PaperStatus, usage: UsageStatus) -> bool {
    usage == UsageStatus::Unused
        && matches!(
            status,
            PaperStatus::Completed | PaperStatus::ChangesCompleted
        )
}

/// The exam session metadata required when a paper is marked used.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PaperUse {
    pub session: String,
    pub semester: Semester,
    pub degree: DegreeLevel,
    pub regulation: String,
}

impl PaperUse {
    pub fn validate(&self) -> Result<(), DomainError> {
        let session = self.session.trim();
        if session.is_empty() || session.chars().count() > 50 {
            return Err(DomainError::validation(
                "an exam session of up to 50 characters is required",
            ));
        }
        if self.regulation.trim().is_empty() || self.regulation.chars().count() > 40 {
            return Err(DomainError::validation(
                "a regulation of up to 40 characters is required",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap_or_default()
    }

    #[test]
    fn reference_numbers_follow_the_academic_year() {
        let reference = paper_reference_number(
            date(2026, 8, 1),
            Semester::Even,
            DegreeLevel::Pg,
            FacultyType::Internal,
            3,
        )
        .unwrap();
        assert_eq!(reference, "26221003");
        // January belongs to the academic year that started in July.
        let january = paper_reference_number(
            date(2026, 1, 15),
            Semester::Odd,
            DegreeLevel::Ug,
            FacultyType::External,
            42,
        )
        .unwrap();
        assert_eq!(january, "25112042");
    }

    #[test]
    fn reference_sequence_is_bounded_and_increments() {
        assert!(
            paper_reference_number(
                date(2026, 8, 1),
                Semester::Odd,
                DegreeLevel::Ug,
                FacultyType::Internal,
                0
            )
            .is_err()
        );
        assert!(
            paper_reference_number(
                date(2026, 8, 1),
                Semester::Odd,
                DegreeLevel::Ug,
                FacultyType::Internal,
                1000
            )
            .is_err()
        );
        let existing = vec![
            "26211001".to_string(),
            "26211007".to_string(),
            "26211003".to_string(),
        ];
        assert_eq!(next_reference_sequence(&existing, "26211"), 8);
        assert_eq!(next_reference_sequence(&existing, "26212"), 1);
        // Internal and external papers share one sequence space.
        let mixed = vec!["26211001".to_string(), "26212007".to_string()];
        assert_eq!(next_reference_sequence(&mixed, "2621"), 8);
        assert_eq!(
            reference_prefix(date(2026, 8, 1), Semester::Even, DegreeLevel::Pg),
            "2622"
        );
    }

    #[test]
    fn paper_status_transitions_are_one_way() {
        use PaperStatus::*;
        assert!(Assigned.can_transition_to(Uploaded));
        assert!(Uploaded.can_transition_to(Completed));
        assert!(Completed.can_transition_to(InScrutiny));
        assert!(InScrutiny.can_transition_to(ChangesCompleted));
        assert!(Completed.can_transition_to(Cancelled));
        // No going back, no skipping.
        assert!(!Uploaded.can_transition_to(Assigned));
        assert!(!Assigned.can_transition_to(Completed));
        assert!(!ChangesCompleted.can_transition_to(Cancelled));
        assert!(!Cancelled.can_transition_to(Uploaded));
    }

    #[test]
    fn papers_are_used_once_and_only_when_authored() {
        use PaperStatus::*;
        assert!(can_mark_used(Completed, UsageStatus::Unused));
        assert!(can_mark_used(ChangesCompleted, UsageStatus::Unused));
        assert!(!can_mark_used(Uploaded, UsageStatus::Unused));
        assert!(!can_mark_used(InScrutiny, UsageStatus::Unused));
        assert!(!can_mark_used(Cancelled, UsageStatus::Unused));
        assert!(!can_mark_used(Completed, UsageStatus::Used));
    }

    #[test]
    fn paper_use_requires_a_session_and_regulation() {
        let valid = PaperUse {
            session: "Nov-Dec 2026".into(),
            semester: Semester::Odd,
            degree: DegreeLevel::Ug,
            regulation: "2023".into(),
        };
        assert!(valid.validate().is_ok());
        let mut invalid = valid.clone();
        invalid.session = "  ".into();
        assert!(invalid.validate().is_err());
        invalid.session = "Nov-Dec 2026".into();
        invalid.regulation = String::new();
        assert!(invalid.validate().is_err());
    }
}

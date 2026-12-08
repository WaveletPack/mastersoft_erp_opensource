//! Admissions: merit scoring/ranking and seat-matrix allocation with
//! reservation categories.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{BasisPoints, DomainError};

/// Weights for the merit formula. Must sum to exactly 100%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeritWeights {
    pub academic: BasisPoints,
    pub entrance: BasisPoints,
    pub interview: BasisPoints,
}

impl MeritWeights {
    pub fn validate(&self) -> Result<(), DomainError> {
        let sum = self.academic.get() + self.entrance.get() + self.interview.get();
        if sum != BasisPoints::HUNDRED_PERCENT.get() {
            return Err(DomainError::validation("merit weights must sum to 100%"));
        }
        if [self.academic, self.entrance, self.interview]
            .iter()
            .any(|w| w.get() < 0)
        {
            return Err(DomainError::validation("merit weights cannot be negative"));
        }
        Ok(())
    }
}

/// Reservation category of an applicant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReservationCategory {
    General,
    Ews,
    Obc,
    Sc,
    St,
    Pwd,
}

impl ReservationCategory {
    /// Wire/DB code (`snake_case`), matching the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Ews => "ews",
            Self::Obc => "obc",
            Self::Sc => "sc",
            Self::St => "st",
            Self::Pwd => "pwd",
        }
    }

    /// Unknown codes fall back to the open category.
    pub fn from_code(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "ews" => Self::Ews,
            "obc" => Self::Obc,
            "sc" => Self::Sc,
            "st" => Self::St,
            "pwd" => Self::Pwd,
            _ => Self::General,
        }
    }

    pub const ALL: [ReservationCategory; 6] = [
        ReservationCategory::General,
        ReservationCategory::Ews,
        ReservationCategory::Obc,
        ReservationCategory::Sc,
        ReservationCategory::St,
        ReservationCategory::Pwd,
    ];
}

/// An applicant's raw inputs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applicant {
    pub id: Uuid,
    pub application_no: String,
    pub name: String,
    pub academic_percent: BasisPoints,
    pub entrance_percent: BasisPoints,
    pub interview_percent: BasisPoints,
    pub category: ReservationCategory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoredApplicant {
    pub applicant: Applicant,
    pub score: BasisPoints,
}

/// Weighted merit score, rounded to the nearest basis point.
pub fn merit_score(
    applicant: &Applicant,
    weights: &MeritWeights,
) -> Result<BasisPoints, DomainError> {
    weights.validate()?;
    let total = i128::from(applicant.academic_percent.get()) * i128::from(weights.academic.get())
        + i128::from(applicant.entrance_percent.get()) * i128::from(weights.entrance.get())
        + i128::from(applicant.interview_percent.get()) * i128::from(weights.interview.get());
    let rounded = (total + i128::from(50)) / i128::from(10_000);
    i32::try_from(rounded)
        .map(BasisPoints::new)
        .map_err(|_| DomainError::Overflow)
}

/// Scores and sorts applicants: descending score, then entrance, academic,
/// and finally application number for a deterministic order.
pub fn rank_merit(
    applicants: &[Applicant],
    weights: &MeritWeights,
) -> Result<Vec<ScoredApplicant>, DomainError> {
    let mut scored: Vec<ScoredApplicant> = applicants
        .iter()
        .map(|a| {
            merit_score(a, weights).map(|score| ScoredApplicant {
                applicant: a.clone(),
                score,
            })
        })
        .collect::<Result<_, _>>()?;
    scored.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(
                b.applicant
                    .entrance_percent
                    .cmp(&a.applicant.entrance_percent),
            )
            .then(
                b.applicant
                    .academic_percent
                    .cmp(&a.applicant.academic_percent),
            )
            .then(a.applicant.application_no.cmp(&b.applicant.application_no))
    });
    Ok(scored)
}

/// Seats available, split into reserved categories plus the open pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatMatrix {
    pub total: u32,
    pub reserved: std::collections::BTreeMap<ReservationCategory, u32>,
}

impl SeatMatrix {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.reserved.contains_key(&ReservationCategory::General) {
            return Err(DomainError::validation(
                "General is served from the open pool, not a reserved quota",
            ));
        }
        let reserved: u32 = self.reserved.values().sum();
        if reserved > self.total {
            return Err(DomainError::validation("reserved seats exceed total seats"));
        }
        Ok(())
    }

    pub fn open_seats(&self) -> u32 {
        self.total.saturating_sub(self.reserved.values().sum())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatKind {
    Open,
    Reserved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatAllocation {
    pub applicant_id: Uuid,
    pub application_no: String,
    pub category: ReservationCategory,
    pub seat_kind: SeatKind,
    pub score: BasisPoints,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmissionOutcome {
    pub admitted: Vec<SeatAllocation>,
    pub waitlisted: Vec<Uuid>,
}

/// Allocates seats in merit order. A reserved-category applicant is first
/// considered against their own quota, then the open pool. Seats left
/// unfilled after the merit list are reported in `unfilled`.
pub fn allocate_seats(
    ranked: &[ScoredApplicant],
    matrix: &SeatMatrix,
) -> Result<(AdmissionOutcome, u32), DomainError> {
    matrix.validate()?;
    let mut reserved = matrix.reserved.clone();
    let mut open = matrix.open_seats();
    let mut outcome = AdmissionOutcome::default();
    for scored in ranked {
        let applicant = &scored.applicant;
        let quota = reserved.get_mut(&applicant.category);
        if applicant.category != ReservationCategory::General
            && let Some(seats) = quota
            && *seats > 0
        {
            *seats -= 1;
            outcome.admitted.push(SeatAllocation {
                applicant_id: applicant.id,
                application_no: applicant.application_no.clone(),
                category: applicant.category,
                seat_kind: SeatKind::Reserved,
                score: scored.score,
            });
            continue;
        }
        if open > 0 {
            open -= 1;
            outcome.admitted.push(SeatAllocation {
                applicant_id: applicant.id,
                application_no: applicant.application_no.clone(),
                category: applicant.category,
                seat_kind: SeatKind::Open,
                score: scored.score,
            });
            continue;
        }
        outcome.waitlisted.push(applicant.id);
    }
    let unfilled = open + reserved.values().sum::<u32>();
    Ok((outcome, unfilled))
}

/// Field types the public application form supports.
pub const APPLICATION_FIELD_TYPES: [&str; 6] =
    ["text", "textarea", "select", "date", "number", "checkbox"];

/// One configurable field on the public application form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicationField {
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub required: bool,
    pub options: Vec<String>,
}

impl ApplicationField {
    pub fn validate(&self) -> Result<(), DomainError> {
        let key = self.key.trim();
        if key.is_empty()
            || key.len() > 40
            || !key.starts_with(|c: char| c.is_ascii_lowercase())
            || !key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(DomainError::validation(
                "a field key is lowercase letters, digits and underscores, starting with a letter",
            ));
        }
        let label = self.label.trim();
        if label.is_empty() || label.chars().count() > 80 {
            return Err(DomainError::validation(
                "a field label of up to 80 characters is required",
            ));
        }
        if !APPLICATION_FIELD_TYPES.contains(&self.field_type.as_str()) {
            return Err(DomainError::validation("unknown field type"));
        }
        if self.field_type == "select" {
            if self.options.is_empty() || self.options.len() > 20 {
                return Err(DomainError::validation(
                    "a select field needs 1 to 20 options",
                ));
            }
            if self
                .options
                .iter()
                .any(|option| option.trim().is_empty() || option.chars().count() > 80)
            {
                return Err(DomainError::validation("options are 1 to 80 characters"));
            }
        }
        Ok(())
    }
}

/// Validates submitted answers against the configured fields. Unknown keys
/// are ignored so a form opened before a field was removed still submits; the
/// caller stores only configured keys.
pub fn validate_application_values(
    fields: &[ApplicationField],
    values: &std::collections::BTreeMap<String, String>,
) -> Result<(), DomainError> {
    for field in fields {
        field.validate()?;
        let value = values.get(&field.key).map(|v| v.trim()).unwrap_or("");
        if field.required && value.is_empty() {
            return Err(DomainError::validation(format!(
                "{} is required",
                field.label
            )));
        }
        if value.is_empty() {
            continue;
        }
        if value.chars().count() > 2000 {
            return Err(DomainError::validation(format!(
                "{} is capped at 2000 characters",
                field.label
            )));
        }
        match field.field_type.as_str() {
            "number" => {
                if value.parse::<f64>().is_err() {
                    return Err(DomainError::validation(format!(
                        "{} must be a number",
                        field.label
                    )));
                }
            }
            "date" => {
                if chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_err() {
                    return Err(DomainError::validation(format!(
                        "{} must be a date",
                        field.label
                    )));
                }
            }
            "select" => {
                if !field.options.iter().any(|option| option == value) {
                    return Err(DomainError::validation(format!(
                        "{} has an unknown choice",
                        field.label
                    )));
                }
            }
            "checkbox" if !matches!(value, "true" | "false") => {
                return Err(DomainError::validation(format!(
                    "{} must be true or false",
                    field.label
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn applicant(
        no: &str,
        academic: i32,
        entrance: i32,
        interview: i32,
        category: ReservationCategory,
    ) -> Applicant {
        Applicant {
            id: Uuid::new_v4(),
            application_no: no.into(),
            name: format!("Applicant {no}"),
            academic_percent: BasisPoints::new(academic),
            entrance_percent: BasisPoints::new(entrance),
            interview_percent: BasisPoints::new(interview),
            category,
        }
    }

    fn weights() -> MeritWeights {
        MeritWeights {
            academic: BasisPoints::new(4_000),
            entrance: BasisPoints::new(4_000),
            interview: BasisPoints::new(2_000),
        }
    }

    #[test]
    fn merit_score_is_weighted_and_validated() {
        let a = applicant("A1", 8_000, 6_000, 9_000, ReservationCategory::General);
        // 80*40 + 60*40 + 90*20 = 3200+2400+1800 = 7400
        assert_eq!(
            merit_score(&a, &weights()).unwrap(),
            BasisPoints::new(7_400)
        );
        let bad = MeritWeights {
            academic: BasisPoints::new(5_000),
            entrance: BasisPoints::new(5_000),
            interview: BasisPoints::new(5_000),
        };
        assert!(merit_score(&a, &bad).is_err());
    }

    #[test]
    fn ranking_is_deterministic_with_tiebreaks() {
        let list = vec![
            applicant("B", 9_000, 5_000, 5_000, ReservationCategory::General),
            applicant("A", 9_000, 5_000, 5_000, ReservationCategory::General),
            applicant("C", 9_500, 5_000, 5_000, ReservationCategory::General),
        ];
        let ranked = rank_merit(&list, &weights()).unwrap();
        assert_eq!(ranked[0].applicant.application_no, "C");
        // Equal scores: application number breaks the tie.
        assert_eq!(ranked[1].applicant.application_no, "A");
        assert_eq!(ranked[2].applicant.application_no, "B");
    }

    #[test]
    fn seat_matrix_validates() {
        let mut reserved = std::collections::BTreeMap::new();
        reserved.insert(ReservationCategory::Sc, 30);
        reserved.insert(ReservationCategory::Obc, 40);
        let matrix = SeatMatrix {
            total: 100,
            reserved,
        };
        matrix.validate().unwrap();
        assert_eq!(matrix.open_seats(), 30);

        let bad = SeatMatrix {
            total: 10,
            reserved: [(ReservationCategory::Sc, 11)].into(),
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn allocation_respects_quota_then_open_then_waitlist() {
        let list = vec![
            applicant("1", 9_000, 9_000, 9_000, ReservationCategory::Sc),
            applicant("2", 8_500, 8_500, 8_500, ReservationCategory::General),
            applicant("3", 8_000, 8_000, 8_000, ReservationCategory::Sc),
            applicant("4", 7_000, 7_000, 7_000, ReservationCategory::General),
        ];
        let ranked = rank_merit(&list, &weights()).unwrap();
        let mut reserved = std::collections::BTreeMap::new();
        reserved.insert(ReservationCategory::Sc, 1);
        let matrix = SeatMatrix { total: 3, reserved };
        let (outcome, unfilled) = allocate_seats(&ranked, &matrix).unwrap();
        assert_eq!(outcome.admitted.len(), 3);
        assert_eq!(outcome.waitlisted.len(), 1);
        assert_eq!(unfilled, 0);
        // First SC takes the SC quota, second SC takes an open seat.
        assert_eq!(outcome.admitted[0].seat_kind, SeatKind::Reserved);
        assert_eq!(outcome.admitted[2].seat_kind, SeatKind::Open);
    }

    #[test]
    fn unfilled_reserved_seats_are_reported() {
        let list = vec![applicant(
            "1",
            8_000,
            8_000,
            8_000,
            ReservationCategory::General,
        )];
        let ranked = rank_merit(&list, &weights()).unwrap();
        let matrix = SeatMatrix {
            total: 10,
            reserved: [(ReservationCategory::St, 4)].into(),
        };
        let (outcome, unfilled) = allocate_seats(&ranked, &matrix).unwrap();
        assert_eq!(outcome.admitted.len(), 1);
        assert_eq!(unfilled, 9);
    }

    fn field(key: &str, field_type: &str, required: bool) -> ApplicationField {
        ApplicationField {
            key: key.into(),
            label: format!("Label {key}"),
            field_type: field_type.into(),
            required,
            options: if field_type == "select" {
                vec!["a".into(), "b".into()]
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn application_fields_are_validated() {
        assert!(field("previous_school", "text", false).validate().is_ok());
        assert!(field("Previous School", "text", false).validate().is_err());
        assert!(field("score", "unknown", false).validate().is_err());
        let mut select = field("choice", "select", false);
        select.options.clear();
        assert!(select.validate().is_err());
    }

    #[test]
    fn application_values_follow_the_fields() {
        use std::collections::BTreeMap;
        let fields = vec![
            field("previous_school", "text", true),
            field("score", "number", false),
            field("choice", "select", false),
            field("consent", "checkbox", false),
        ];
        let mut values = BTreeMap::new();
        values.insert(
            "previous_school".to_string(),
            "Delhi Public School".to_string(),
        );
        assert!(validate_application_values(&fields, &values).is_ok());
        values.insert("score".to_string(), "not a number".to_string());
        assert!(validate_application_values(&fields, &values).is_err());
        values.insert("score".to_string(), "87.5".to_string());
        values.insert("choice".to_string(), "c".to_string());
        assert!(validate_application_values(&fields, &values).is_err());
        values.insert("choice".to_string(), "a".to_string());
        values.insert("consent".to_string(), "true".to_string());
        assert!(validate_application_values(&fields, &values).is_ok());
        // Unknown keys are ignored, but required fields are still enforced.
        let mut stale = BTreeMap::new();
        stale.insert("removed_field".to_string(), "x".to_string());
        assert!(validate_application_values(&fields, &stale).is_err());
    }
}

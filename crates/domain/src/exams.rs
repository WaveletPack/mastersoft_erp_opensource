//! Examination rules: component aggregation, moderation, grading, GPA/CGPA,
//! result lifecycle and publishing embargo.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{DomainError, DomainResult};
use crate::money::BasisPoints;

/// A component of an exam scheme (internal, external, practical...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamComponent {
    pub name: String,
    pub max_marks: u32,
    pub weight: BasisPoints,
    pub obtained: Option<u32>,
}

impl ExamComponent {
    pub fn new(name: impl Into<String>, max_marks: u32, weight: BasisPoints) -> Self {
        Self {
            name: name.into(),
            max_marks,
            weight,
            obtained: None,
        }
    }

    pub fn with_marks(mut self, obtained: u32) -> Self {
        self.obtained = Some(obtained);
        self
    }

    /// Marks as a percentage of the maximum, in basis points.
    pub fn percentage(&self) -> Option<BasisPoints> {
        let obtained = self.obtained?;
        if self.max_marks == 0 {
            return None;
        }
        let bp = i64::from(obtained)
            .checked_mul(10_000)?
            .checked_div(i64::from(self.max_marks))?;
        i32::try_from(bp).ok().map(BasisPoints::new)
    }
}

/// Aggregates component percentages by weight into a final percentage.
///
/// All components must have marks entered, weights must sum to 100%, and
/// obtained marks must not exceed the component maximum.
pub fn aggregate_components(components: &[ExamComponent]) -> DomainResult<BasisPoints> {
    if components.is_empty() {
        return Err(DomainError::validation("no exam components"));
    }
    let weight_sum: i32 = components.iter().map(|c| c.weight.get()).sum();
    if weight_sum != BasisPoints::HUNDRED_PERCENT.get() {
        return Err(DomainError::validation(
            "component weights must sum to 100%",
        ));
    }
    let mut total: i128 = 0;
    for component in components {
        let obtained = component.obtained.ok_or_else(|| {
            DomainError::validation(format!("marks missing for {}", component.name))
        })?;
        if obtained > component.max_marks {
            return Err(DomainError::field_validation(
                &component.name,
                "obtained marks exceed maximum",
            ));
        }
        if component.max_marks == 0 {
            return Err(DomainError::field_validation(
                &component.name,
                "maximum marks must be positive",
            ));
        }
        let contribution = i128::from(obtained)
            .checked_mul(i128::from(component.weight.get()))
            .and_then(|v| v.checked_div(i128::from(component.max_marks)))
            .ok_or(DomainError::Overflow)?;
        total = total
            .checked_add(contribution)
            .ok_or(DomainError::Overflow)?;
    }
    // Weights sum to 100%, so the weighted sum is already in basis points.
    i32::try_from(total)
        .ok()
        .filter(|v| (0..=10_000).contains(v))
        .map(BasisPoints::new)
        .ok_or(DomainError::Overflow)
}

/// Moderation applied before grading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Moderation {
    None,
    Grace { marks: u32 },
    Scale { factor: BasisPoints },
}

/// Applies moderation to a raw mark, clamped to `[0, max_marks]`.
pub fn moderate(raw: u32, max_marks: u32, moderation: Moderation) -> DomainResult<u32> {
    if raw > max_marks {
        return Err(DomainError::validation("raw marks exceed maximum"));
    }
    let moderated = match moderation {
        Moderation::None => raw,
        Moderation::Grace { marks } => raw.saturating_add(marks),
        Moderation::Scale { factor } => {
            let scaled = i64::from(raw)
                .checked_mul(i64::from(factor.get()))
                .and_then(|v| v.checked_div(10_000))
                .ok_or(DomainError::Overflow)?;
            u32::try_from(scaled).map_err(|_| DomainError::Overflow)?
        }
    };
    Ok(moderated.min(max_marks))
}

/// A grade band. Bands are sorted by descending minimum percentage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeBand {
    pub grade: String,
    pub min_percentage: BasisPoints,
    /// Grade points on a 0-10 scale (stored as integer, e.g. 9).
    pub points: u8,
    pub description: String,
}

/// A configurable grading scale, e.g. the Indian 10-point CBCS scale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradingScale {
    pub name: String,
    bands: Vec<GradeBand>,
}

impl GradingScale {
    /// Creates a scale, validating full coverage and descending order.
    pub fn new(name: impl Into<String>, mut bands: Vec<GradeBand>) -> DomainResult<Self> {
        if bands.is_empty() {
            return Err(DomainError::validation(
                "grading scale needs at least one band",
            ));
        }
        bands.sort_by_key(|b| std::cmp::Reverse(b.min_percentage));
        if bands[0].min_percentage.get() > 10_000 {
            return Err(DomainError::validation("grade minimum exceeds 100%"));
        }
        for band in &bands {
            if !(0..=10).contains(&band.points) {
                return Err(DomainError::validation("grade points must be 0-10"));
            }
        }
        if bands.last().map(|b| b.min_percentage) != Some(BasisPoints::ZERO) {
            return Err(DomainError::validation(
                "grading scale must include a band starting at 0%",
            ));
        }
        Ok(Self {
            name: name.into(),
            bands,
        })
    }

    /// The standard 10-point Indian CBCS scale used by the demo institution.
    pub fn cbcs_10_point() -> Self {
        let band = |grade: &str, min: i32, points: u8, description: &str| GradeBand {
            grade: grade.into(),
            min_percentage: BasisPoints::new(min),
            points,
            description: description.into(),
        };
        Self {
            name: "CBCS 10-point".into(),
            bands: vec![
                band("O", 9_000, 10, "Outstanding"),
                band("A+", 8_000, 9, "Excellent"),
                band("A", 7_000, 8, "Very good"),
                band("B+", 6_000, 7, "Good"),
                band("B", 5_000, 6, "Above average"),
                band("C", 4_000, 5, "Average"),
                band("P", 3_500, 4, "Pass"),
                band("F", 0, 0, "Fail"),
            ],
        }
    }

    pub fn bands(&self) -> &[GradeBand] {
        &self.bands
    }

    pub fn grade_for(&self, percentage: BasisPoints) -> Option<&GradeBand> {
        self.bands
            .iter()
            .find(|band| percentage >= band.min_percentage)
    }

    pub fn is_pass(&self, percentage: BasisPoints) -> bool {
        self.grade_for(percentage).is_some_and(|b| b.points > 0)
    }
}

/// One course result used for SGPA.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourseResult {
    pub course_code: String,
    pub credits: u16,
    pub grade_points: u8,
    pub passed: bool,
}

/// Semester GPA on a 0-10 scale with two decimals, stored as hundredths
/// (e.g. 875 = 8.75).
pub fn sgpa(results: &[CourseResult]) -> Option<u32> {
    let total_credits: u64 = results
        .iter()
        .filter(|r| r.passed)
        .map(|r| u64::from(r.credits))
        .sum();
    if total_credits == 0 {
        return None;
    }
    let weighted: u64 = results
        .iter()
        .filter(|r| r.passed)
        .map(|r| u64::from(r.credits) * u64::from(r.grade_points))
        .sum();
    // (grade points * 100 / credits) with rounding.
    let scaled = weighted.checked_mul(100)?.checked_add(total_credits / 2)? / total_credits;
    u32::try_from(scaled).ok()
}

/// Cumulative GPA across semesters, hundredths scale, weighted by credits.
pub fn cgpa(semesters: &[(u32, u32)]) -> Option<u32> {
    let credits: u64 = semesters.iter().map(|(c, _)| u64::from(*c)).sum();
    if credits == 0 {
        return None;
    }
    let weighted: u64 = semesters
        .iter()
        .map(|(c, g)| u64::from(*c) * u64::from(*g))
        .sum();
    let scaled = weighted.checked_add(credits / 2)? / credits;
    u32::try_from(scaled).ok()
}

/// Result lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultStatus {
    Draft,
    Moderation,
    Approved,
    Published,
    Withheld,
}

impl ResultStatus {
    pub fn can_transition_to(self, next: ResultStatus) -> bool {
        matches!(
            (self, next),
            (ResultStatus::Draft, ResultStatus::Moderation)
                | (ResultStatus::Moderation, ResultStatus::Draft)
                | (ResultStatus::Moderation, ResultStatus::Approved)
                | (ResultStatus::Approved, ResultStatus::Moderation)
                | (ResultStatus::Approved, ResultStatus::Published)
                | (ResultStatus::Approved, ResultStatus::Withheld)
                | (ResultStatus::Withheld, ResultStatus::Approved)
                | (ResultStatus::Published, ResultStatus::Withheld)
        )
    }

    pub fn transition(self, next: ResultStatus) -> DomainResult<ResultStatus> {
        if self.can_transition_to(next) {
            Ok(next)
        } else {
            Err(DomainError::InvalidTransition {
                from: format!("{self:?}"),
                to: format!("{next:?}"),
            })
        }
    }

    pub fn is_visible_to_student(self) -> bool {
        matches!(self, ResultStatus::Published)
    }
}

/// Whether a result may be published now, taking any embargo into account.
pub fn can_publish(
    status: ResultStatus,
    embargo_until: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> DomainResult<()> {
    if status != ResultStatus::Approved {
        return Err(DomainError::validation(
            "only approved results can be published",
        ));
    }
    if let Some(until) = embargo_until
        && now < until
    {
        return Err(DomainError::conflict(
            "result is under embargo and cannot be published yet",
        ));
    }
    Ok(())
}

/// Revaluation workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevaluationState {
    Requested,
    FeePending,
    UnderReview,
    Revised,
    Rejected,
    Closed,
}

impl RevaluationState {
    pub fn next_states(self) -> &'static [RevaluationState] {
        use RevaluationState::*;
        match self {
            Requested => &[FeePending, UnderReview, Closed],
            FeePending => &[UnderReview, Closed],
            UnderReview => &[Revised, Rejected],
            Revised | Rejected => &[Closed],
            Closed => &[],
        }
    }

    pub fn move_to(self, next: RevaluationState) -> DomainResult<Self> {
        if self.next_states().contains(&next) {
            Ok(next)
        } else {
            Err(DomainError::InvalidTransition {
                from: format!("{self:?}"),
                to: format!("{next:?}"),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn components() -> Vec<ExamComponent> {
        vec![
            ExamComponent::new("Internal", 30, BasisPoints::new(2_500)).with_marks(24),
            ExamComponent::new("External", 70, BasisPoints::new(7_500)).with_marks(56),
        ]
    }

    #[test]
    fn aggregation_weights_components() {
        // 24/30 = 80% * 25% + 56/70 = 80% * 75% = 80% overall
        assert_eq!(
            aggregate_components(&components()).unwrap(),
            BasisPoints::new(8_000)
        );
    }

    #[test]
    fn aggregation_rejects_missing_marks_and_bad_weights() {
        let mut c = components();
        c[1].obtained = None;
        assert!(aggregate_components(&c).is_err());

        let c = vec![ExamComponent::new("Only", 100, BasisPoints::new(5_000)).with_marks(50)];
        assert!(aggregate_components(&c).is_err());
    }

    #[test]
    fn aggregation_rejects_marks_above_max() {
        let c = vec![ExamComponent::new("X", 10, BasisPoints::HUNDRED_PERCENT).with_marks(11)];
        assert!(aggregate_components(&c).is_err());
    }

    #[test]
    fn moderation_is_clamped() {
        assert_eq!(
            moderate(38, 100, Moderation::Grace { marks: 5 }).unwrap(),
            43
        );
        assert_eq!(
            moderate(98, 100, Moderation::Grace { marks: 5 }).unwrap(),
            100
        );
        assert_eq!(
            moderate(
                60,
                100,
                Moderation::Scale {
                    factor: BasisPoints::new(15_000)
                }
            )
            .unwrap(),
            90
        );
        assert!(moderate(101, 100, Moderation::None).is_err());
    }

    #[test]
    fn grading_scale_bands() {
        let scale = GradingScale::cbcs_10_point();
        assert_eq!(scale.grade_for(BasisPoints::new(9_500)).unwrap().grade, "O");
        assert_eq!(
            scale.grade_for(BasisPoints::new(8_500)).unwrap().grade,
            "A+"
        );
        assert_eq!(scale.grade_for(BasisPoints::new(3_500)).unwrap().grade, "P");
        assert_eq!(scale.grade_for(BasisPoints::new(3_499)).unwrap().grade, "F");
        assert!(scale.is_pass(BasisPoints::new(4_000)));
        assert!(!scale.is_pass(BasisPoints::new(2_000)));
    }

    #[test]
    fn grading_scale_validation() {
        let bad = GradingScale::new(
            "bad",
            vec![GradeBand {
                grade: "A".into(),
                min_percentage: BasisPoints::new(5_000),
                points: 9,
                description: String::new(),
            }],
        );
        assert!(bad.is_err(), "scale without a 0% band must be rejected");
    }

    #[test]
    fn gpa_math() {
        let results = vec![
            CourseResult {
                course_code: "CS101".into(),
                credits: 4,
                grade_points: 9,
                passed: true,
            },
            CourseResult {
                course_code: "CS102".into(),
                credits: 3,
                grade_points: 8,
                passed: true,
            },
            CourseResult {
                course_code: "CS103".into(),
                credits: 3,
                grade_points: 0,
                passed: false,
            },
        ];
        // (4*9 + 3*8) / 7 = 60/7 = 8.571 -> 857 (hundredths)
        assert_eq!(sgpa(&results), Some(857));
        assert_eq!(cgpa(&[(20, 850), (20, 900)]), Some(875));
        assert_eq!(sgpa(&[]), None);
    }

    #[test]
    fn result_lifecycle() {
        assert!(ResultStatus::Draft.can_transition_to(ResultStatus::Moderation));
        assert!(!ResultStatus::Draft.can_transition_to(ResultStatus::Published));
        assert!(ResultStatus::Approved.can_transition_to(ResultStatus::Published));
        assert!(ResultStatus::Published.is_visible_to_student());
        assert!(!ResultStatus::Approved.is_visible_to_student());
    }

    #[test]
    fn embargo_blocks_publishing() {
        let now = Utc::now();
        assert!(can_publish(ResultStatus::Approved, None, now).is_ok());
        assert!(
            can_publish(
                ResultStatus::Approved,
                Some(now + chrono::Duration::hours(1)),
                now
            )
            .is_err()
        );
        assert!(
            can_publish(
                ResultStatus::Approved,
                Some(now - chrono::Duration::hours(1)),
                now
            )
            .is_ok()
        );
        assert!(can_publish(ResultStatus::Draft, None, now).is_err());
    }

    #[test]
    fn revaluation_workflow_is_guarded() {
        use RevaluationState::*;
        assert_eq!(Requested.move_to(UnderReview).unwrap(), UnderReview);
        assert!(Requested.move_to(Revised).is_err());
        assert_eq!(UnderReview.move_to(Revised).unwrap(), Revised);
        assert_eq!(Revised.move_to(Closed).unwrap(), Closed);
    }
}

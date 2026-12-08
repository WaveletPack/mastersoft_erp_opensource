//! Outcome-based education: CO attainment roll-up into PO attainment.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::BasisPoints;

/// One CO → PO mapping. Level is the strength (1 = slight, 3 = substantial).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoPoMapping {
    pub course_outcome: String,
    pub program_outcome: String,
    pub level: u8,
}

impl CoPoMapping {
    pub fn clamped_level(&self) -> u8 {
        self.level.clamp(1, 3)
    }
}

/// Computes attainment per program outcome as the level-weighted average of
/// its mapped course outcomes. COs without a recorded attainment are ignored;
/// POs with no usable mapping are omitted.
pub fn po_attainment(
    mappings: &[CoPoMapping],
    co_attainment: &BTreeMap<String, BasisPoints>,
) -> BTreeMap<String, BasisPoints> {
    let mut accumulators: BTreeMap<String, (i128, i128)> = BTreeMap::new();
    for mapping in mappings {
        if mapping.level == 0 {
            continue; // level 0 means "not mapped"
        }
        let Some(score) = co_attainment.get(&mapping.course_outcome) else {
            continue;
        };
        let level = i128::from(mapping.clamped_level());
        let entry = accumulators
            .entry(mapping.program_outcome.clone())
            .or_insert((0, 0));
        entry.0 += i128::from(score.get()) * level;
        entry.1 += level;
    }
    accumulators
        .into_iter()
        .filter_map(|(po, (weighted, weight))| {
            if weight == 0 {
                return None;
            }
            let average = weighted / weight;
            i32::try_from(average)
                .ok()
                .map(|value| (po, BasisPoints::new(value)))
        })
        .collect()
}

/// Mean attainment across a set of scores, or `None` when empty.
pub fn average(scores: &[BasisPoints]) -> Option<BasisPoints> {
    if scores.is_empty() {
        return None;
    }
    let total: i128 = scores.iter().map(|s| i128::from(s.get())).sum();
    i32::try_from(total / scores.len() as i128)
        .ok()
        .map(BasisPoints::new)
}

/// Whether a PO has reached the institution's target (e.g. 60%).
pub fn meets_target(score: BasisPoints, target: BasisPoints) -> bool {
    score >= target
}

/// Attainment band used by reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttainmentBand {
    Excellent,
    Good,
    Satisfactory,
    NeedsImprovement,
}

impl AttainmentBand {
    pub fn classify(score: BasisPoints) -> Self {
        match score.get() {
            8_000.. => Self::Excellent,
            6_500..=7_999 => Self::Good,
            5_000..=6_499 => Self::Satisfactory,
            _ => Self::NeedsImprovement,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping(co: &str, po: &str, level: u8) -> CoPoMapping {
        CoPoMapping {
            course_outcome: co.into(),
            program_outcome: po.into(),
            level,
        }
    }

    #[test]
    fn weighted_average_by_mapping_level() {
        let mappings = vec![mapping("CO1", "PO1", 3), mapping("CO2", "PO1", 1)];
        let scores = BTreeMap::from([
            ("CO1".to_string(), BasisPoints::new(8_000)),
            ("CO2".to_string(), BasisPoints::new(4_000)),
        ]);
        let attainment = po_attainment(&mappings, &scores);
        // (8000*3 + 4000*1) / 4 = 7000
        assert_eq!(attainment["PO1"], BasisPoints::new(7_000));
    }

    #[test]
    fn missing_scores_are_ignored() {
        let mappings = vec![mapping("CO1", "PO1", 3), mapping("CO9", "PO1", 3)];
        let scores = BTreeMap::from([("CO1".to_string(), BasisPoints::new(6_000))]);
        let attainment = po_attainment(&mappings, &scores);
        assert_eq!(attainment["PO1"], BasisPoints::new(6_000));
        assert_eq!(po_attainment(&[], &scores).len(), 0);
    }

    #[test]
    fn levels_are_clamped() {
        let mappings = vec![mapping("CO1", "PO1", 9), mapping("CO2", "PO1", 0)];
        let scores = BTreeMap::from([
            ("CO1".to_string(), BasisPoints::new(9_000)),
            ("CO2".to_string(), BasisPoints::new(0)),
        ]);
        // Level 9 clamps to 3; level 0 is treated as unmapped and skipped.
        let attainment = po_attainment(&mappings, &scores);
        assert_eq!(attainment["PO1"], BasisPoints::new(9_000));
    }

    #[test]
    fn averages_and_targets() {
        assert_eq!(average(&[]), None);
        assert_eq!(
            average(&[BasisPoints::new(4_000), BasisPoints::new(6_000)]),
            Some(BasisPoints::new(5_000))
        );
        assert!(meets_target(
            BasisPoints::new(6_000),
            BasisPoints::new(6_000)
        ));
        assert!(!meets_target(
            BasisPoints::new(5_999),
            BasisPoints::new(6_000)
        ));
    }

    #[test]
    fn bands_classify() {
        assert_eq!(
            AttainmentBand::classify(BasisPoints::new(8_500)),
            AttainmentBand::Excellent
        );
        assert_eq!(
            AttainmentBand::classify(BasisPoints::new(7_000)),
            AttainmentBand::Good
        );
        assert_eq!(
            AttainmentBand::classify(BasisPoints::new(5_500)),
            AttainmentBand::Satisfactory
        );
        assert_eq!(
            AttainmentBand::classify(BasisPoints::new(2_000)),
            AttainmentBand::NeedsImprovement
        );
    }
}

//! Online assessment grading.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    /// Exactly one correct option.
    Single,
    /// One or more correct options, order-insensitive.
    Multiple,
}

/// A question as stored in the question bank, with the answer key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradedQuestion {
    pub id: String,
    pub kind: QuestionKind,
    pub correct: Vec<u32>,
    pub marks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct QuizScore {
    pub awarded: u32,
    pub max: u32,
    pub correct: u32,
    pub wrong: u32,
    pub skipped: u32,
}

impl QuizScore {
    pub fn percentage_bp(self) -> i32 {
        if self.max == 0 {
            return 0;
        }
        i32::try_from(i64::from(self.awarded) * 10_000 / i64::from(self.max)).unwrap_or(0)
    }
}

/// Grades a submission. Multi-select answers are compared as sets; a
/// partially correct multi-select earns nothing (configurable policy is
/// applied by the caller using `marks`).
pub fn grade(
    questions: &[GradedQuestion],
    answers: &BTreeMap<String, Vec<u32>>,
) -> Result<QuizScore, DomainError> {
    let mut score = QuizScore::default();
    for question in questions {
        if question.marks == 0 {
            return Err(DomainError::validation("question marks must be positive"));
        }
        if question.correct.is_empty() {
            return Err(DomainError::validation("question has no answer key"));
        }
        if question.kind == QuestionKind::Single && question.correct.len() != 1 {
            return Err(DomainError::validation(
                "single-choice question must have exactly one correct option",
            ));
        }
        score.max += question.marks;
        match answers.get(&question.id) {
            None => score.skipped += 1,
            Some(answer) => {
                let given: BTreeSet<u32> = answer.iter().copied().collect();
                let expected: BTreeSet<u32> = question.correct.iter().copied().collect();
                if given == expected {
                    score.correct += 1;
                    score.awarded += question.marks;
                } else {
                    score.wrong += 1;
                }
            }
        }
    }
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(id: &str, kind: QuestionKind, correct: &[u32], marks: u32) -> GradedQuestion {
        GradedQuestion {
            id: id.into(),
            kind,
            correct: correct.to_vec(),
            marks,
        }
    }

    fn answers(rows: &[(&str, &[u32])]) -> BTreeMap<String, Vec<u32>> {
        rows.iter()
            .map(|(id, values)| ((*id).to_string(), values.to_vec()))
            .collect()
    }

    #[test]
    fn grades_single_and_multiple() {
        let questions = vec![
            question("q1", QuestionKind::Single, &[1], 2),
            question("q2", QuestionKind::Multiple, &[0, 2], 3),
        ];
        let score = grade(&questions, &answers(&[("q1", &[1]), ("q2", &[2, 0])])).unwrap();
        assert_eq!(score.awarded, 5);
        assert_eq!(score.max, 5);
        assert_eq!(score.correct, 2);
        assert_eq!(score.percentage_bp(), 10_000);
    }

    #[test]
    fn wrong_and_skipped_are_counted() {
        let questions = vec![
            question("q1", QuestionKind::Single, &[1], 2),
            question("q2", QuestionKind::Multiple, &[0, 2], 3),
        ];
        let score = grade(&questions, &answers(&[("q1", &[0])])).unwrap();
        assert_eq!(score.wrong, 1);
        assert_eq!(score.skipped, 1);
        assert_eq!(score.awarded, 0);
        assert_eq!(score.max, 5);
        assert_eq!(score.percentage_bp(), 0);
    }

    #[test]
    fn partial_multi_select_scores_zero() {
        let questions = vec![question("q2", QuestionKind::Multiple, &[0, 2], 3)];
        let score = grade(&questions, &answers(&[("q2", &[0])])).unwrap();
        assert_eq!(score.awarded, 0);
        assert_eq!(score.wrong, 1);
    }

    #[test]
    fn rejects_malformed_questions() {
        let bad_marks = vec![question("q", QuestionKind::Single, &[0], 0)];
        assert!(grade(&bad_marks, &BTreeMap::new()).is_err());
        let no_key = vec![question("q", QuestionKind::Single, &[], 1)];
        assert!(grade(&no_key, &BTreeMap::new()).is_err());
        let two_answers = vec![question("q", QuestionKind::Single, &[0, 1], 1)];
        assert!(grade(&two_answers, &BTreeMap::new()).is_err());
    }

    #[test]
    fn empty_quiz_scores_zero() {
        let score = grade(&[], &BTreeMap::new()).unwrap();
        assert_eq!(score, QuizScore::default());
        assert_eq!(score.percentage_bp(), 0);
    }
}

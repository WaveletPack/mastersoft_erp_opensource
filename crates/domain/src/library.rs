//! Library circulation rules: due dates, fines and renewals.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{DomainError, Money};

/// Policy for loans. Institutions configure their own values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoanRules {
    pub loan_days: u32,
    pub max_renewals: u32,
    pub fine_per_day: Money,
    pub fine_cap: Option<Money>,
}

impl Default for LoanRules {
    fn default() -> Self {
        Self {
            loan_days: 14,
            max_renewals: 2,
            fine_per_day: Money::from_minor(500),      // ₹5/day
            fine_cap: Some(Money::from_minor(50_000)), // ₹500
        }
    }
}

impl LoanRules {
    pub fn validate(self) -> Result<(), DomainError> {
        if self.loan_days == 0 {
            return Err(DomainError::validation("loan period must be positive"));
        }
        if self.fine_per_day.is_negative() {
            return Err(DomainError::validation("fine cannot be negative"));
        }
        if let Some(cap) = self.fine_cap
            && cap.is_negative()
        {
            return Err(DomainError::validation("fine cap cannot be negative"));
        }
        Ok(())
    }

    pub fn due_date(self, issued_on: NaiveDate) -> NaiveDate {
        issued_on + chrono::Duration::days(i64::from(self.loan_days))
    }

    /// Whole days overdue (0 when returned on or before the due date).
    pub fn overdue_days(self, due_on: NaiveDate, returned_on: NaiveDate) -> u32 {
        let days = (returned_on - due_on).num_days();
        if days <= 0 {
            0
        } else {
            u32::try_from(days).unwrap_or(u32::MAX)
        }
    }

    /// Fine for a return, already capped.
    pub fn fine(self, due_on: NaiveDate, returned_on: NaiveDate) -> Result<Money, DomainError> {
        self.validate()?;
        let days = self.overdue_days(due_on, returned_on);
        let total = self
            .fine_per_day
            .checked_mul_qty(days)
            .ok_or(DomainError::Overflow)?;
        Ok(match self.fine_cap {
            Some(cap) => total.min(cap),
            None => total,
        })
    }

    /// A loan can be renewed while renewals remain and nobody is waiting.
    pub fn can_renew(self, renewals_used: u32, has_reservation: bool) -> bool {
        renewals_used < self.max_renewals && !has_reservation
    }
}

/// Lifecycle of a loan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoanState {
    Issued,
    Returned,
    Overdue,
    Lost,
}

impl LoanState {
    pub fn can_return(self) -> bool {
        matches!(self, Self::Issued | Self::Overdue)
    }

    pub fn can_renew(self) -> bool {
        matches!(self, Self::Issued)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn due_date_adds_loan_period() {
        let rules = LoanRules::default();
        assert_eq!(rules.due_date(date(2026, 1, 1)), date(2026, 1, 15));
    }

    #[test]
    fn fine_is_per_overdue_day_and_capped() {
        let rules = LoanRules::default();
        assert_eq!(
            rules.fine(date(2026, 1, 10), date(2026, 1, 8)).unwrap(),
            Money::ZERO
        );
        assert_eq!(
            rules.fine(date(2026, 1, 10), date(2026, 1, 13)).unwrap(),
            Money::from_minor(1_500)
        );
        // 200 overdue days would be ₹1000, capped at ₹500.
        assert_eq!(
            rules.fine(date(2026, 1, 10), date(2026, 7, 29)).unwrap(),
            Money::from_minor(50_000)
        );
    }

    #[test]
    fn overdue_days_are_whole_days() {
        let rules = LoanRules::default();
        assert_eq!(rules.overdue_days(date(2026, 1, 10), date(2026, 1, 10)), 0);
        assert_eq!(rules.overdue_days(date(2026, 1, 10), date(2026, 1, 9)), 0);
        assert_eq!(rules.overdue_days(date(2026, 1, 10), date(2026, 1, 12)), 2);
    }

    #[test]
    fn renewal_respects_limit_and_reservations() {
        let rules = LoanRules::default();
        assert!(rules.can_renew(0, false));
        assert!(rules.can_renew(1, false));
        assert!(!rules.can_renew(2, false));
        assert!(!rules.can_renew(0, true));
    }

    #[test]
    fn validation_rejects_bad_rules() {
        let bad = LoanRules {
            loan_days: 0,
            ..LoanRules::default()
        };
        assert!(bad.validate().is_err());
        assert!(LoanRules::default().validate().is_ok());
    }

    #[test]
    fn loan_state_transitions() {
        assert!(LoanState::Issued.can_return());
        assert!(LoanState::Overdue.can_return());
        assert!(!LoanState::Returned.can_return());
        assert!(LoanState::Issued.can_renew());
        assert!(!LoanState::Overdue.can_renew());
    }
}

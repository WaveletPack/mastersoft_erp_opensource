//! Money arithmetic for CampusRS.
//!
//! Money is always a signed integer count of the currency's minor unit
//! (paise for INR). Floating point is never used for money, so every result is
//! exact and every fallible operation is checked.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

use crate::error::DomainError;

/// An exact monetary amount in minor units (paise).
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Self = Self(0);

    pub const fn from_minor(minor: i64) -> Self {
        Self(minor)
    }

    /// The raw minor-unit value, for persistence only.
    pub const fn minor(self) -> i64 {
        self.0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }

    pub fn checked_neg(self) -> Option<Self> {
        self.0.checked_neg().map(Self)
    }

    pub fn checked_mul_qty(self, quantity: u32) -> Option<Self> {
        self.0.checked_mul(i64::from(quantity)).map(Self)
    }

    /// Applies a rate in basis points, rounding half away from zero.
    pub fn percent(self, rate: BasisPoints) -> Option<Self> {
        let numerator = i128::from(self.0) * i128::from(rate.0);
        let denominator = 10_000i128;
        let rounded = if numerator >= 0 {
            (numerator + denominator / 2) / denominator
        } else {
            (numerator - denominator / 2) / denominator
        };
        i64::try_from(rounded).ok().map(Self)
    }

    /// Splits the amount across weights without losing or inventing a paisa.
    /// Largest-remainder method; ties by weight index. The parts always sum
    /// exactly to `self`.
    pub fn allocate(self, weights: &[u64]) -> Result<Vec<Self>, DomainError> {
        if weights.is_empty() {
            return Err(DomainError::validation(
                "cannot allocate across zero weights",
            ));
        }
        let total_weight: u128 = weights.iter().map(|w| u128::from(*w)).sum();
        if total_weight == 0 {
            return Err(DomainError::validation("allocation weights sum to zero"));
        }
        let sign: i128 = if self.0 < 0 { -1 } else { 1 };
        let amount = i128::from(self.0).abs();
        let total_weight = i128::try_from(total_weight).map_err(|_| DomainError::Overflow)?;

        let mut shares: Vec<i128> = Vec::with_capacity(weights.len());
        let mut remainders: Vec<(i128, usize)> = Vec::with_capacity(weights.len());
        let mut allocated = 0i128;
        for (idx, weight) in weights.iter().enumerate() {
            let weight = i128::from(*weight);
            let exact = amount * weight;
            let share = exact / total_weight;
            shares.push(share);
            remainders.push((exact % total_weight, idx));
            allocated += share;
        }
        let mut leftover = amount - allocated;
        remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut i = 0;
        while leftover > 0 {
            let (_, idx) = remainders[i % remainders.len()];
            shares[idx] += 1;
            leftover -= 1;
            i += 1;
        }
        shares
            .into_iter()
            .map(|share| {
                i64::try_from(share * sign)
                    .map(Self)
                    .map_err(|_| DomainError::Overflow)
            })
            .collect()
    }

    pub fn checked_sum(amounts: impl IntoIterator<Item = Money>) -> Option<Self> {
        amounts
            .into_iter()
            .try_fold(Self::ZERO, |acc, amount| acc.checked_add(amount))
    }

    /// Parses user input such as `1234.50`, `₹1,23,456.78` or `-10`.
    pub fn parse(input: &str) -> Result<Self, DomainError> {
        let cleaned: String = input
            .trim()
            .chars()
            .filter(|c| !matches!(c, '₹' | ',' | ' ' | '_'))
            .collect();
        if cleaned.is_empty() {
            return Err(DomainError::validation("empty amount"));
        }
        let (sign, digits) = match cleaned.strip_prefix('-') {
            Some(rest) => (-1i64, rest),
            None => (1i64, cleaned.strip_prefix('+').unwrap_or(&cleaned)),
        };
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return Err(DomainError::validation(format!("invalid amount: {input}")));
        }
        let mut parts = digits.split('.');
        let whole = parts.next().unwrap_or("");
        let fraction = parts.next().unwrap_or("");
        if parts.next().is_some() || fraction.len() > 2 {
            return Err(DomainError::validation(format!("invalid amount: {input}")));
        }
        let whole: i64 = if whole.is_empty() {
            0
        } else {
            whole
                .parse()
                .map_err(|_| DomainError::validation(format!("amount out of range: {input}")))?
        };
        let mut paise = whole.checked_mul(100).ok_or(DomainError::Overflow)?;
        if !fraction.is_empty() {
            let frac: i64 = fraction
                .parse()
                .map_err(|_| DomainError::validation("invalid fraction"))?;
            let frac = if fraction.len() == 1 { frac * 10 } else { frac };
            paise = paise.checked_add(frac).ok_or(DomainError::Overflow)?;
        }
        paise
            .checked_mul(sign)
            .map(Self)
            .ok_or(DomainError::Overflow)
    }

    /// Formats with Indian digit grouping: ₹12,34,567.89
    pub fn format_inr(self) -> String {
        let negative = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let rupees = abs / 100;
        let paise = abs % 100;
        let digits = rupees.to_string();
        let mut grouped = String::new();
        if digits.len() <= 3 {
            grouped.push_str(&digits);
        } else {
            let split = digits.len() - 3;
            let (head, tail) = digits.split_at(split);
            let mut groups: Vec<&str> = Vec::new();
            let mut rest = head;
            while rest.len() > 2 {
                let cut = rest.len() - 2;
                groups.push(&rest[cut..]);
                rest = &rest[..cut];
            }
            groups.push(rest);
            groups.reverse();
            grouped.push_str(&groups.join(","));
            grouped.push(',');
            grouped.push_str(tail);
        }
        format!(
            "{}₹{}.{:02}",
            if negative { "-" } else { "" },
            grouped,
            paise
        )
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_inr())
    }
}

impl FromStr for Money {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// A rate in basis points: 10_000 bp = 100%, 1 bp = 0.01%.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct BasisPoints(i32);

impl BasisPoints {
    pub const ZERO: Self = Self(0);
    pub const HUNDRED_PERCENT: Self = Self(10_000);

    pub const fn new(bp: i32) -> Self {
        Self(bp)
    }

    pub const fn get(self) -> i32 {
        self.0
    }

    pub fn apply(self, amount: Money) -> Option<Money> {
        amount.percent(self)
    }

    /// Parses a percentage such as `18`, `18.5` or `0.25%` into basis points.
    pub fn parse_percent(input: &str) -> Result<Self, DomainError> {
        let cleaned = input.trim().trim_end_matches('%').trim();
        let value = Money::parse(cleaned)?;
        i32::try_from(value.minor())
            .map(Self)
            .map_err(|_| DomainError::validation("percentage out of range"))
    }

    pub fn as_percent_string(self) -> String {
        let whole = self.0 / 100;
        let frac = (self.0 % 100).abs();
        if frac == 0 {
            format!("{whole}%")
        } else if frac % 10 == 0 {
            format!("{whole}.{}%", frac / 10)
        } else {
            format!("{whole}.{frac:02}%")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_roundtrip() {
        assert_eq!(Money::parse("1234.50").unwrap(), Money::from_minor(123_450));
        assert_eq!(
            Money::parse("₹1,23,456.78").unwrap(),
            Money::from_minor(12_345_678)
        );
        assert_eq!(Money::parse("-10").unwrap(), Money::from_minor(-1_000));
        assert_eq!(Money::parse(".5").unwrap(), Money::from_minor(50));
        assert!(Money::parse("1.234").is_err());
        assert!(Money::parse("abc").is_err());
        assert_eq!(Money::from_minor(12_345_678).format_inr(), "₹1,23,456.78");
        assert_eq!(Money::from_minor(-5).format_inr(), "-₹0.05");
        assert_eq!(
            Money::from_minor(10_000_000_000).format_inr(),
            "₹10,00,00,000.00"
        );
        assert_eq!(Money::from_minor(0).format_inr(), "₹0.00");
    }

    #[test]
    fn percentage_rounds_half_away_from_zero() {
        assert_eq!(
            Money::from_minor(1001)
                .percent(BasisPoints::new(5000))
                .unwrap(),
            Money::from_minor(501)
        );
        assert_eq!(
            Money::from_minor(-1001)
                .percent(BasisPoints::new(5000))
                .unwrap(),
            Money::from_minor(-501)
        );
        assert_eq!(
            Money::from_minor(10_000)
                .percent(BasisPoints::new(1800))
                .unwrap(),
            Money::from_minor(1_800)
        );
    }

    #[test]
    fn allocation_is_exact() {
        let parts = Money::from_minor(100).allocate(&[1, 1, 1]).unwrap();
        assert_eq!(
            parts,
            vec![
                Money::from_minor(34),
                Money::from_minor(33),
                Money::from_minor(33)
            ]
        );
        assert_eq!(Money::checked_sum(parts), Some(Money::from_minor(100)));

        let parts = Money::from_minor(10_000).allocate(&[50, 30, 20]).unwrap();
        assert_eq!(
            parts,
            vec![
                Money::from_minor(5000),
                Money::from_minor(3000),
                Money::from_minor(2000)
            ]
        );
        assert!(Money::from_minor(5).allocate(&[]).is_err());
        assert!(Money::from_minor(5).allocate(&[0, 0]).is_err());
    }

    #[test]
    fn negative_allocation_is_exact() {
        let parts = Money::from_minor(-101).allocate(&[2, 3, 5]).unwrap();
        assert_eq!(Money::checked_sum(parts), Some(Money::from_minor(-101)));
    }

    #[test]
    fn percentage_helpers() {
        assert_eq!(
            BasisPoints::parse_percent("18").unwrap(),
            BasisPoints::new(1800)
        );
        assert_eq!(
            BasisPoints::parse_percent("18.5%").unwrap(),
            BasisPoints::new(1850)
        );
        assert_eq!(
            BasisPoints::parse_percent("0.25").unwrap(),
            BasisPoints::new(25)
        );
        assert_eq!(BasisPoints::new(1850).as_percent_string(), "18.5%");
        assert_eq!(BasisPoints::new(1800).as_percent_string(), "18%");
        assert_eq!(BasisPoints::new(25).as_percent_string(), "0.25%");
    }

    #[test]
    fn overflow_is_reported() {
        assert_eq!(
            Money::from_minor(i64::MAX).checked_add(Money::from_minor(1)),
            None
        );
        assert_eq!(
            Money::from_minor(i64::MAX).percent(BasisPoints::new(20_000)),
            None
        );
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn add_then_sub_is_identity(a in i64::MIN/2..i64::MAX/2, b in i64::MIN/2..i64::MAX/2) {
            let a = Money::from_minor(a);
            let b = Money::from_minor(b);
            if let Some(sum) = a.checked_add(b) {
                prop_assert_eq!(sum.checked_sub(b), Some(a));
            }
        }

        #[test]
        fn allocation_preserves_total(total in -1_000_000_000i64..1_000_000_000, weights in prop::collection::vec(1u64..1000, 1..10)) {
            let parts = Money::from_minor(total).allocate(&weights).unwrap();
            prop_assert_eq!(Money::checked_sum(parts), Some(Money::from_minor(total)));
        }

        #[test]
        fn percent_never_exceeds_hundred_percent(amount in 0i64..1_000_000_000, bp in 0i32..=10_000) {
            let out = Money::from_minor(amount).percent(BasisPoints::new(bp)).unwrap();
            prop_assert!(out.minor() <= amount);
            prop_assert!(out.minor() >= 0);
        }

        #[test]
        fn format_then_parse_roundtrips(minor in -1_000_000_000i64..1_000_000_000) {
            let m = Money::from_minor(minor);
            prop_assert_eq!(Money::parse(&m.format_inr()).unwrap(), m);
        }
    }
}

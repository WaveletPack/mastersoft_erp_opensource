//! Payroll computation: prorated earnings, statutory deductions (PF, ESI,
//! professional tax, TDS) and net pay. Pure integer money arithmetic.

use serde::{Deserialize, Serialize};

use crate::{BasisPoints, DomainError, Money};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalaryComponent {
    pub name: String,
    pub amount: Money,
}

impl SalaryComponent {
    pub fn new(name: impl Into<String>, amount: Money) -> Self {
        Self {
            name: name.into(),
            amount,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalaryStructure {
    pub earnings: Vec<SalaryComponent>,
    pub deductions: Vec<SalaryComponent>,
}

/// A progressive annual tax slab. `up_to = None` is the final, unbounded
/// slab. Slabs are sorted by `up_to` internally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxSlab {
    pub up_to: Option<Money>,
    pub rate: BasisPoints,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatutoryConfig {
    pub pf_rate: BasisPoints,
    pub pf_wage_cap: Money,
    pub esi_rate: BasisPoints,
    /// ESI applies only when monthly gross is at or below this amount.
    pub esi_gross_limit: Money,
    pub professional_tax: Money,
    pub standard_deduction: Money,
    /// Annual progressive slabs for TDS.
    pub tds_slabs: Vec<TaxSlab>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deduction {
    pub name: String,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payslip {
    pub gross: Money,
    pub earnings: Vec<SalaryComponent>,
    pub deductions: Vec<Deduction>,
    pub total_deductions: Money,
    pub net: Money,
    pub paid_days: u32,
    pub month_days: u32,
}

fn add(a: Money, b: Money) -> Result<Money, DomainError> {
    a.checked_add(b).ok_or(DomainError::Overflow)
}

/// Prorates an amount: `amount * part / whole`, rounded half away from zero.
pub fn prorate(amount: Money, part: u32, whole: u32) -> Result<Money, DomainError> {
    if whole == 0 {
        return Err(DomainError::validation("whole days must be positive"));
    }
    if part > whole {
        return Err(DomainError::validation("paid days exceed month days"));
    }
    let numerator = i128::from(amount.minor()) * i128::from(part);
    let denominator = i128::from(whole);
    let rounded = if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    };
    i64::try_from(rounded)
        .map(Money::from_minor)
        .map_err(|_| DomainError::Overflow)
}

/// Progressive annual tax, rounding each slab to the nearest paisa.
pub fn annual_tax(taxable: Money, slabs: &[TaxSlab]) -> Result<Money, DomainError> {
    if taxable.is_negative() {
        return Err(DomainError::validation("taxable income cannot be negative"));
    }
    let mut ordered: Vec<&TaxSlab> = slabs.iter().collect();
    ordered.sort_by_key(|s| s.up_to.map(|m| m.minor()).unwrap_or(i64::MAX));
    let mut total = Money::ZERO;
    let mut lower = Money::ZERO;
    for slab in ordered {
        if taxable <= lower {
            break;
        }
        let upper = slab.up_to.unwrap_or(taxable);
        if upper <= lower {
            return Err(DomainError::validation(
                "tax slabs overlap or are out of order",
            ));
        }
        let slice_top = upper.min(taxable);
        let slice = slice_top.checked_sub(lower).ok_or(DomainError::Overflow)?;
        let tax = slice.percent(slab.rate).ok_or(DomainError::Overflow)?;
        total = add(total, tax)?;
        lower = upper;
    }
    Ok(total)
}

fn is_basic(name: &str) -> bool {
    name.to_ascii_lowercase().contains("basic")
}

/// Runs payroll for one employee for a month.
pub fn compute_payroll(
    structure: &SalaryStructure,
    config: &StatutoryConfig,
    paid_days: u32,
    month_days: u32,
) -> Result<Payslip, DomainError> {
    if month_days == 0 || month_days > 31 {
        return Err(DomainError::validation("month days must be 1..=31"));
    }
    if paid_days > month_days {
        return Err(DomainError::validation("paid days exceed month days"));
    }

    let mut gross = Money::ZERO;
    let mut basic = Money::ZERO;
    let mut earnings = Vec::new();
    for component in &structure.earnings {
        if component.amount.is_negative() {
            return Err(DomainError::validation("earnings cannot be negative"));
        }
        let amount = prorate(component.amount, paid_days, month_days)?;
        gross = add(gross, amount)?;
        if is_basic(&component.name) {
            basic = add(basic, amount)?;
        }
        earnings.push(SalaryComponent {
            name: component.name.clone(),
            amount,
        });
    }

    let mut deductions = Vec::new();
    let mut total_deductions = Money::ZERO;

    let pf_wage = basic.min(config.pf_wage_cap);
    let pf = pf_wage
        .percent(config.pf_rate)
        .ok_or(DomainError::Overflow)?;
    deductions.push(Deduction {
        name: "Provident Fund".into(),
        amount: pf,
    });
    total_deductions = add(total_deductions, pf)?;

    let esi = if gross <= config.esi_gross_limit && gross.is_positive() {
        gross
            .percent(config.esi_rate)
            .ok_or(DomainError::Overflow)?
    } else {
        Money::ZERO
    };
    if esi.is_positive() {
        deductions.push(Deduction {
            name: "ESI".into(),
            amount: esi,
        });
        total_deductions = add(total_deductions, esi)?;
    }

    if gross.is_positive() && config.professional_tax.is_positive() {
        deductions.push(Deduction {
            name: "Professional Tax".into(),
            amount: config.professional_tax,
        });
        total_deductions = add(total_deductions, config.professional_tax)?;
    }

    // Project the monthly gross to an annual figure for TDS.
    let annual_gross = gross.checked_mul_qty(12).ok_or(DomainError::Overflow)?;
    let annual_taxable = annual_gross
        .checked_sub(config.standard_deduction)
        .unwrap_or(Money::ZERO)
        .max(Money::ZERO);
    let annual = annual_tax(annual_taxable, &config.tds_slabs)?;
    let monthly_tds = Money::from_minor(annual.minor().div_euclid(12));
    if monthly_tds.is_positive() {
        deductions.push(Deduction {
            name: "TDS".into(),
            amount: monthly_tds,
        });
        total_deductions = add(total_deductions, monthly_tds)?;
    }

    for component in &structure.deductions {
        if component.amount.is_negative() {
            return Err(DomainError::validation("deductions cannot be negative"));
        }
        deductions.push(Deduction {
            name: component.name.clone(),
            amount: component.amount,
        });
        total_deductions = add(total_deductions, component.amount)?;
    }

    let net = gross
        .checked_sub(total_deductions)
        .ok_or(DomainError::Overflow)?;
    if net.is_negative() {
        return Err(DomainError::validation(
            "deductions exceed gross pay; check the salary structure",
        ));
    }
    Ok(Payslip {
        gross,
        earnings,
        deductions,
        total_deductions,
        net,
        paid_days,
        month_days,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> StatutoryConfig {
        StatutoryConfig {
            pf_rate: BasisPoints::new(1_200),
            pf_wage_cap: Money::from_minor(1_500_000),
            esi_rate: BasisPoints::new(75),
            esi_gross_limit: Money::from_minor(2_100_000),
            professional_tax: Money::from_minor(20_000),
            standard_deduction: Money::from_minor(5_000_000),
            tds_slabs: vec![
                TaxSlab {
                    up_to: Some(Money::from_minor(30_000_000)),
                    rate: BasisPoints::ZERO,
                },
                TaxSlab {
                    up_to: Some(Money::from_minor(60_000_000)),
                    rate: BasisPoints::new(500),
                },
                TaxSlab {
                    up_to: Some(Money::from_minor(90_000_000)),
                    rate: BasisPoints::new(1_000),
                },
                TaxSlab {
                    up_to: None,
                    rate: BasisPoints::new(2_000),
                },
            ],
        }
    }

    fn structure() -> SalaryStructure {
        SalaryStructure {
            earnings: vec![
                SalaryComponent::new("Basic", Money::from_minor(2_000_000)),
                SalaryComponent::new("HRA", Money::from_minor(800_000)),
                SalaryComponent::new("Special Allowance", Money::from_minor(2_200_000)),
            ],
            deductions: vec![SalaryComponent::new("Canteen", Money::from_minor(50_000))],
        }
    }

    #[test]
    fn proration_rounds() {
        assert_eq!(
            prorate(Money::from_minor(100), 1, 3).unwrap(),
            Money::from_minor(33)
        );
        assert_eq!(
            prorate(Money::from_minor(100), 2, 3).unwrap(),
            Money::from_minor(67)
        );
        assert!(prorate(Money::ZERO, 4, 3).is_err());
        assert!(prorate(Money::ZERO, 1, 0).is_err());
    }

    #[test]
    fn progressive_tax() {
        let slabs = config().tds_slabs;
        // 500,000 taxable: 200,000 above 300,000 at 5% = 10,000
        assert_eq!(
            annual_tax(Money::from_minor(50_000_000), &slabs).unwrap(),
            Money::from_minor(1_000_000)
        );
        // 900,000: 3L free, 3L@5%=15k, 3L@10%=30k = 45k
        assert_eq!(
            annual_tax(Money::from_minor(90_000_000), &slabs).unwrap(),
            Money::from_minor(4_500_000)
        );
        assert!(annual_tax(Money::from_minor(-1), &slabs).is_err());
    }

    #[test]
    fn payroll_deductions() {
        let slip = compute_payroll(&structure(), &config(), 30, 30).unwrap();
        assert_eq!(slip.gross, Money::from_minor(5_000_000));
        // PF 12% of the capped wage base 15,000 = 1,800
        assert!(
            slip.deductions
                .iter()
                .any(|d| d.name == "Provident Fund" && d.amount == Money::from_minor(180_000))
        );
        // ESI does not apply above limit
        assert!(!slip.deductions.iter().any(|d| d.name == "ESI"));
        // Annual gross 600,000 - 50,000 std deduction = 550,000; tax = 250,000*5% = 12,500 -> /12 = 1,041.66 -> 1,041
        let tds = slip.deductions.iter().find(|d| d.name == "TDS").unwrap();
        assert_eq!(tds.amount, Money::from_minor(104_166));
        assert_eq!(
            slip.net,
            Money::from_minor(5_000_000 - 180_000 - 20_000 - 104_166 - 50_000)
        );
    }

    #[test]
    fn esi_applies_below_limit() {
        let structure = SalaryStructure {
            earnings: vec![SalaryComponent::new("Basic", Money::from_minor(1_500_000))],
            deductions: vec![],
        };
        let slip = compute_payroll(&structure, &config(), 30, 30).unwrap();
        assert!(
            slip.deductions
                .iter()
                .any(|d| d.name == "ESI" && d.amount == Money::from_minor(11_250))
        );
    }

    #[test]
    fn prorated_month() {
        let slip = compute_payroll(&structure(), &config(), 15, 30).unwrap();
        assert_eq!(slip.gross, Money::from_minor(2_500_000));
        assert_eq!(slip.paid_days, 15);
    }

    #[test]
    fn rejects_impossible_input() {
        assert!(compute_payroll(&structure(), &config(), 31, 30).is_err());
        assert!(compute_payroll(&structure(), &config(), 1, 32).is_err());
        let broken = SalaryStructure {
            earnings: vec![SalaryComponent::new("Basic", Money::from_minor(1_000))],
            deductions: vec![SalaryComponent::new("Loan", Money::from_minor(2_000))],
        };
        assert!(compute_payroll(&broken, &config(), 30, 30).is_err());
    }
}

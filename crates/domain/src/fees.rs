//! Fee computation, installment scheduling, payment allocation and simple
//! double-entry accounting. All arithmetic is checked integer money.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{BasisPoints, DomainError, Money};

/// One billable line in a fee structure, optionally taxed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeComponent {
    pub name: String,
    pub amount: Money,
    #[serde(default)]
    pub tax_rate: BasisPoints,
}

impl FeeComponent {
    pub fn new(name: impl Into<String>, amount: Money) -> Self {
        Self {
            name: name.into(),
            amount,
            tax_rate: BasisPoints::ZERO,
        }
    }

    pub fn taxed(mut self, rate: BasisPoints) -> Self {
        self.tax_rate = rate;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeStructure {
    pub name: String,
    pub components: Vec<FeeComponent>,
}

/// A concession or scholarship. Scope `Some(component)` targets one line,
/// `None` applies to every line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concession {
    pub name: String,
    pub kind: ConcessionKind,
    pub scope: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConcessionKind {
    Percent(BasisPoints),
    Fixed(Money),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoiceLine {
    pub name: String,
    pub base: Money,
    pub concession: Money,
    pub taxable: Money,
    pub tax: Money,
    pub total: Money,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invoice {
    pub lines: Vec<InvoiceLine>,
    pub base_total: Money,
    pub concession_total: Money,
    pub tax_total: Money,
    pub total: Money,
}

fn add(a: Money, b: Money) -> Result<Money, DomainError> {
    a.checked_add(b).ok_or(DomainError::Overflow)
}

/// Builds an invoice from a structure, applying concessions in order before
/// tax. A fixed concession never takes a line below zero.
pub fn build_invoice(
    structure: &FeeStructure,
    concessions: &[Concession],
) -> Result<Invoice, DomainError> {
    if structure.components.is_empty() {
        return Err(DomainError::validation("fee structure has no components"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for component in &structure.components {
        if component.name.trim().is_empty() {
            return Err(DomainError::validation("fee component name is required"));
        }
        if component.amount.is_negative() {
            return Err(DomainError::validation(format!(
                "fee component {} cannot be negative",
                component.name
            )));
        }
        if !seen.insert(component.name.as_str()) {
            return Err(DomainError::validation(format!(
                "duplicate fee component {}",
                component.name
            )));
        }
    }
    for concession in concessions {
        if let Some(scope) = &concession.scope
            && !structure.components.iter().any(|c| &c.name == scope)
        {
            return Err(DomainError::validation(format!(
                "concession {} targets unknown component {scope}",
                concession.name
            )));
        }
    }

    let mut invoice = Invoice::default();
    for component in &structure.components {
        let mut concession_amount = Money::ZERO;
        for concession in concessions {
            let applies = concession
                .scope
                .as_deref()
                .is_none_or(|scope| scope == component.name);
            if !applies {
                continue;
            }
            let amount = match concession.kind {
                ConcessionKind::Percent(rate) => component
                    .amount
                    .percent(rate)
                    .ok_or(DomainError::Overflow)?,
                ConcessionKind::Fixed(fixed) => fixed,
            };
            concession_amount = add(
                concession_amount,
                amount.min(Money::from_minor(
                    component
                        .amount
                        .checked_sub(concession_amount)
                        .ok_or(DomainError::Overflow)?
                        .minor()
                        .max(0),
                )),
            )?;
        }
        let taxable = component
            .amount
            .checked_sub(concession_amount)
            .ok_or(DomainError::Overflow)?
            .max(Money::ZERO);
        let tax = taxable
            .percent(component.tax_rate)
            .ok_or(DomainError::Overflow)?;
        let total = add(taxable, tax)?;
        invoice.base_total = add(invoice.base_total, component.amount)?;
        invoice.concession_total = add(invoice.concession_total, concession_amount)?;
        invoice.tax_total = add(invoice.tax_total, tax)?;
        invoice.total = add(invoice.total, total)?;
        invoice.lines.push(InvoiceLine {
            name: component.name.clone(),
            base: component.amount,
            concession: concession_amount,
            taxable,
            tax,
            total,
        });
    }
    Ok(invoice)
}

/// One installment in a payment plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallmentSpec {
    pub label: String,
    pub due_date: NaiveDate,
    /// Relative weight; amounts are allocated exactly by these weights.
    pub weight: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledInstallment {
    pub label: String,
    pub due_date: NaiveDate,
    pub amount: Money,
}

/// Splits a total across installment specs, preserving every paisa.
pub fn schedule_installments(
    total: Money,
    specs: &[InstallmentSpec],
) -> Result<Vec<ScheduledInstallment>, DomainError> {
    if specs.is_empty() {
        return Err(DomainError::validation(
            "at least one installment is required",
        ));
    }
    if total.is_negative() {
        return Err(DomainError::validation("cannot schedule a negative total"));
    }
    let weights: Vec<u64> = specs.iter().map(|s| s.weight).collect();
    let amounts = total.allocate(&weights)?;
    Ok(specs
        .iter()
        .zip(amounts)
        .map(|(spec, amount)| ScheduledInstallment {
            label: spec.label.clone(),
            due_date: spec.due_date,
            amount,
        })
        .collect())
}

/// Late-fee rule: `grace_days` after the due date are free, then
/// `per_day`, capped at `max`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FineRule {
    pub grace_days: u32,
    pub per_day: Money,
    pub max: Option<Money>,
}

/// Computes the fine as of a date. Never negative.
pub fn late_fine(due: NaiveDate, as_of: NaiveDate, rule: &FineRule) -> Money {
    let overdue = (as_of - due).num_days().max(0) as u64;
    let chargeable = overdue.saturating_sub(u64::from(rule.grace_days));
    if chargeable == 0 || rule.per_day.minor() <= 0 {
        return Money::ZERO;
    }
    let days = i64::try_from(chargeable).unwrap_or(i64::MAX);
    let raw = rule
        .per_day
        .checked_mul_qty(u32::try_from(days).unwrap_or(u32::MAX))
        .unwrap_or_else(|| {
            // Saturate rather than wrap.
            Money::from_minor(if rule.per_day.is_positive() {
                i64::MAX
            } else {
                i64::MIN
            })
        });
    match rule.max {
        Some(max) if raw > max => max,
        _ => raw,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueItem {
    pub id: String,
    pub due_date: NaiveDate,
    pub amount: Money,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentAllocation {
    pub applied: Vec<(String, Money)>,
    pub unapplied: Money,
}

/// Applies a payment to dues oldest-first. Any excess is returned as
/// `unapplied` rather than forced onto a due.
pub fn allocate_payment(
    dues: &[DueItem],
    payment: Money,
) -> Result<PaymentAllocation, DomainError> {
    if payment.is_negative() {
        return Err(DomainError::validation("payment cannot be negative"));
    }
    let mut remaining = payment;
    let mut sorted: Vec<&DueItem> = dues.iter().filter(|d| d.amount.is_positive()).collect();
    sorted.sort_by(|a, b| a.due_date.cmp(&b.due_date).then(a.id.cmp(&b.id)));
    let mut applied = Vec::new();
    for due in sorted {
        if remaining.is_zero() {
            break;
        }
        let amount = if remaining >= due.amount {
            due.amount
        } else {
            remaining
        };
        remaining = remaining.checked_sub(amount).ok_or(DomainError::Overflow)?;
        applied.push((due.id.clone(), amount));
    }
    Ok(PaymentAllocation {
        applied,
        unapplied: remaining,
    })
}

/// One side of a double-entry journal line. Exactly one of debit/credit is
/// non-zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLine {
    pub account: String,
    pub debit: Money,
    pub credit: Money,
}

impl JournalLine {
    pub fn debit(account: impl Into<String>, amount: Money) -> Self {
        Self {
            account: account.into(),
            debit: amount,
            credit: Money::ZERO,
        }
    }

    pub fn credit(account: impl Into<String>, amount: Money) -> Self {
        Self {
            account: account.into(),
            debit: Money::ZERO,
            credit: amount,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub narration: String,
    pub lines: Vec<JournalLine>,
}

/// Validates that a journal entry is a well-formed, balanced transaction.
pub fn validate_journal(entry: &JournalEntry) -> Result<(), DomainError> {
    if entry.lines.len() < 2 {
        return Err(DomainError::validation(
            "journal entry needs at least two lines",
        ));
    }
    let mut debits = Money::ZERO;
    let mut credits = Money::ZERO;
    for line in &entry.lines {
        if line.account.trim().is_empty() {
            return Err(DomainError::validation("journal line account is required"));
        }
        if line.debit.is_negative() || line.credit.is_negative() {
            return Err(DomainError::validation(
                "journal amounts cannot be negative",
            ));
        }
        if line.debit.is_positive() == line.credit.is_positive() {
            return Err(DomainError::validation(format!(
                "line for {} must have exactly one of debit or credit",
                line.account
            )));
        }
        debits = debits
            .checked_add(line.debit)
            .ok_or(DomainError::Overflow)?;
        credits = credits
            .checked_add(line.credit)
            .ok_or(DomainError::Overflow)?;
    }
    if debits != credits {
        return Err(DomainError::validation(format!(
            "journal is unbalanced: debits {debits} vs credits {credits}"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountBalance {
    pub debit: Money,
    pub credit: Money,
}

impl AccountBalance {
    pub fn net(self) -> Money {
        // A debit balance is positive, a credit balance negative.
        if self.debit >= self.credit {
            Money::from_minor(self.debit.minor() - self.credit.minor())
        } else {
            Money::from_minor(-(self.credit.minor() - self.debit.minor()))
        }
    }
}

/// Aggregates balanced entries into account balances (a trial balance).
pub fn trial_balance(
    entries: &[JournalEntry],
) -> Result<BTreeMap<String, AccountBalance>, DomainError> {
    let mut balances: BTreeMap<String, AccountBalance> = BTreeMap::new();
    for entry in entries {
        validate_journal(entry)?;
        for line in &entry.lines {
            let balance = balances.entry(line.account.clone()).or_default();
            balance.debit = balance
                .debit
                .checked_add(line.debit)
                .ok_or(DomainError::Overflow)?;
            balance.credit = balance
                .credit
                .checked_add(line.credit)
                .ok_or(DomainError::Overflow)?;
        }
    }
    Ok(balances)
}

/// True when the trial balance's debits and credits are equal.
pub fn trial_balance_is_balanced(balances: &BTreeMap<String, AccountBalance>) -> bool {
    let mut debit = Money::ZERO;
    let mut credit = Money::ZERO;
    for b in balances.values() {
        debit = debit
            .checked_add(b.debit)
            .unwrap_or(Money::from_minor(i64::MAX));
        credit = credit
            .checked_add(b.credit)
            .unwrap_or(Money::from_minor(i64::MAX));
    }
    debit == credit
}

#[cfg(test)]
#[allow(clippy::inconsistent_digit_grouping)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn structure() -> FeeStructure {
        FeeStructure {
            name: "B.Tech CSE Year 1".into(),
            components: vec![
                FeeComponent::new("Tuition", Money::from_minor(100_000_00)),
                FeeComponent::new("Lab", Money::from_minor(20_000_00))
                    .taxed(BasisPoints::new(1800)),
            ],
        }
    }

    #[test]
    fn invoice_applies_concession_before_tax() {
        let concessions = vec![Concession {
            name: "Merit 10%".into(),
            kind: ConcessionKind::Percent(BasisPoints::new(1000)),
            scope: None,
        }];
        let invoice = build_invoice(&structure(), &concessions).unwrap();
        assert_eq!(invoice.base_total, Money::from_minor(120_000_00));
        assert_eq!(invoice.concession_total, Money::from_minor(12_000_00));
        // Lab taxable is 18,000; tax 18% = 3,240.
        assert_eq!(invoice.tax_total, Money::from_minor(3_240_00));
        assert_eq!(invoice.total, Money::from_minor(111_240_00));
    }

    #[test]
    fn fixed_concession_never_goes_below_zero() {
        let concessions = vec![Concession {
            name: "Full waiver".into(),
            kind: ConcessionKind::Fixed(Money::from_minor(999_999_99)),
            scope: Some("Lab".into()),
        }];
        let invoice = build_invoice(&structure(), &concessions).unwrap();
        assert_eq!(invoice.lines[1].taxable, Money::ZERO);
        assert_eq!(invoice.lines[1].total, Money::ZERO);
    }

    #[test]
    fn rejects_unknown_concession_scope() {
        let concessions = vec![Concession {
            name: "Bad".into(),
            kind: ConcessionKind::Percent(BasisPoints::new(100)),
            scope: Some("Nope".into()),
        }];
        assert!(build_invoice(&structure(), &concessions).is_err());
    }

    #[test]
    fn installments_preserve_total() {
        let specs = vec![
            InstallmentSpec {
                label: "Term 1".into(),
                due_date: date(2026, 7, 1),
                weight: 40,
            },
            InstallmentSpec {
                label: "Term 2".into(),
                due_date: date(2026, 11, 1),
                weight: 30,
            },
            InstallmentSpec {
                label: "Term 3".into(),
                due_date: date(2027, 2, 1),
                weight: 30,
            },
        ];
        let plan = schedule_installments(Money::from_minor(100_001), &specs).unwrap();
        assert_eq!(
            Money::checked_sum(plan.iter().map(|p| p.amount)),
            Some(Money::from_minor(100_001))
        );
        assert_eq!(plan[0].amount, Money::from_minor(40_001));
        assert!(schedule_installments(Money::ZERO, &[]).is_err());
    }

    #[test]
    fn fines_respect_grace_and_cap() {
        let rule = FineRule {
            grace_days: 5,
            per_day: Money::from_minor(100_00),
            max: Some(Money::from_minor(1_000_00)),
        };
        assert_eq!(
            late_fine(date(2026, 1, 1), date(2026, 1, 3), &rule),
            Money::ZERO
        );
        assert_eq!(
            late_fine(date(2026, 1, 1), date(2026, 1, 6), &rule),
            Money::ZERO
        );
        assert_eq!(
            late_fine(date(2026, 1, 1), date(2026, 1, 8), &rule),
            Money::from_minor(200_00)
        );
        assert_eq!(
            late_fine(date(2026, 1, 1), date(2027, 1, 8), &rule),
            Money::from_minor(1_000_00)
        );
    }

    #[test]
    fn payments_apply_oldest_first() {
        let dues = vec![
            DueItem {
                id: "b".into(),
                due_date: date(2026, 2, 1),
                amount: Money::from_minor(500),
            },
            DueItem {
                id: "a".into(),
                due_date: date(2026, 1, 1),
                amount: Money::from_minor(700),
            },
        ];
        let allocation = allocate_payment(&dues, Money::from_minor(900)).unwrap();
        assert_eq!(
            allocation.applied,
            vec![
                ("a".into(), Money::from_minor(700)),
                ("b".into(), Money::from_minor(200))
            ]
        );
        assert_eq!(allocation.unapplied, Money::ZERO);

        let over = allocate_payment(&dues, Money::from_minor(2_000)).unwrap();
        assert_eq!(over.unapplied, Money::from_minor(800));
        assert!(allocate_payment(&dues, Money::from_minor(-1)).is_err());
    }

    fn entry() -> JournalEntry {
        JournalEntry {
            narration: "Fee received".into(),
            lines: vec![
                JournalLine::debit("Cash", Money::from_minor(1_000)),
                JournalLine::credit("Fee Income", Money::from_minor(1_000)),
            ],
        }
    }

    #[test]
    fn journal_validation() {
        assert!(validate_journal(&entry()).is_ok());
        let mut bad = entry();
        bad.lines[1].credit = Money::from_minor(900);
        assert!(validate_journal(&bad).is_err());
        let mut both = entry();
        both.lines[0].credit = Money::from_minor(1);
        assert!(validate_journal(&both).is_err());
    }

    #[test]
    fn trial_balance_nets_accounts() {
        let mut second = entry();
        second.lines[0] = JournalLine::debit("Bank", Money::from_minor(400));
        second.lines[1] = JournalLine::credit("Fee Income", Money::from_minor(400));
        let balances = trial_balance(&[entry(), second]).unwrap();
        assert_eq!(balances["Fee Income"].credit, Money::from_minor(1_400));
        assert_eq!(balances["Cash"].net(), Money::from_minor(1_000));
        assert!(trial_balance_is_balanced(&balances));
    }
}

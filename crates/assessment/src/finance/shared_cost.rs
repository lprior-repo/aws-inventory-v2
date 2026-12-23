use crate::finance::bill::{BillCalculationStatus, BillKey, BillReconciliation, MAX_BILL_LINES};
use crate::finance::cur_attribution::{AttributedContribution, Attribution};
use crate::ownership::u01::{EvidenceDisposition, OrderedTagEvidence, TeamTagEvidence};
use crate::prices::p01::{Currency, Money, PriceError};
use inventory_core::inventory::{Tag, TagCoverage};
#[cfg(not(inventory_verus))]
use std::fmt::{self, Display, Formatter};

mod decision;
#[cfg(inventory_verus)]
mod proofs;
pub use decision::{
    OwnershipState, SHARED_OWNERSHIP_MARKER, SharedCostClass, UNKNOWN_OWNERSHIP_MARKER,
};

struct AssignmentIndexEntry<'assignment> {
    payer_account: &'assignment str,
    usage_account: Option<&'assignment str>,
    region: &'assignment str,
    service: &'assignment str,
    resource_id: &'assignment str,
    state: OwnershipState,
}

impl<'assignment> AssignmentIndexEntry<'assignment> {
    fn new(assignment: OwnershipAssignment<'assignment>) -> Self {
        Self {
            payer_account: assignment.payer_account,
            usage_account: assignment.usage_account,
            region: assignment.region,
            service: assignment.service,
            resource_id: assignment.resource_id,
            state: assignment.state,
        }
    }

    fn compare_scope(&self, other: &Self) -> std::cmp::Ordering {
        (
            self.payer_account,
            self.usage_account,
            self.region,
            self.service,
            self.resource_id,
        )
            .cmp(&(
                other.payer_account,
                other.usage_account,
                other.region,
                other.service,
                other.resource_id,
            ))
    }

    fn compare_bill_key(&self, key: BillKey<'_>) -> std::cmp::Ordering {
        (
            self.payer_account,
            self.usage_account,
            self.region,
            self.service,
            Some(self.resource_id),
        )
            .cmp(&(
                key.payer_account(),
                key.usage_account(),
                key.region(),
                key.service(),
                key.resource_id(),
            ))
    }
}

pub const MAX_OWNERSHIP_ASSIGNMENTS: usize = MAX_BILL_LINES;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassifiedCost {
    class: SharedCostClass,
    amount: Money,
}

impl ClassifiedCost {
    pub const fn class(self) -> SharedCostClass {
        self.class
    }

    pub const fn amount(self) -> Money {
        self.amount
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipAssignment<'a> {
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    service: &'a str,
    resource_id: &'a str,
    state: OwnershipState,
}

impl<'a> OwnershipAssignment<'a> {
    pub fn for_attributed_line(
        line: &AttributedContribution<'_, 'a, '_>,
        evidence: &TeamTagEvidence<'_>,
    ) -> Result<Self, SharedCostError> {
        let Attribution::Matched(validated_identity) = line.attribution() else {
            return Err(SharedCostError::OwnershipScopeMismatch);
        };
        let source = line.source_line();
        let resource_id = source
            .resource_id()
            .ok_or(SharedCostError::MissingResourceId)?;
        let evidence_resource = evidence.observation().resource();
        if evidence_resource != *validated_identity {
            return Err(SharedCostError::OwnershipScopeMismatch);
        }
        Ok(Self {
            payer_account: line.key().payer_account(),
            usage_account: line.key().usage_account(),
            region: line.key().region(),
            service: line.key().service(),
            resource_id,
            state: ownership_state(evidence),
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedCostTotals {
    currency: Currency,
    shared: Money,
    exclusive: Money,
    unallocated: Money,
    unknown: Money,
}

impl SharedCostTotals {
    pub const fn currency(self) -> Currency {
        self.currency
    }

    pub(crate) fn bucket_mut(&mut self, class: SharedCostClass) -> &mut Money {
        match class {
            SharedCostClass::Shared => &mut self.shared,
            SharedCostClass::Exclusive => &mut self.exclusive,
            SharedCostClass::Unallocated => &mut self.unallocated,
            SharedCostClass::Unknown => &mut self.unknown,
        }
    }

    pub const fn shared(self) -> Money {
        self.shared
    }

    pub const fn exclusive(self) -> Money {
        self.exclusive
    }

    pub const fn unallocated(self) -> Money {
        self.unallocated
    }

    pub const fn unknown(self) -> Money {
        self.unknown
    }

    pub fn total(self) -> Result<Money, PriceError> {
        self.shared
            .checked_add(self.exclusive)?
            .checked_add(self.unallocated)?
            .checked_add(self.unknown)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCostReport {
    ledger_status: BillCalculationStatus,
    currencies: Vec<SharedCostTotals>,
}

impl SharedCostReport {
    pub const fn ledger_status(&self) -> BillCalculationStatus {
        self.ledger_status
    }

    pub fn currencies(&self) -> &[SharedCostTotals] {
        &self.currencies
    }

    pub fn totals(&self, currency: Currency) -> Option<&SharedCostTotals> {
        self.currencies
            .binary_search_by(|totals| totals.currency.code().cmp(&currency.code()))
            .ok()
            .and_then(|index| self.currencies.get(index))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedCostError {
    EmptyLedger,
    TooManyLines,
    TooManyAssignments,
    MissingResourceId,
    OwnershipScopeMismatch,
    AllocationFailure,
    Amount(PriceError),
}

#[cfg(not(inventory_verus))]
impl From<PriceError> for SharedCostError {
    fn from(error: PriceError) -> Self {
        Self::Amount(error)
    }
}

#[cfg(not(inventory_verus))]
impl Display for SharedCostError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLedger => formatter.write_str("cannot classify an empty ledger"),
            Self::TooManyLines => formatter.write_str("ledger exceeds the shared-cost line bound"),
            Self::TooManyAssignments => {
                formatter.write_str("ownership assignments exceed the shared-cost assignment bound")
            }
            Self::MissingResourceId => formatter
                .write_str("ownership evidence refers to a line without a resource identifier"),
            Self::OwnershipScopeMismatch => {
                formatter.write_str("ownership evidence does not identify the CUR resource")
            }
            Self::AllocationFailure => {
                formatter.write_str("could not reserve space for shared-cost totals")
            }
            Self::Amount(error) => write!(formatter, "shared cost arithmetic failed: {error}"),
        }
    }
}

#[cfg(not(inventory_verus))]
impl std::error::Error for SharedCostError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Amount(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.class == decision::shared_cost_class_spec(state),
    result.amount.units() == amount.units(),
    result.amount.denomination() == amount.denomination(),
))]
#[cfg_attr(flux, flux::sig(fn(state: OwnershipState[@state], amount: Money) -> ClassifiedCost{v: v.class == decision::SharedCostClass[if state == 0 { 0 } else if state == 1 { 1 } else if state == 2 { 2 } else { 3 }] && v.amount.units() == amount.units() && v.amount.denomination() == amount.denomination()}))]
pub fn classify_cost(state: OwnershipState, amount: Money) -> ClassifiedCost {
    let input = decision::DecisionInput {
        ownership: state,
        amount: amount.scaled_units(),
    };
    let (class, units) = decision::classify_decision(input);
    ClassifiedCost {
        class,
        amount: Money::new(units, amount.currency()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn classify_shared(evidence: &TeamTagEvidence<'_>, amount: Money) -> ClassifiedCost {
    classify_cost(ownership_state(evidence), amount)
}

fn ownership_state(evidence: &TeamTagEvidence<'_>) -> OwnershipState {
    if !matches!(evidence.coverage(), TagCoverage::Complete) {
        return OwnershipState::Incomplete;
    }
    for entry in evidence.ordered_evidence() {
        match entry {
            OrderedTagEvidence::Claim {
                disposition, value, ..
            } => match disposition {
                EvidenceDisposition::Fresh => {
                    return decision::classify_owner_value(value, value.trim().is_empty());
                }
                EvidenceDisposition::Retained | EvidenceDisposition::Unknown => {
                    return OwnershipState::Incomplete;
                }
                EvidenceDisposition::Absent => {}
            },
            OrderedTagEvidence::Unknown { .. } => return OwnershipState::Incomplete,
            OrderedTagEvidence::TagObservation {
                coverage, state, ..
            } => {
                if !matches!(coverage, TagCoverage::Complete) {
                    return OwnershipState::Incomplete;
                }
                match state.disposition() {
                    EvidenceDisposition::Fresh => {
                        return state
                            .tag()
                            .map(Tag::value)
                            .map_or(OwnershipState::Incomplete, |value| {
                                decision::classify_owner_value(value, value.trim().is_empty())
                            });
                    }
                    EvidenceDisposition::Retained | EvidenceDisposition::Unknown => {
                        return OwnershipState::Incomplete;
                    }
                    EvidenceDisposition::Absent => {}
                }
            }
            OrderedTagEvidence::NotProvided { .. } | OrderedTagEvidence::Absent { .. } => {}
        }
    }
    OwnershipState::NoEvidence
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.ledger_status == ledger.status(),
))]
pub fn classify_bill<'bill, 'line>(
    ledger: &'bill BillReconciliation<'bill, 'line>,
    assignments: &[OwnershipAssignment<'line>],
) -> Result<SharedCostReport, SharedCostError> {
    if ledger.contributions().is_empty() {
        return Err(SharedCostError::EmptyLedger);
    }
    if ledger.contributions().len() > MAX_BILL_LINES {
        return Err(SharedCostError::TooManyLines);
    }
    let assignment_index = ownership_index(assignments)?;
    let mut currencies = Vec::new();
    currencies
        .try_reserve(ledger.contributions().len().min(8))
        .map_err(|_| SharedCostError::AllocationFailure)?;
    for contribution in ledger.contributions() {
        let key = contribution.key();
        let state = matching_state(key, &assignment_index);
        let class = decision::classify(state);
        let amount = contribution.amount();
        let slot = currency_slot(&currencies, amount.currency());
        match slot {
            Ok(index) => {
                let totals = currencies
                    .get_mut(index)
                    .ok_or(SharedCostError::AllocationFailure)?;
                add_to_total(totals, class, amount)?;
            }
            Err(index) => {
                currencies
                    .try_reserve(1)
                    .map_err(|_| SharedCostError::AllocationFailure)?;
                currencies.insert(index, empty_totals(amount.currency()));
                let totals = currencies
                    .get_mut(index)
                    .ok_or(SharedCostError::AllocationFailure)?;
                add_to_total(totals, class, amount)?;
            }
        }
    }
    for totals in &currencies {
        totals.total()?;
    }
    Ok(SharedCostReport {
        ledger_status: ledger.status(),
        currencies,
    })
}

fn ownership_index<'a>(
    assignments: &[OwnershipAssignment<'a>],
) -> Result<Vec<AssignmentIndexEntry<'a>>, SharedCostError> {
    if assignments.len() > MAX_OWNERSHIP_ASSIGNMENTS {
        return Err(SharedCostError::TooManyAssignments);
    }
    let mut index = Vec::new();
    index
        .try_reserve_exact(assignments.len())
        .map_err(|_| SharedCostError::AllocationFailure)?;
    index.extend(assignments.iter().copied().map(AssignmentIndexEntry::new));
    index.sort_unstable_by(AssignmentIndexEntry::compare_scope);
    index.dedup_by(|later, earlier| {
        if later.compare_scope(earlier).is_eq() {
            if later.state != earlier.state {
                later.state = OwnershipState::Incomplete;
                earlier.state = OwnershipState::Incomplete;
            }
            true
        } else {
            false
        }
    });
    Ok(index)
}

fn matching_state(key: BillKey<'_>, index: &[AssignmentIndexEntry<'_>]) -> OwnershipState {
    index
        .binary_search_by(|entry| entry.compare_bill_key(key))
        .ok()
        .and_then(|position| index.get(position))
        .map_or(OwnershipState::NoEvidence, |entry| entry.state)
}

fn currency_slot(currencies: &[SharedCostTotals], currency: Currency) -> Result<usize, usize> {
    currencies.binary_search_by(|totals| totals.currency.code().cmp(&currency.code()))
}

fn empty_totals(currency: Currency) -> SharedCostTotals {
    let zero = Money::new(0, currency);
    SharedCostTotals {
        currency,
        shared: zero,
        exclusive: zero,
        unallocated: zero,
        unknown: zero,
    }
}

fn add_to_total(
    totals: &mut SharedCostTotals,
    class: SharedCostClass,
    amount: Money,
) -> Result<(), SharedCostError> {
    let bucket = totals.bucket_mut(class);
    let summed = bucket
        .checked_add(amount)
        .map_err(SharedCostError::Amount)?;
    *bucket = summed;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        OwnershipState, SHARED_OWNERSHIP_MARKER, SharedCostClass, SharedCostTotals,
        UNKNOWN_OWNERSHIP_MARKER, add_to_total, classify_cost, currency_slot, empty_totals,
    };
    use crate::prices::p01::{Currency, Money};

    #[test]
    fn signed_amounts_stay_in_their_explicit_class() {
        let shared = classify_cost(
            OwnershipState::ExplicitShared,
            Money::new(-7, Currency::USD),
        );
        let exclusive = classify_cost(
            OwnershipState::SubstantiatedOwner,
            Money::new(10, Currency::USD),
        );
        let unallocated = classify_cost(OwnershipState::NoEvidence, Money::new(3, Currency::USD));
        let unknown = classify_cost(OwnershipState::Incomplete, Money::new(5, Currency::USD));

        assert_eq!(shared.class(), SharedCostClass::Shared);
        assert_eq!(shared.amount().scaled_units(), -7);
        assert_eq!(exclusive.class(), SharedCostClass::Exclusive);
        assert_eq!(exclusive.amount().scaled_units(), 10);
        assert_eq!(unallocated.class(), SharedCostClass::Unallocated);
        assert_eq!(unallocated.amount().scaled_units(), 3);
        assert_eq!(unknown.class(), SharedCostClass::Unknown);
        assert_eq!(unknown.amount().scaled_units(), 5);
        assert_eq!(SHARED_OWNERSHIP_MARKER, "shared");
        assert_eq!(UNKNOWN_OWNERSHIP_MARKER, "unknown");
        assert_eq!(Money::new(-7, Currency::USD).currency(), Currency::USD);
    }

    #[test]
    fn multi_currency_totals_stay_separated_with_signed_credits() -> Result<(), String> {
        let debug = |error: &dyn std::fmt::Debug| format!("{error:?}");
        let zero = |currency: Currency| Money::new(0, currency);
        let mut totals = SharedCostTotals {
            currency: Currency::USD,
            shared: zero(Currency::USD),
            exclusive: zero(Currency::USD),
            unallocated: zero(Currency::USD),
            unknown: zero(Currency::USD),
        };
        add_to_total(
            &mut totals,
            SharedCostClass::Shared,
            Money::new(60_000_000_000, Currency::USD),
        )
        .map_err(|error| debug(&error))?;
        add_to_total(
            &mut totals,
            SharedCostClass::Shared,
            Money::new(-10_000_000_000, Currency::USD),
        )
        .map_err(|error| debug(&error))?;
        let eur_totals = SharedCostTotals {
            currency: Currency::EUR,
            shared: Money::new(15_000_000_000, Currency::EUR),
            exclusive: zero(Currency::EUR),
            unallocated: zero(Currency::EUR),
            unknown: zero(Currency::EUR),
        };
        assert_eq!(totals.shared().scaled_units(), 50_000_000_000);
        assert_eq!(
            totals
                .total()
                .map_err(|error| debug(&error))?
                .scaled_units(),
            50_000_000_000
        );
        assert_eq!(totals.currency(), Currency::USD);
        assert_eq!(
            eur_totals
                .total()
                .map_err(|error| debug(&error))?
                .scaled_units(),
            15_000_000_000
        );
        assert_eq!(eur_totals.currency(), Currency::EUR);
        assert_ne!(totals, eur_totals);
        let below_zero = add_to_total(
            &mut totals,
            SharedCostClass::Exclusive,
            Money::new(-51_000_000_000, Currency::USD),
        );
        assert!(below_zero.is_ok());
        assert_eq!(
            totals
                .total()
                .map_err(|error| debug(&error))?
                .scaled_units(),
            -1_000_000_000
        );
        let mut per_currency = vec![empty_totals(Currency::EUR), empty_totals(Currency::USD)];
        let usd_slot =
            currency_slot(&per_currency, Currency::USD).map_err(|error| debug(&error))?;
        add_to_total(
            &mut per_currency[usd_slot],
            SharedCostClass::Unallocated,
            Money::new(3, Currency::USD),
        )
        .map_err(|error| debug(&error))?;
        assert_eq!(per_currency[usd_slot].unallocated().scaled_units(), 3);
        let cross_currency = add_to_total(
            &mut per_currency[usd_slot],
            SharedCostClass::Shared,
            Money::new(1, Currency::EUR),
        );
        assert!(cross_currency.is_err());
        Ok(())
    }
}

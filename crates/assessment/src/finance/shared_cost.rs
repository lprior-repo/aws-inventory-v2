use crate::finance::bill::{BillCalculationStatus, BillKey, BillReconciliation, MAX_BILL_LINES};
use crate::finance::cur_attribution::{AttributedContribution, Attribution};
use crate::ownership::u01::{
    EvidenceDisposition, OrderedTagEvidence, TeamTagEvidence, TeamTagEvidenceState,
};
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
    fn new(assignment: &OwnershipAssignment<'assignment>) -> Self {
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

    fn compare_bill_key(&self, key: &BillKey<'_>) -> std::cmp::Ordering {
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

record! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ClassifiedCost {
        class: SharedCostClass => const_take,
        amount: Money => const_take,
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

record! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SharedCostTotals {
        currency: Currency,
        shared: Money => const_take,
        exclusive: Money => const_take,
        unallocated: Money => const_take,
        unknown: Money => const_take,
    }
}

impl SharedCostTotals {
    #[must_use]
    pub const fn currency(self) -> Currency {
        self.currency
    }

    #[cfg(test)]
    pub(crate) fn bucket_mut(&mut self, class: SharedCostClass) -> &mut Money {
        match class {
            SharedCostClass::Shared => &mut self.shared,
            SharedCostClass::Exclusive => &mut self.exclusive,
            SharedCostClass::Unallocated => &mut self.unallocated,
            SharedCostClass::Unknown => &mut self.unknown,
        }
    }

    pub fn total(self) -> Result<Money, PriceError> {
        for amount in [self.shared, self.exclusive, self.unallocated, self.unknown] {
            if amount.currency() != self.currency {
                return Err(PriceError::CurrencyMismatch);
            }
        }
        crate::finance::account_allocation::exact_signed_sum(
            [self.shared, self.exclusive, self.unallocated, self.unknown]
                .into_iter()
                .map(Money::scaled_units),
        )
        .map(|units| Money::new(units, self.currency))
        .ok_or(PriceError::Overflow)
    }
}

record! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct SharedCostReport {
        ledger_status: BillCalculationStatus => const_value,
        currencies: Vec<SharedCostTotals> => borrow &[SharedCostTotals],
    }
}

impl SharedCostReport {
    #[must_use]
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
            Self::EmptyLedger
            | Self::TooManyLines
            | Self::TooManyAssignments
            | Self::MissingResourceId
            | Self::OwnershipScopeMismatch
            | Self::AllocationFailure => None,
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
#[must_use]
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

fn owner_value_state(value: &str) -> OwnershipState {
    decision::classify_owner_value(value, value.trim().is_empty())
}

fn ownership_state(evidence: &TeamTagEvidence<'_>) -> OwnershipState {
    if !matches!(evidence.coverage(), TagCoverage::Complete) {
        return OwnershipState::Incomplete;
    }
    for entry in evidence.ordered_evidence() {
        if let Some(state) = entry_state(entry) {
            return state;
        }
    }
    OwnershipState::NoEvidence
}

fn entry_state(entry: &OrderedTagEvidence<'_>) -> Option<OwnershipState> {
    match entry {
        OrderedTagEvidence::Claim {
            disposition, value, ..
        } => match disposition {
            EvidenceDisposition::Fresh => Some(owner_value_state(value)),
            EvidenceDisposition::Retained | EvidenceDisposition::Unknown => {
                Some(OwnershipState::Incomplete)
            }
            EvidenceDisposition::Absent => None,
        },
        OrderedTagEvidence::Unknown { .. } => Some(OwnershipState::Incomplete),
        OrderedTagEvidence::TagObservation {
            coverage, state, ..
        } => observation_state(*coverage, *state),
        OrderedTagEvidence::NotProvided { .. } | OrderedTagEvidence::Absent { .. } => None,
    }
}

fn observation_state(
    coverage: TagCoverage,
    state: TeamTagEvidenceState<'_>,
) -> Option<OwnershipState> {
    if !matches!(coverage, TagCoverage::Complete) {
        return Some(OwnershipState::Incomplete);
    }
    match state.disposition() {
        EvidenceDisposition::Fresh => Some(
            state
                .tag()
                .map(Tag::value)
                .map_or(OwnershipState::Incomplete, owner_value_state),
        ),
        EvidenceDisposition::Retained | EvidenceDisposition::Unknown => {
            Some(OwnershipState::Incomplete)
        }
        EvidenceDisposition::Absent => None,
    }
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
    let mut pending = Vec::new();
    pending
        .try_reserve(ledger.contributions().len().min(8))
        .map_err(|_| SharedCostError::AllocationFailure)?;
    for contribution in ledger.contributions() {
        let key = contribution.key();
        let state = matching_state(&key, &assignment_index);
        let class = decision::classify(state);
        let amount = contribution.amount();
        let index = match pending_slot(&pending, amount.currency()) {
            Ok(index) => index,
            Err(index) => {
                pending
                    .try_reserve(1)
                    .map_err(|_| SharedCostError::AllocationFailure)?;
                pending.insert(index, empty_pending(amount.currency()));
                index
            }
        };
        let totals = pending
            .get_mut(index)
            .ok_or(SharedCostError::AllocationFailure)?;
        push_pending(totals, class, amount)?;
    }
    let mut currencies = crate::try_vec_exact(pending.len(), SharedCostError::AllocationFailure)?;
    for totals in pending {
        let published = materialize_pending(totals)?;
        published.total()?;
        currencies.push(published);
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
    let mut index = crate::try_vec_exact(assignments.len(), SharedCostError::AllocationFailure)?;
    index.extend(assignments.iter().map(AssignmentIndexEntry::new));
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

fn matching_state(key: &BillKey<'_>, index: &[AssignmentIndexEntry<'_>]) -> OwnershipState {
    index
        .binary_search_by(|entry| entry.compare_bill_key(key))
        .ok()
        .and_then(|position| index.get(position))
        .map_or(OwnershipState::NoEvidence, |entry| entry.state)
}

#[cfg(test)]
fn currency_slot(currencies: &[SharedCostTotals], currency: Currency) -> Result<usize, usize> {
    currencies.binary_search_by(|totals| totals.currency.code().cmp(&currency.code()))
}

struct PendingTotals {
    currency: Currency,
    shared: Vec<i128>,
    exclusive: Vec<i128>,
    unallocated: Vec<i128>,
    unknown: Vec<i128>,
}

fn pending_slot(currencies: &[PendingTotals], currency: Currency) -> Result<usize, usize> {
    currencies.binary_search_by(|totals| totals.currency.code().cmp(&currency.code()))
}

fn empty_pending(currency: Currency) -> PendingTotals {
    PendingTotals {
        currency,
        shared: Vec::new(),
        exclusive: Vec::new(),
        unallocated: Vec::new(),
        unknown: Vec::new(),
    }
}

fn pending_bucket(totals: &mut PendingTotals, class: SharedCostClass) -> &mut Vec<i128> {
    match class {
        SharedCostClass::Shared => &mut totals.shared,
        SharedCostClass::Exclusive => &mut totals.exclusive,
        SharedCostClass::Unallocated => &mut totals.unallocated,
        SharedCostClass::Unknown => &mut totals.unknown,
    }
}

fn push_pending(
    totals: &mut PendingTotals,
    class: SharedCostClass,
    amount: Money,
) -> Result<(), SharedCostError> {
    if amount.currency() != totals.currency {
        return Err(SharedCostError::Amount(PriceError::CurrencyMismatch));
    }
    let bucket = pending_bucket(totals, class);
    bucket
        .try_reserve(1)
        .map_err(|_| SharedCostError::AllocationFailure)?;
    bucket.push(amount.scaled_units());
    Ok(())
}

fn exact_bucket(units: &[i128], currency: Currency) -> Result<Money, SharedCostError> {
    crate::finance::account_allocation::exact_signed_sum(units.iter().copied())
        .map(|item_units| Money::new(item_units, currency))
        .ok_or(SharedCostError::Amount(PriceError::Overflow))
}

fn materialize_pending(totals: PendingTotals) -> Result<SharedCostTotals, SharedCostError> {
    Ok(SharedCostTotals {
        currency: totals.currency,
        shared: exact_bucket(&totals.shared, totals.currency)?,
        exclusive: exact_bucket(&totals.exclusive, totals.currency)?,
        unallocated: exact_bucket(&totals.unallocated, totals.currency)?,
        unknown: exact_bucket(&totals.unknown, totals.currency)?,
    })
}

#[cfg(test)]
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

#[cfg(test)]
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
    fn representable_whole_total_does_not_depend_on_bucket_order() {
        for (shared, exclusive, unallocated, expected) in [
            (i128::MAX, 1, -i128::MAX, 1),
            (i128::MIN, -1, i128::MAX, -2),
        ] {
            let totals = SharedCostTotals {
                currency: Currency::USD,
                shared: Money::new(shared, Currency::USD),
                exclusive: Money::new(exclusive, Currency::USD),
                unallocated: Money::new(unallocated, Currency::USD),
                unknown: Money::new(0, Currency::USD),
            };
            assert_eq!(totals.total(), Ok(Money::new(expected, Currency::USD)));
        }
    }

    #[test]
    fn live_pending_buckets_cancel_exactly_and_reject_final_overflow() -> Result<(), String> {
        use super::SharedCostError;
        use crate::prices::p01::PriceError;

        let debug = |error: &dyn std::fmt::Debug| format!("{error:?}");
        let classes = [
            SharedCostClass::Shared,
            SharedCostClass::Exclusive,
            SharedCostClass::Unallocated,
            SharedCostClass::Unknown,
        ];
        for class in classes {
            for (values, expected) in [
                ([i128::MAX, 1, -i128::MAX], 1),
                ([i128::MIN, -1, i128::MAX], -2),
            ] {
                let mut pending = super::empty_pending(Currency::USD);
                for value in values {
                    super::push_pending(&mut pending, class, Money::new(value, Currency::USD))
                        .map_err(|error| debug(&error))?;
                }
                let result = super::materialize_pending(pending).map_err(|error| debug(&error))?;
                for (candidate, amount) in [
                    (SharedCostClass::Shared, result.shared()),
                    (SharedCostClass::Exclusive, result.exclusive()),
                    (SharedCostClass::Unallocated, result.unallocated()),
                    (SharedCostClass::Unknown, result.unknown()),
                ] {
                    assert_eq!(
                        amount,
                        Money::new(if candidate == class { expected } else { 0 }, Currency::USD)
                    );
                }
                assert_eq!(result.total(), Ok(Money::new(expected, Currency::USD)));
            }
        }

        for (extreme, step, opposite) in [(i128::MAX, 1, -1), (i128::MIN, -1, 1)] {
            let mut class_overflow = super::empty_pending(Currency::USD);
            for (class, value) in [
                (SharedCostClass::Shared, extreme),
                (SharedCostClass::Shared, step),
                (SharedCostClass::Exclusive, opposite),
            ] {
                super::push_pending(&mut class_overflow, class, Money::new(value, Currency::USD))
                    .map_err(|error| debug(&error))?;
            }
            assert!(matches!(
                super::materialize_pending(class_overflow),
                Err(SharedCostError::Amount(PriceError::Overflow))
            ));

            let mut total_overflow = super::empty_pending(Currency::USD);
            for (class, value) in [
                (SharedCostClass::Shared, extreme),
                (SharedCostClass::Exclusive, step),
            ] {
                super::push_pending(&mut total_overflow, class, Money::new(value, Currency::USD))
                    .map_err(|error| debug(&error))?;
            }
            let result =
                super::materialize_pending(total_overflow).map_err(|error| debug(&error))?;
            assert_eq!(result.total(), Err(PriceError::Overflow));
        }

        let mut pending = super::empty_pending(Currency::USD);
        assert!(matches!(
            super::push_pending(
                &mut pending,
                SharedCostClass::Shared,
                Money::new(1, Currency::EUR)
            ),
            Err(SharedCostError::Amount(PriceError::CurrencyMismatch))
        ));
        let result = super::materialize_pending(pending).map_err(|error| debug(&error))?;
        assert_eq!(result, empty_totals(Currency::USD));

        let wrong = SharedCostTotals {
            currency: Currency::USD,
            shared: Money::new(1, Currency::EUR),
            exclusive: Money::new(-1, Currency::USD),
            unallocated: Money::new(0, Currency::USD),
            unknown: Money::new(0, Currency::USD),
        };
        assert_eq!(wrong.total(), Err(PriceError::CurrencyMismatch));
        Ok(())
    }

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

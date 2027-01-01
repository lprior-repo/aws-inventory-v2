use crate::finance::bill::{
    BillCalculationStatus, BillError, BillEvidenceQualification, BillExport, BillReconciliation,
    reconcile_bill_exports,
};
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, Money};
use inventory_core::inventory::RegionId;
use std::cmp::Ordering;
use thiserror::Error;

mod decision;
pub use decision::RegionEvidence;

pub const MAX_REGION_ALLOCATION_LINES: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionKind<'a> {
    Global,
    Regional(&'a str),
    UnknownRegion,
    Unallocated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegionIdentity<'a> {
    kind: RegionKind<'a>,
}

impl<'a> RegionIdentity<'a> {
    #[must_use]
    pub const fn kind(self) -> RegionKind<'a> {
        self.kind
    }

    #[must_use]
    pub const fn is_global(self) -> bool {
        matches!(self.kind, RegionKind::Global)
    }

    #[must_use]
    pub const fn is_unknown(self) -> bool {
        matches!(self.kind, RegionKind::UnknownRegion)
    }

    #[must_use]
    pub const fn is_unallocated(self) -> bool {
        matches!(self.kind, RegionKind::Unallocated)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RegionAllocationError {
    #[error("regional allocation exceeds {MAX_REGION_ALLOCATION_LINES} lines")]
    TooManyLines,
    #[error("regional allocation received an invalid region identity")]
    InvalidRegion,
    #[error("regional allocation received an inconsistent billing period")]
    InvalidPeriod,
    #[error("could not reserve regional allocation output space")]
    AllocationFailure,
    #[error("regional allocation arithmetic exceeds the supported amount range")]
    Overflow,
    #[error("regional allocation received an inconsistent bill ledger")]
    InconsistentLedger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BillRegionSummaryError<'a> {
    Ledger(BillError<'a>),
    Allocation(RegionAllocationError),
}

impl std::fmt::Display for BillRegionSummaryError<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ledger(error) => write!(formatter, "bill reconciliation failed: {error}"),
            Self::Allocation(error) => write!(formatter, "regional allocation failed: {error}"),
        }
    }
}

impl BillRegionSummaryError<'_> {
    #[must_use]
    pub const fn allocation_error(&self) -> Option<RegionAllocationError> {
        match self {
            Self::Ledger(_) => None,
            Self::Allocation(error) => Some(*error),
        }
    }
}
impl std::error::Error for BillRegionSummaryError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Ledger(_) => None,
            Self::Allocation(error) => Some(error),
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct BillRegionSummary<'id, 'data> {
        reconciliation: BillReconciliation<'id, 'data> => borrow &BillReconciliation<'id, 'data>,
        regions: RegionTotals<'data> => borrow &RegionTotals<'data>,
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RegionCharge<'a> {
        identity: RegionIdentity<'a> => const_take,
        period: BillingPeriod<'a> => const_take,
        amount: Money => const_take,
    }
}

impl<'a> RegionCharge<'a> {
    pub fn new(
        region: RegionEvidence<'a>,
        period: BillingPeriod<'a>,
        amount: Money,
    ) -> Result<Self, RegionAllocationError> {
        let identity = identity_for_region(region)?;
        let parsed = BillingPeriod::parse(period.as_str())
            .map_err(|_| RegionAllocationError::InvalidPeriod)?;
        if parsed != period {
            return Err(RegionAllocationError::InvalidPeriod);
        }
        Ok(Self {
            identity,
            period,
            amount,
        })
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RegionBucket<'a> {
        identity: RegionIdentity<'a> => const_take,
        period: BillingPeriod<'a> => const_take,
        currency: Currency => const_take,
        charges: Money => const_take,
        credits: Money => const_take,
        net: Money => const_take,
        line_count: usize => const_take,
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RegionScopeTotal<'a> {
        period: BillingPeriod<'a> => const_take,
        currency: Currency => const_take,
        source_charges: Money => const_take,
        source_credits: Money => const_take,
        source_total: Money => const_take,
        regional_total: Money => const_take,
        global_total: Money => const_take,
        unknown_region_total: Money => const_take,
        unallocated_total: Money => const_take,
        partition_total: Money => const_take,
        source_line_count: usize => const_take,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionAggregationObservation {
    ObservedEmpty,
    ObservedLines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionAllocationBasis {
    ReconciledBill {
        evidence_qualification: BillEvidenceQualification,
        status: BillCalculationStatus,
    },
    CallerSuppliedCharges,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RegionTotals<'a> {
        observation: RegionAggregationObservation => const_value,
        basis: RegionAllocationBasis => const_value,
        buckets: Vec<RegionBucket<'a>> => borrow &[RegionBucket<'a>],
        scopes: Vec<RegionScopeTotal<'a>> => borrow &[RegionScopeTotal<'a>],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RegionKey<'a> {
    period: BillingPeriod<'a>,
    currency: Currency,
    identity: RegionIdentity<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry<'a> {
    key: RegionKey<'a>,
    charges: i128,
    credits: i128,
    line_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SourceScope<'a> {
    period: BillingPeriod<'a>,
    currency: Currency,
    charges: i128,
    credits: i128,
    line_count: usize,
}

pub fn summarize_bill_regions<'id, 'rows, 'data>(
    exports: &[BillExport<'id, 'rows, 'data>],
) -> Result<BillRegionSummary<'id, 'data>, BillRegionSummaryError<'id>> {
    let reconciliation = reconcile_bill_exports(exports).map_err(BillRegionSummaryError::Ledger)?;
    let regions =
        allocate_bill_regions(&reconciliation).map_err(BillRegionSummaryError::Allocation)?;
    Ok(BillRegionSummary {
        reconciliation,
        regions,
    })
}

pub fn allocate_bill_regions<'rows, 'data>(
    reconciliation: &BillReconciliation<'rows, 'data>,
) -> Result<RegionTotals<'data>, RegionAllocationError> {
    if !decision::line_count_admitted(reconciliation.line_count(), MAX_REGION_ALLOCATION_LINES) {
        return Err(RegionAllocationError::TooManyLines);
    }
    if reconciliation.line_count() != reconciliation.contributions().len() {
        return Err(RegionAllocationError::InconsistentLedger);
    }
    let mut entries = crate::try_vec_exact(
        reconciliation.contributions().len(),
        RegionAllocationError::AllocationFailure,
    )?;
    for contribution in reconciliation.contributions() {
        let key = contribution.key();
        let region = key.region();
        let identity = identity_for_bill_class(classify_bill_region(region));
        let amount = contribution.amount();
        if amount.currency() != key.currency() {
            return Err(RegionAllocationError::InconsistentLedger);
        }
        let units = amount.scaled_units();
        entries.push(Entry {
            key: RegionKey {
                period: key.period(),
                currency: key.currency(),
                identity,
            },
            charges: if units > 0 { units } else { 0 },
            credits: if units < 0 { units } else { 0 },
            line_count: 1,
        });
    }
    let expected = source_scopes(reconciliation)?;
    let basis = RegionAllocationBasis::ReconciledBill {
        evidence_qualification: reconciliation.evidence_qualification(),
        status: reconciliation.status(),
    };
    let totals = aggregate_entries(entries, basis)?;
    reconcile_scopes(&expected, &totals.scopes)?;
    Ok(totals)
}

pub fn allocate_region_charges<'a>(
    charges: &[RegionCharge<'a>],
) -> Result<RegionTotals<'a>, RegionAllocationError> {
    if !decision::line_count_admitted(charges.len(), MAX_REGION_ALLOCATION_LINES) {
        return Err(RegionAllocationError::TooManyLines);
    }
    let mut entries =
        crate::try_vec_exact(charges.len(), RegionAllocationError::AllocationFailure)?;
    for charge in charges {
        let amount = charge.amount.scaled_units();
        entries.push(Entry {
            key: RegionKey {
                period: charge.period,
                currency: charge.amount.currency(),
                identity: charge.identity,
            },
            charges: if amount > 0 { amount } else { 0 },
            credits: if amount < 0 { amount } else { 0 },
            line_count: 1,
        });
    }
    aggregate_entries(entries, RegionAllocationBasis::CallerSuppliedCharges)
}

fn identity_for_region<'a>(
    region: RegionEvidence<'a>,
) -> Result<RegionIdentity<'a>, RegionAllocationError> {
    identity_for_class(decision::classify_region(region))
}

fn classify_bill_region(region: &str) -> decision::RegionClass<'_> {
    let is_global = region == "global";
    let is_empty = region.is_empty();
    let is_valid_region = RegionId::is_valid(region);
    decision::classify_bill_region_mapping(region, is_global, is_empty, is_valid_region)
}

fn identity_for_bill_class<'a>(class: decision::RegionClass<'a>) -> RegionIdentity<'a> {
    let kind = match class {
        decision::RegionClass::Unknown => RegionKind::UnknownRegion,
        decision::RegionClass::Global => RegionKind::Global,
        decision::RegionClass::Regional(value) => RegionKind::Regional(value),
        decision::RegionClass::Unallocated => RegionKind::Unallocated,
    };
    RegionIdentity { kind }
}

fn identity_for_class<'a>(
    class: decision::RegionClass<'a>,
) -> Result<RegionIdentity<'a>, RegionAllocationError> {
    match class {
        decision::RegionClass::Regional(value) if !RegionId::is_valid(value) => {
            Err(RegionAllocationError::InvalidRegion)
        }
        decision::RegionClass::Unallocated => Err(RegionAllocationError::InvalidRegion),
        decision::RegionClass::Global
        | decision::RegionClass::Regional(_)
        | decision::RegionClass::Unknown => Ok(identity_for_bill_class(class)),
    }
}

fn source_scopes<'rows, 'data>(
    reconciliation: &BillReconciliation<'rows, 'data>,
) -> Result<Vec<SourceScope<'data>>, RegionAllocationError> {
    let mut scopes = crate::try_vec_exact(
        reconciliation.totals().len(),
        RegionAllocationError::AllocationFailure,
    )?;
    let mut line_count = 0usize;
    for (index, total) in reconciliation.totals().iter().enumerate() {
        let Some((ledger_total, contributions)) = reconciliation.total_contributions(index) else {
            return Err(RegionAllocationError::InconsistentLedger);
        };
        if ledger_total != total || contributions.is_empty() {
            return Err(RegionAllocationError::InconsistentLedger);
        }
        line_count = line_count
            .checked_add(contributions.len())
            .ok_or(RegionAllocationError::Overflow)?;
        scopes.push(SourceScope {
            period: total.key().period(),
            currency: total.key().currency(),
            charges: total.charges().scaled_units(),
            credits: total.credits().scaled_units(),
            line_count: contributions.len(),
        });
    }
    if line_count != reconciliation.line_count() {
        return Err(RegionAllocationError::InconsistentLedger);
    }
    scopes.sort_unstable_by(|left, right| {
        compare_scope_keys((left.period, left.currency), (right.period, right.currency))
    });
    let mut merged: Vec<SourceScope<'data>> =
        crate::try_vec_exact(scopes.len(), RegionAllocationError::AllocationFailure)?;
    for scope in scopes {
        if let Some(previous) = merged.last_mut()
            && same_scope(
                previous.period,
                previous.currency,
                scope.period,
                scope.currency,
            )
        {
            previous.charges = checked_sum([previous.charges, scope.charges].into_iter())?;
            previous.credits = checked_sum([previous.credits, scope.credits].into_iter())?;
            previous.line_count = previous
                .line_count
                .checked_add(scope.line_count)
                .ok_or(RegionAllocationError::Overflow)?;
            continue;
        }
        merged.push(scope);
    }
    Ok(merged)
}

fn reconcile_scopes<'a>(
    expected: &[SourceScope<'a>],
    actual: &[RegionScopeTotal<'a>],
) -> Result<(), RegionAllocationError> {
    if expected.len() != actual.len() {
        return Err(RegionAllocationError::InconsistentLedger);
    }
    for (source, allocated) in expected.iter().zip(actual) {
        if !same_scope(
            source.period,
            source.currency,
            allocated.period,
            allocated.currency,
        ) || source.charges != allocated.source_charges.scaled_units()
            || source.credits != allocated.source_credits.scaled_units()
            || source.line_count != allocated.source_line_count
            || decision::checked_add(source.charges, source.credits)
                != Some(allocated.source_total.scaled_units())
            || allocated.source_total != allocated.partition_total
        {
            return Err(RegionAllocationError::InconsistentLedger);
        }
    }
    Ok(())
}

fn same_scope(
    left_period: BillingPeriod<'_>,
    left_currency: Currency,
    right_period: BillingPeriod<'_>,
    right_currency: Currency,
) -> bool {
    left_period.year() == right_period.year()
        && left_period.month() == right_period.month()
        && left_currency == right_currency
}

fn compare_scope_keys(
    left: (BillingPeriod<'_>, Currency),
    right: (BillingPeriod<'_>, Currency),
) -> Ordering {
    (left.0.year(), left.0.month())
        .cmp(&(right.0.year(), right.0.month()))
        .then_with(|| left.1.code().cmp(&right.1.code()))
}

fn aggregate_entries<'a>(
    mut entries: Vec<Entry<'a>>,
    basis: RegionAllocationBasis,
) -> Result<RegionTotals<'a>, RegionAllocationError> {
    if entries.is_empty() {
        return Ok(RegionTotals {
            observation: RegionAggregationObservation::ObservedEmpty,
            basis,
            buckets: Vec::new(),
            scopes: Vec::new(),
        });
    }
    entries.sort_unstable_by(compare_entries);
    let mut buckets =
        crate::try_vec_exact(entries.len(), RegionAllocationError::AllocationFailure)?;
    let mut start = 0usize;
    while start < entries.len() {
        let end = bucket_end(&entries, start).ok_or(RegionAllocationError::InconsistentLedger)?;
        let group = entries
            .get(start..end)
            .ok_or(RegionAllocationError::InconsistentLedger)?;
        buckets.push(push_bucket(group)?);
        start = end;
    }
    let scopes = aggregate_scopes(&buckets)?;
    Ok(RegionTotals {
        observation: RegionAggregationObservation::ObservedLines,
        basis,
        buckets,
        scopes,
    })
}

fn bucket_end(entries: &[Entry<'_>], start: usize) -> Option<usize> {
    let first = entries.get(start)?;
    let mut end = start.checked_add(1)?;
    while let Some(entry) = entries.get(end) {
        if entry.key != first.key {
            break;
        }
        end = end.checked_add(1)?;
    }
    Some(end)
}

fn push_bucket<'a>(entries: &[Entry<'a>]) -> Result<RegionBucket<'a>, RegionAllocationError> {
    let first = entries
        .first()
        .ok_or(RegionAllocationError::InconsistentLedger)?;
    let currency = first.key.currency;
    let charges = checked_sum(entries.iter().map(|entry| entry.charges))?;
    let credits = checked_sum(entries.iter().map(|entry| entry.credits))?;
    let net = decision::checked_add(charges, credits).ok_or(RegionAllocationError::Overflow)?;
    let line_count = checked_line_count(entries.iter().map(|entry| entry.line_count))?;
    Ok(RegionBucket {
        identity: first.key.identity,
        period: first.key.period,
        currency,
        charges: Money::new(charges, currency),
        credits: Money::new(credits, currency),
        net: Money::new(net, currency),
        line_count,
    })
}

fn aggregate_scopes<'a>(
    buckets: &[RegionBucket<'a>],
) -> Result<Vec<RegionScopeTotal<'a>>, RegionAllocationError> {
    let mut scopes = crate::try_vec_exact(buckets.len(), RegionAllocationError::AllocationFailure)?;
    let mut start = 0usize;
    while start < buckets.len() {
        let end = scope_end(buckets, start).ok_or(RegionAllocationError::InconsistentLedger)?;
        let group = buckets
            .get(start..end)
            .ok_or(RegionAllocationError::InconsistentLedger)?;
        scopes.push(push_scope(group)?);
        start = end;
    }
    Ok(scopes)
}

fn scope_end(buckets: &[RegionBucket<'_>], start: usize) -> Option<usize> {
    let first = buckets.get(start)?;
    let mut end = start.checked_add(1)?;
    while let Some(bucket) = buckets.get(end) {
        if bucket.period != first.period || bucket.currency != first.currency {
            break;
        }
        end = end.checked_add(1)?;
    }
    Some(end)
}

fn push_scope<'a>(
    buckets: &[RegionBucket<'a>],
) -> Result<RegionScopeTotal<'a>, RegionAllocationError> {
    let first = buckets
        .first()
        .ok_or(RegionAllocationError::InconsistentLedger)?;
    let currency = first.currency;
    let source_charges = checked_sum(buckets.iter().map(|bucket| bucket.charges.scaled_units()))?;
    let source_credits = checked_sum(buckets.iter().map(|bucket| bucket.credits.scaled_units()))?;
    let source_total = decision::checked_add(source_charges, source_credits)
        .ok_or(RegionAllocationError::Overflow)?;
    let regional_total = checked_sum(buckets.iter().filter_map(|bucket| {
        matches!(bucket.identity.kind, RegionKind::Regional(_)).then_some(bucket.net.scaled_units())
    }))?;
    let global_total = checked_sum(buckets.iter().filter_map(|bucket| {
        bucket
            .identity
            .is_global()
            .then_some(bucket.net.scaled_units())
    }))?;
    let unknown_region_total = checked_sum(buckets.iter().filter_map(|bucket| {
        bucket
            .identity
            .is_unknown()
            .then_some(bucket.net.scaled_units())
    }))?;
    let unallocated_total = checked_sum(buckets.iter().filter_map(|bucket| {
        bucket
            .identity
            .is_unallocated()
            .then_some(bucket.net.scaled_units())
    }))?;
    let bucket_total = checked_sum(buckets.iter().map(|bucket| bucket.net.scaled_units()))?;
    let partition_total = checked_sum(
        [
            regional_total,
            global_total,
            unknown_region_total,
            unallocated_total,
        ]
        .into_iter(),
    )?;
    if source_total != bucket_total || source_total != partition_total {
        return Err(RegionAllocationError::InconsistentLedger);
    }
    let source_line_count = checked_line_count(buckets.iter().map(|bucket| bucket.line_count))?;
    Ok(RegionScopeTotal {
        period: first.period,
        currency,
        source_charges: Money::new(source_charges, currency),
        source_credits: Money::new(source_credits, currency),
        source_total: Money::new(source_total, currency),
        regional_total: Money::new(regional_total, currency),
        global_total: Money::new(global_total, currency),
        unknown_region_total: Money::new(unknown_region_total, currency),
        unallocated_total: Money::new(unallocated_total, currency),
        partition_total: Money::new(partition_total, currency),
        source_line_count,
    })
}

fn checked_sum(mut values: impl Iterator<Item = i128>) -> Result<i128, RegionAllocationError> {
    values.try_fold(0i128, |total, value| {
        decision::checked_add(total, value).ok_or(RegionAllocationError::Overflow)
    })
}

fn checked_line_count(
    mut values: impl Iterator<Item = usize>,
) -> Result<usize, RegionAllocationError> {
    values.try_fold(0usize, |total, value| {
        total
            .checked_add(value)
            .ok_or(RegionAllocationError::Overflow)
    })
}

fn compare_entries(left: &Entry<'_>, right: &Entry<'_>) -> Ordering {
    compare_scope(left.key, right.key)
        .then_with(|| compare_identities(left.key.identity, right.key.identity))
        .then_with(|| left.charges.cmp(&right.charges))
        .then_with(|| left.credits.cmp(&right.credits))
        .then_with(|| left.line_count.cmp(&right.line_count))
}

fn compare_scope(left: RegionKey<'_>, right: RegionKey<'_>) -> Ordering {
    (left.period.year(), left.period.month())
        .cmp(&(right.period.year(), right.period.month()))
        .then_with(|| left.currency.code().cmp(&right.currency.code()))
}

fn compare_identities(left: RegionIdentity<'_>, right: RegionIdentity<'_>) -> Ordering {
    match (left.kind, right.kind) {
        (RegionKind::Global, RegionKind::Global)
        | (RegionKind::UnknownRegion, RegionKind::UnknownRegion)
        | (RegionKind::Unallocated, RegionKind::Unallocated) => Ordering::Equal,
        (RegionKind::Global, _) => Ordering::Less,
        (_, RegionKind::Global) => Ordering::Greater,
        (RegionKind::Regional(_), RegionKind::UnknownRegion | RegionKind::Unallocated) => {
            Ordering::Less
        }
        (RegionKind::UnknownRegion | RegionKind::Unallocated, RegionKind::Regional(_)) => {
            Ordering::Greater
        }
        (RegionKind::UnknownRegion, RegionKind::Unallocated) => Ordering::Less,
        (RegionKind::Unallocated, RegionKind::UnknownRegion) => Ordering::Greater,
        (RegionKind::Regional(regional_left), RegionKind::Regional(regional_right)) => {
            regional_left.cmp(regional_right)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_charges_require_consistent_billing_periods() -> Result<(), Box<dyn std::error::Error>>
    {
        let period = BillingPeriod::parse("2026-01")?;
        let amount = Money::new(1, Currency::USD);
        let region = RegionEvidence::Global;
        let mut mismatched_label = period;
        mismatched_label.raw = "2026-02";
        let mut mismatched_year = period;
        mismatched_year.year = 2027;
        let mut invalid_month = period;
        invalid_month.month = 13;
        for invalid in [mismatched_label, mismatched_year, invalid_month] {
            assert_eq!(
                RegionCharge::new(region, invalid, amount),
                Err(RegionAllocationError::InvalidPeriod)
            );
        }

        let first = RegionCharge::new(region, period, amount)?;
        let second = RegionCharge::new(region, BillingPeriod::parse("2026-01")?, amount)?;
        let totals = allocate_region_charges(&[first, second])?;
        assert_eq!(totals.buckets().len(), 1);
        assert_eq!(totals.scopes().len(), 1);
        assert_eq!(
            totals.scopes().first().map(|scope| scope.source_total()),
            Some(Money::new(2, Currency::USD))
        );
        Ok(())
    }
}

use crate::finance::bill::{BillReconciliation, BillTotal};
use crate::finance::cur_line::{BillingPeriod, PeriodLabel, next_month};
use crate::prices::p01::{Currency, Money, PriceError};
use std::cmp::Ordering;
use thiserror::Error;

mod decision;

pub const MAX_TREND_PERIODS: usize = 120;
pub const MAX_TREND_POINTS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageStatus {
    Complete,
    Partial,
    Unobserved,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct CoverageEvidence<'a> {
        @new(pub const);
        scope: TrendScope<'a> => const_take,
        period: BillingPeriod<'a> => const_take,
        status: CoverageStatus => const_take,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceCoverage<'source, 'data> {
    periods: &'source [CoverageEvidence<'data>],
}

impl<'source, 'data> SourceCoverage<'source, 'data> {
    #[must_use]
    pub const fn new(periods: &'source [CoverageEvidence<'data>]) -> Self {
        Self { periods }
    }
}

pub use decision::PeriodCoverage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GapReason {
    MissingCoverage,
    UnobservedSource,
    IncompleteSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointValue {
    Observed(Money),
    Gap(GapReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriftUnavailable {
    NoBaseline,
    PreviousPeriodGap,
    PreviousPeriodIncomplete,
    NonAdjacentPeriods,
    CurrentPeriodGap,
    CurrentPeriodIncomplete,
    Overflow,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ExactRatio {
        numerator: i128 => const_take,
        denominator: u128 => const_take,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativeDrift {
    Exact(ExactRatio),
    ZeroBaseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drift {
    Unavailable(DriftUnavailable),
    Observed {
        delta: Money,
        relative: RelativeDrift,
    },
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct TrendPoint<'a> {
        period: BillingPeriod<'a> => const_take,
        coverage: PeriodCoverage => const_take,
        value: PointValue => const_take,
        drift: Drift => const_take,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrendScopeInput<'a> {
    pub payer_account: &'a str,
    pub usage_account: Option<&'a str>,
    pub region: &'a str,
    pub service: &'a str,
    pub usage: &'a str,
    pub resource_id: Option<&'a str>,
    pub currency: Currency,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct TrendScope<'a> {
        payer_account: &'a str => const_take,
        usage_account: Option<&'a str> => const_take,
        region: &'a str => const_take,
        service: &'a str => const_take,
        usage: &'a str => const_take,
        resource_id: Option<&'a str> => const_take,
        currency: Currency => const_take,
    }
}

impl<'a> TrendScope<'a> {
    #[must_use]
    pub const fn new(input: TrendScopeInput<'a>) -> Self {
        let TrendScopeInput {
            payer_account,
            usage_account,
            region,
            service,
            usage,
            resource_id,
            currency,
        } = input;
        Self {
            payer_account,
            usage_account,
            region,
            service,
            usage,
            resource_id,
            currency,
        }
    }
}

impl Ord for TrendScope<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        (
            self.payer_account,
            self.usage_account,
            self.region,
            self.service,
            self.usage,
            self.resource_id,
            self.currency.code(),
        )
            .cmp(&(
                other.payer_account,
                other.usage_account,
                other.region,
                other.service,
                other.usage,
                other.resource_id,
                other.currency.code(),
            ))
    }
}

impl PartialOrd for TrendScope<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct TrendSeries<'a> {
        scope: TrendScope<'a> => const_value,
        points: Vec<TrendPoint<'a>> => borrow &[TrendPoint<'a>],
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct TrendPeriodCoverage<'a> {
        scope: TrendScope<'a> => const_take,
        period: BillingPeriod<'a> => const_take,
        status: PeriodCoverage => const_take,
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CostTrend<'a> {
        coverage: Vec<TrendPeriodCoverage<'a>> => borrow &[TrendPeriodCoverage<'a>],
        series: Vec<TrendSeries<'a>> => borrow &[TrendSeries<'a>],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TrendError {
    #[error("requested trend exceeds {MAX_TREND_PERIODS} periods")]
    TooManyPeriods,
    #[error("trend output exceeds {MAX_TREND_POINTS} points")]
    TooManyPoints,
    #[error("requested finance periods must be strictly increasing and unique")]
    InvalidPeriodOrder,
    #[error("finance trend requires canonical billing periods")]
    InvalidPeriod,
    #[error("source coverage repeats a requested scope and period")]
    DuplicateCoveragePeriod,
    #[error("source coverage names a period outside the requested window")]
    UnexpectedCoveragePeriod,
    #[error("source says a scope and period are unobserved but the ledger has costs")]
    CoverageConflict,
    #[error("ledger has more totals than the supported finance line bound")]
    TooManyLedgerTotals,
    #[error("could not reserve memory for the bounded trend result")]
    AllocationFailure,
    #[error(transparent)]
    Amount(#[from] PriceError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TrendAmount<'a> {
    scope: TrendScope<'a>,
    period: BillingPeriod<'a>,
    amount: Money,
}

impl<'a> From<&BillTotal<'a>> for TrendAmount<'a> {
    fn from(total: &BillTotal<'a>) -> Self {
        let key = total.key();
        Self {
            scope: TrendScope {
                payer_account: key.payer_account(),
                usage_account: key.usage_account(),
                region: key.region(),
                service: key.service(),
                usage: key.usage(),
                resource_id: key.resource_id(),
                currency: key.currency(),
            },
            period: key.period(),
            amount: total.net(),
        }
    }
}

impl Ord for TrendAmount<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.scope
            .cmp(&other.scope)
            .then_with(|| compare_period(&self.period, &other.period))
            .then_with(|| self.amount.scaled_units().cmp(&other.amount.scaled_units()))
    }
}

impl PartialOrd for TrendAmount<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn aggregate_trend<'a>(
    ledger: &BillReconciliation<'_, 'a>,
    requested_periods: &[BillingPeriod<'a>],
    source_coverage: &SourceCoverage<'_, 'a>,
) -> Result<CostTrend<'a>, TrendError> {
    validate_periods(requested_periods)?;
    let mut amounts = collect_amounts(
        ledger.totals().iter().map(TrendAmount::from),
        requested_periods,
    )?;
    amounts.sort_unstable();
    let mut evidence = collect_coverage(requested_periods, source_coverage)?;
    evidence.sort_unstable_by(compare_coverage);
    validate_coverage(&evidence, &amounts)?;
    let scopes = trend_scopes(&amounts, &evidence)?;
    let scope_count = scopes.len();
    let point_count = scope_count
        .checked_mul(requested_periods.len())
        .filter(|count| *count <= MAX_TREND_POINTS)
        .ok_or(TrendError::TooManyPoints)?;
    let coverage_count = scope_count
        .checked_mul(requested_periods.len())
        .ok_or(TrendError::TooManyPoints)?;
    if evidence.len() > coverage_count {
        return Err(TrendError::TooManyPoints);
    }
    let coverage = build_coverage(requested_periods, &evidence, &scopes, point_count)?;
    let series = build_series(&amounts, requested_periods, &coverage, &scopes, point_count)?;
    Ok(CostTrend { coverage, series })
}

fn validate_periods(periods: &[BillingPeriod<'_>]) -> Result<(), TrendError> {
    if periods.len() > MAX_TREND_PERIODS {
        return Err(TrendError::TooManyPeriods);
    }
    for pair in periods.windows(2) {
        let [previous, current] = pair else {
            continue;
        };
        if compare_period(previous, current) != Ordering::Less {
            return Err(TrendError::InvalidPeriodOrder);
        }
    }
    for period in periods {
        validate_period(period)?;
    }
    Ok(())
}

fn validate_period(period: &BillingPeriod<'_>) -> Result<(), TrendError> {
    if period.is_canonical(PeriodLabel::Optional) {
        Ok(())
    } else {
        Err(TrendError::InvalidPeriod)
    }
}

fn collect_coverage<'a>(
    requested: &[BillingPeriod<'a>],
    source: &SourceCoverage<'_, 'a>,
) -> Result<Vec<CoverageEvidence<'a>>, TrendError> {
    if source.periods.len() > MAX_TREND_POINTS {
        return Err(TrendError::TooManyPoints);
    }
    let mut evidence = crate::try_vec_exact(source.periods.len(), TrendError::AllocationFailure)?;
    evidence.extend_from_slice(source.periods);
    if evidence
        .iter()
        .any(|item| !contains_period(requested, &item.period))
    {
        return Err(TrendError::UnexpectedCoveragePeriod);
    }
    Ok(evidence)
}

fn validate_coverage(
    coverage: &[CoverageEvidence<'_>],
    amounts: &[TrendAmount<'_>],
) -> Result<(), TrendError> {
    for pair in coverage.windows(2) {
        if let [previous, current] = pair
            && previous.scope == current.scope
            && compare_period(&previous.period, &current.period) == Ordering::Equal
        {
            return Err(TrendError::DuplicateCoveragePeriod);
        }
    }
    for item in coverage {
        validate_period(&item.period)?;
        let found = amounts
            .binary_search_by(|amount| {
                amount
                    .scope
                    .cmp(&item.scope)
                    .then_with(|| compare_period(&amount.period, &item.period))
            })
            .is_ok();
        if item.status == CoverageStatus::Unobserved && found {
            return Err(TrendError::CoverageConflict);
        }
    }
    Ok(())
}

fn trend_scopes<'a>(
    amounts: &[TrendAmount<'a>],
    coverage: &[CoverageEvidence<'a>],
) -> Result<Vec<TrendScope<'a>>, TrendError> {
    if coverage.len() > MAX_TREND_POINTS || amounts.len() > crate::finance::bill::MAX_BILL_LINES {
        return Err(TrendError::TooManyPoints);
    }
    let capacity = amounts
        .len()
        .checked_add(coverage.len())
        .ok_or(TrendError::TooManyPoints)?;
    let mut scopes = crate::try_vec_exact(capacity, TrendError::AllocationFailure)?;
    scopes.extend(amounts.iter().map(|amount| amount.scope));
    scopes.extend(coverage.iter().map(|item| item.scope));
    scopes.sort_unstable();
    scopes.dedup();
    Ok(scopes)
}

fn build_coverage<'a>(
    requested: &[BillingPeriod<'a>],
    source: &[CoverageEvidence<'a>],
    scopes: &[TrendScope<'a>],
    output_count: usize,
) -> Result<Vec<TrendPeriodCoverage<'a>>, TrendError> {
    let mut result = crate::try_vec_exact(output_count, TrendError::AllocationFailure)?;
    for scope in scopes {
        for period in requested {
            result.push(make_coverage(source, scope, period));
        }
    }
    Ok(result)
}

fn make_coverage<'a>(
    source: &[CoverageEvidence<'a>],
    scope: &TrendScope<'a>,
    period: &BillingPeriod<'a>,
) -> TrendPeriodCoverage<'a> {
    let status = match coverage_status(source, scope, period) {
        Some(CoverageStatus::Complete) => PeriodCoverage::Complete,
        Some(CoverageStatus::Partial) => PeriodCoverage::Partial,
        Some(CoverageStatus::Unobserved) => PeriodCoverage::Unobserved,
        None => PeriodCoverage::Missing,
    };
    TrendPeriodCoverage {
        scope: *scope,
        period: *period,
        status,
    }
}

fn collect_amounts<'a>(
    totals: impl ExactSizeIterator<Item = TrendAmount<'a>>,
    periods: &[BillingPeriod<'a>],
) -> Result<Vec<TrendAmount<'a>>, TrendError> {
    if totals.len() > crate::finance::bill::MAX_BILL_LINES {
        return Err(TrendError::TooManyLedgerTotals);
    }
    let mut result = crate::try_vec_exact(totals.len(), TrendError::AllocationFailure)?;
    for total in totals {
        if !total.period.is_canonical(PeriodLabel::Required) {
            return Err(TrendError::InvalidPeriod);
        }
        if contains_period(periods, &total.period) {
            result.push(total);
        }
    }
    Ok(result)
}

fn build_series<'a>(
    amounts: &[TrendAmount<'a>],
    periods: &[BillingPeriod<'a>],
    coverage: &[TrendPeriodCoverage<'a>],
    scopes: &[TrendScope<'a>],
    point_count: usize,
) -> Result<Vec<TrendSeries<'a>>, TrendError> {
    let mut series = crate::try_vec_exact(scopes.len(), TrendError::AllocationFailure)?;
    let mut amount_start = 0usize;
    for (scope_index, scope) in scopes.iter().enumerate() {
        let amount_end = scope_end(amounts, amount_start, scope)?;
        let scoped_amounts = amounts
            .get(amount_start..amount_end)
            .ok_or(TrendError::TooManyLedgerTotals)?;
        let points = build_points(scoped_amounts, periods, coverage, scope, scope_index)?;
        series.push(TrendSeries {
            scope: *scope,
            points,
        });
        amount_start = amount_end;
    }
    if series.len().checked_mul(periods.len()) != Some(point_count) {
        return Err(TrendError::TooManyPoints);
    }
    Ok(series)
}

fn scope_end(
    amounts: &[TrendAmount<'_>],
    start: usize,
    scope: &TrendScope<'_>,
) -> Result<usize, TrendError> {
    let count = amounts
        .iter()
        .skip(start)
        .take_while(|amount| &amount.scope == scope)
        .count();
    start
        .checked_add(count)
        .ok_or(TrendError::TooManyLedgerTotals)
}

fn build_points<'a>(
    amounts: &[TrendAmount<'a>],
    periods: &[BillingPeriod<'a>],
    coverage: &[TrendPeriodCoverage<'a>],
    scope: &TrendScope<'a>,
    scope_index: usize,
) -> Result<Vec<TrendPoint<'a>>, TrendError> {
    let mut points = crate::try_vec_exact(periods.len(), TrendError::AllocationFailure)?;
    let mut cursor = 0;
    for (period_index, period) in periods.iter().enumerate() {
        let total =
            aggregate_period_amount(amounts, &mut cursor, amounts.len(), period, scope.currency)?;
        let index = scope_index
            .checked_mul(periods.len())
            .and_then(|start| start.checked_add(period_index))
            .ok_or(TrendError::TooManyPoints)?;
        let status = coverage_entry(coverage, scope, index, period)?;
        let point = make_point(
            period,
            status,
            total.as_ref(),
            points.last(),
            scope.currency,
        )?;
        points.push(point);
    }
    Ok(points)
}

fn aggregate_period_amount(
    amounts: &[TrendAmount<'_>],
    cursor: &mut usize,
    end: usize,
    period: &BillingPeriod<'_>,
    currency: Currency,
) -> Result<Option<i128>, TrendError> {
    let mut first_equal = None;
    for index in *cursor..end {
        let amount = amounts.get(index).ok_or(TrendError::TooManyLedgerTotals)?;
        match compare_period(&amount.period, period) {
            Ordering::Less => {}
            Ordering::Equal if amount.amount.currency() != currency => {
                return Err(TrendError::CoverageConflict);
            }
            Ordering::Equal if first_equal.is_none() => first_equal = Some(*cursor),
            Ordering::Equal => {}
            Ordering::Greater => break,
        }
        *cursor = cursor
            .checked_add(1)
            .ok_or(TrendError::TooManyLedgerTotals)?;
    }
    let Some(first) = first_equal else {
        return Ok(None);
    };
    let selected = amounts
        .get(first..*cursor)
        .ok_or(TrendError::TooManyLedgerTotals)?;
    crate::finance::account_allocation::exact_signed_sum(
        selected.iter().map(|amount| amount.amount.scaled_units()),
    )
    .map(Some)
    .ok_or_else(|| PriceError::Overflow.into())
}

fn make_point<'a>(
    period: &BillingPeriod<'a>,
    coverage: PeriodCoverage,
    total: Option<&i128>,
    previous: Option<&TrendPoint<'a>>,
    currency: Currency,
) -> Result<TrendPoint<'a>, TrendError> {
    let coverage_code = decision::coverage_code(coverage);
    let arm = decision::point_value_arm(coverage_code, total.is_some());
    let value = match arm {
        decision::ARM_OBSERVED => match total {
            Some(units) => PointValue::Observed(Money::new(*units, currency)),
            None => return Err(TrendError::CoverageConflict),
        },
        decision::ARM_OBSERVED_ZERO => PointValue::Observed(Money::new(0, currency)),
        decision::ARM_GAP_PARTIAL => PointValue::Gap(GapReason::IncompleteSource),
        decision::ARM_GAP_UNOBSERVED => PointValue::Gap(GapReason::UnobservedSource),
        decision::ARM_GAP_MISSING => PointValue::Gap(GapReason::MissingCoverage),
        _ => return Err(TrendError::CoverageConflict),
    };
    let drift = calculate_drift(period, &value, coverage, previous, currency)?;
    Ok(TrendPoint {
        period: *period,
        coverage,
        value,
        drift,
    })
}

fn calculate_drift<'a>(
    period: &BillingPeriod<'a>,
    value: &PointValue,
    current_coverage: PeriodCoverage,
    prior_point: Option<&TrendPoint<'a>>,
    currency: Currency,
) -> Result<Drift, TrendError> {
    let PointValue::Observed(current) = value else {
        return Ok(Drift::Unavailable(DriftUnavailable::CurrentPeriodGap));
    };
    if current_coverage != PeriodCoverage::Complete {
        return Ok(Drift::Unavailable(
            DriftUnavailable::CurrentPeriodIncomplete,
        ));
    }
    let Some(previous) = prior_point else {
        return Ok(Drift::Unavailable(DriftUnavailable::NoBaseline));
    };
    let baseline = match previous_baseline(previous) {
        Ok(units) => units,
        Err(reason) => return Ok(Drift::Unavailable(reason)),
    };
    if !decision::drift_allowed(
        current_coverage == PeriodCoverage::Complete,
        previous.coverage == PeriodCoverage::Complete,
    ) {
        return Ok(Drift::Unavailable(
            DriftUnavailable::PreviousPeriodIncomplete,
        ));
    }
    if !periods_are_adjacent(&previous.period, period) {
        return Ok(Drift::Unavailable(DriftUnavailable::NonAdjacentPeriods));
    }
    let Some(delta) = decision::checked_sub_units(current.scaled_units(), baseline) else {
        return Ok(Drift::Unavailable(DriftUnavailable::Overflow));
    };
    let relative = if baseline == 0 {
        RelativeDrift::ZeroBaseline
    } else {
        RelativeDrift::Exact(ExactRatio {
            numerator: delta,
            denominator: baseline.unsigned_abs(),
        })
    };
    Ok(Drift::Observed {
        delta: Money::new(delta, currency),
        relative,
    })
}

fn previous_baseline(previous: &TrendPoint<'_>) -> Result<i128, DriftUnavailable> {
    match previous.coverage {
        PeriodCoverage::Complete => match previous.value {
            PointValue::Observed(amount) => Ok(amount.scaled_units()),
            PointValue::Gap(_) => Err(DriftUnavailable::NoBaseline),
        },
        PeriodCoverage::Missing | PeriodCoverage::Unobserved => {
            Err(DriftUnavailable::PreviousPeriodGap)
        }
        PeriodCoverage::Partial => Err(DriftUnavailable::PreviousPeriodIncomplete),
    }
}

fn compare_coverage(left: &CoverageEvidence<'_>, right: &CoverageEvidence<'_>) -> Ordering {
    left.scope
        .cmp(&right.scope)
        .then_with(|| compare_period(&left.period, &right.period))
}

fn coverage_status(
    source: &[CoverageEvidence<'_>],
    scope: &TrendScope<'_>,
    period: &BillingPeriod<'_>,
) -> Option<CoverageStatus> {
    match source.binary_search_by(|item| {
        item.scope
            .cmp(scope)
            .then_with(|| compare_period(&item.period, period))
    }) {
        Ok(index) => source.get(index).map(|item| item.status),
        Err(_) => None,
    }
}

fn coverage_entry<'a>(
    coverage: &[TrendPeriodCoverage<'a>],
    scope: &TrendScope<'a>,
    index: usize,
    period: &BillingPeriod<'a>,
) -> Result<PeriodCoverage, TrendError> {
    let entry = coverage
        .get(index)
        .ok_or(TrendError::UnexpectedCoveragePeriod)?;
    if &entry.scope != scope || compare_period(&entry.period, period) != Ordering::Equal {
        return Err(TrendError::UnexpectedCoveragePeriod);
    }
    Ok(entry.status)
}

fn periods_are_adjacent(previous: &BillingPeriod<'_>, current: &BillingPeriod<'_>) -> bool {
    next_month(previous.year(), previous.month()) == Some((current.year(), current.month()))
}

fn contains_period(periods: &[BillingPeriod<'_>], target: &BillingPeriod<'_>) -> bool {
    periods
        .binary_search_by(|period| compare_period(period, target))
        .is_ok()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::period_ordering_spec(decision::period_order_code(
        left.year(),
        left.month(),
        right.year(),
        right.month(),
    )),
))]
fn compare_period(left: &BillingPeriod<'_>, right: &BillingPeriod<'_>) -> Ordering {
    match decision::period_order_code(left.year(), left.month(), right.year(), right.month()) {
        code if code < 0 => Ordering::Less,
        code if code > 0 => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[cfg(all(test, not(inventory_verus), not(flux)))]
mod tests {
    use super::*;

    fn scope() -> TrendScope<'static> {
        TrendScope::new(TrendScopeInput {
            payer_account: "123456789012",
            usage_account: Some("210987654321"),
            region: "us-east-1",
            service: "AmazonEC2",
            usage: "Compute",
            resource_id: None,
            currency: Currency::USD,
        })
    }

    #[test]
    fn collect_amounts_validates_ledger_periods_before_window_filtering()
    -> Result<(), Box<dyn std::error::Error>> {
        let dec = BillingPeriod::parse("2025-12")?;
        let jan = BillingPeriod::parse("2026-01")?;
        let amount = |period| TrendAmount {
            scope: scope(),
            period,
            amount: Money::new(7, Currency::USD),
        };
        for invalid in [
            BillingPeriod {
                raw: "2026-02",
                ..jan
            },
            BillingPeriod { raw: "", ..jan },
            BillingPeriod {
                raw: "2025-1",
                ..dec
            },
            BillingPeriod {
                raw: "2026-01",
                ..dec
            },
            BillingPeriod { year: 0, ..dec },
            BillingPeriod { month: 13, ..dec },
        ] {
            let totals = [amount(jan), amount(invalid)];
            assert_eq!(
                collect_amounts(totals.into_iter(), &[jan]),
                Err(TrendError::InvalidPeriod),
                "{invalid:?}",
            );
        }
        let totals = [amount(dec), amount(jan)];
        assert_eq!(collect_amounts(totals.into_iter(), &[jan])?, [amount(jan)]);
        Ok(())
    }

    #[test]
    fn trend_months_allow_only_valid_numeric_coordinates_or_matching_labels()
    -> Result<(), Box<dyn std::error::Error>> {
        let jan = BillingPeriod::parse("2026-01")?;
        let numeric = BillingPeriod { raw: "", ..jan };
        validate_periods(&[numeric])?;
        for invalid in [
            BillingPeriod { year: 0, ..numeric },
            BillingPeriod {
                year: 10_000,
                ..numeric
            },
            BillingPeriod {
                month: 0,
                ..numeric
            },
            BillingPeriod {
                month: 13,
                ..numeric
            },
            BillingPeriod {
                raw: "2026/01",
                ..jan
            },
            BillingPeriod {
                raw: "2025-01",
                ..jan
            },
        ] {
            assert_eq!(validate_periods(&[invalid]), Err(TrendError::InvalidPeriod));
            let evidence = [CoverageEvidence::new(
                scope(),
                invalid,
                CoverageStatus::Complete,
            )];
            assert_eq!(
                validate_coverage(&evidence, &[]),
                Err(TrendError::InvalidPeriod)
            );
        }
        Ok(())
    }

    #[test]
    fn annualization_accepts_numeric_trend_months_but_rejects_inconsistent_coverage()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::finance::annualized_cost::{
            Annualization, AnnualizationUnavailable, FxRate, ObservationWindow,
            SeriesAnnualization, SeriesUnavailable,
        };

        let jan = BillingPeriod::parse("2026-01")?;
        let numeric = BillingPeriod { raw: "", ..jan };
        let mislabeled = BillingPeriod {
            raw: "2026-02",
            ..jan
        };
        let scope = scope();
        let trend = |period, status| -> Result<CostTrend<'static>, TrendError> {
            let amounts = [TrendAmount {
                scope,
                period: jan,
                amount: Money::new(7, Currency::USD),
            }];
            let coverage = vec![TrendPeriodCoverage {
                scope,
                period,
                status,
            }];
            let series = build_series(&amounts, &[period], &coverage, &[scope], 1)?;
            Ok(CostTrend { coverage, series })
        };
        let window = ObservationWindow::new(jan, jan);
        let fx = FxRate::not_required();
        let complete = trend(numeric, PeriodCoverage::Complete)?;
        assert!(matches!(
            complete.annualize(&window, &fx),
            Annualization::Series(series) if matches!(
                series.as_slice(),
                [SeriesAnnualization::Estimate(estimate)]
                    if estimate.annualized() == Money::new(84, Currency::USD)
            )
        ));
        assert_eq!(
            complete.annualize(&ObservationWindow::new(jan, mislabeled), &fx),
            Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow),
        );
        for invalid in [
            trend(mislabeled, PeriodCoverage::Complete)?,
            trend(numeric, PeriodCoverage::Partial)?,
        ] {
            assert_eq!(
                invalid.annualize(&window, &fx),
                Annualization::Series(vec![SeriesAnnualization::Unavailable {
                    scope,
                    reason: SeriesUnavailable::IncompleteWindow,
                }]),
            );
        }
        Ok(())
    }

    #[test]
    fn period_slice_skips_earlier_rows_and_sums_signed_units_exactly()
    -> Result<(), Box<dyn std::error::Error>> {
        let jan = BillingPeriod::parse("2026-01")?;
        let feb = BillingPeriod::parse("2026-02")?;
        let mar = BillingPeriod::parse("2026-03")?;
        let before = BillingPeriod::parse("2025-12")?;
        let scope = scope();
        let amount = |period, units| TrendAmount {
            scope,
            period,
            amount: Money::new(units, Currency::USD),
        };
        let rows = [
            amount(jan, 77),
            amount(feb, i128::MIN),
            amount(feb, -1),
            amount(feb, i128::MAX),
            amount(mar, 42),
        ];
        let mut cursor = 0;
        assert_eq!(
            aggregate_period_amount(&rows, &mut cursor, rows.len(), &before, Currency::USD),
            Ok(None)
        );
        assert_eq!(cursor, 0);
        assert_eq!(
            aggregate_period_amount(&rows, &mut cursor, rows.len(), &feb, Currency::USD),
            Ok(Some(-2))
        );
        assert_eq!(cursor, 4);
        assert_eq!(
            aggregate_period_amount(&rows, &mut cursor, rows.len(), &mar, Currency::USD),
            Ok(Some(42))
        );
        assert_eq!(cursor, 5);
        Ok(())
    }
}

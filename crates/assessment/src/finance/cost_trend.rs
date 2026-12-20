use crate::finance::bill::BillReconciliation;
use crate::finance::cur_line::BillingPeriod;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverageEvidence<'a> {
    scope: TrendScope<'a>,
    period: BillingPeriod<'a>,
    status: CoverageStatus,
}

impl<'a> CoverageEvidence<'a> {
    pub const fn new(
        scope: TrendScope<'a>,
        period: BillingPeriod<'a>,
        status: CoverageStatus,
    ) -> Self {
        Self {
            scope,
            period,
            status,
        }
    }

    pub const fn scope(self) -> TrendScope<'a> {
        self.scope
    }

    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }

    pub const fn status(self) -> CoverageStatus {
        self.status
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceCoverage<'source, 'data> {
    periods: &'source [CoverageEvidence<'data>],
}

impl<'source, 'data> SourceCoverage<'source, 'data> {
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactRatio {
    numerator: i128,
    denominator: u128,
}

impl ExactRatio {
    pub const fn numerator(self) -> i128 {
        self.numerator
    }

    pub const fn denominator(self) -> u128 {
        self.denominator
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrendPoint<'a> {
    period: BillingPeriod<'a>,
    coverage: PeriodCoverage,
    value: PointValue,
    drift: Drift,
}

impl<'a> TrendPoint<'a> {
    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }

    pub const fn coverage(self) -> PeriodCoverage {
        self.coverage
    }

    pub const fn value(self) -> PointValue {
        self.value
    }

    pub const fn drift(self) -> Drift {
        self.drift
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrendScope<'a> {
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    service: &'a str,
    usage: &'a str,
    resource_id: Option<&'a str>,
    currency: Currency,
}

impl<'a> TrendScope<'a> {
    pub const fn new(
        payer_account: &'a str,
        usage_account: Option<&'a str>,
        region: &'a str,
        service: &'a str,
        usage: &'a str,
        resource_id: Option<&'a str>,
        currency: Currency,
    ) -> Self {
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

    pub const fn payer_account(self) -> &'a str {
        self.payer_account
    }

    pub const fn usage_account(self) -> Option<&'a str> {
        self.usage_account
    }

    pub const fn region(self) -> &'a str {
        self.region
    }

    pub const fn service(self) -> &'a str {
        self.service
    }

    pub const fn usage(self) -> &'a str {
        self.usage
    }

    pub const fn resource_id(self) -> Option<&'a str> {
        self.resource_id
    }

    pub const fn currency(self) -> Currency {
        self.currency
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrendSeries<'a> {
    scope: TrendScope<'a>,
    points: Vec<TrendPoint<'a>>,
}

impl<'a> TrendSeries<'a> {
    pub const fn scope(&self) -> TrendScope<'a> {
        self.scope
    }

    pub fn points(&self) -> &[TrendPoint<'a>] {
        &self.points
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrendPeriodCoverage<'a> {
    scope: TrendScope<'a>,
    period: BillingPeriod<'a>,
    status: PeriodCoverage,
}

impl<'a> TrendPeriodCoverage<'a> {
    pub const fn scope(self) -> TrendScope<'a> {
        self.scope
    }

    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }

    pub const fn status(self) -> PeriodCoverage {
        self.status
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CostTrend<'a> {
    coverage: Vec<TrendPeriodCoverage<'a>>,
    series: Vec<TrendSeries<'a>>,
}

impl<'a> CostTrend<'a> {
    pub fn coverage(&self) -> &[TrendPeriodCoverage<'a>] {
        &self.coverage
    }

    pub fn series(&self) -> &[TrendSeries<'a>] {
        &self.series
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

impl Ord for TrendAmount<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.scope
            .cmp(&other.scope)
            .then_with(|| compare_period(self.period, other.period))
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
    let mut amounts = collect_amounts(ledger, requested_periods)?;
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
        if compare_period(*previous, *current) != Ordering::Less {
            return Err(TrendError::InvalidPeriodOrder);
        }
    }
    Ok(())
}

fn collect_coverage<'a>(
    requested: &[BillingPeriod<'a>],
    source: &SourceCoverage<'_, 'a>,
) -> Result<Vec<CoverageEvidence<'a>>, TrendError> {
    if source.periods.len() > MAX_TREND_POINTS {
        return Err(TrendError::TooManyPoints);
    }
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(source.periods.len())
        .map_err(|_| TrendError::AllocationFailure)?;
    evidence.extend_from_slice(source.periods);
    if evidence
        .iter()
        .any(|item| period_index(requested, item.period).is_none())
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
            && compare_period(previous.period, current.period) == Ordering::Equal
        {
            return Err(TrendError::DuplicateCoveragePeriod);
        }
    }
    for item in coverage {
        let found = amounts
            .binary_search_by(|amount| {
                amount
                    .scope
                    .cmp(&item.scope)
                    .then_with(|| compare_period(amount.period, item.period))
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
    let mut scopes = Vec::new();
    scopes
        .try_reserve_exact(capacity)
        .map_err(|_| TrendError::AllocationFailure)?;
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
    let mut result = Vec::new();
    result
        .try_reserve_exact(output_count)
        .map_err(|_| TrendError::AllocationFailure)?;
    for scope in scopes {
        for period in requested {
            let status = match coverage_status(source, *scope, *period) {
                Some(CoverageStatus::Complete) => PeriodCoverage::Complete,
                Some(CoverageStatus::Partial) => PeriodCoverage::Partial,
                Some(CoverageStatus::Unobserved) => PeriodCoverage::Unobserved,
                None => PeriodCoverage::Missing,
            };
            result.push(TrendPeriodCoverage {
                scope: *scope,
                period: *period,
                status,
            });
        }
    }
    Ok(result)
}

fn collect_amounts<'a>(
    ledger: &BillReconciliation<'_, 'a>,
    periods: &[BillingPeriod<'a>],
) -> Result<Vec<TrendAmount<'a>>, TrendError> {
    if ledger.totals().len() > crate::finance::bill::MAX_BILL_LINES {
        return Err(TrendError::TooManyLedgerTotals);
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(ledger.totals().len())
        .map_err(|_| TrendError::AllocationFailure)?;
    for total in ledger.totals() {
        let key = total.key();
        let period = key.period();
        if period_index(periods, period).is_none() {
            continue;
        }
        result.push(TrendAmount {
            scope: TrendScope {
                payer_account: key.payer_account(),
                usage_account: key.usage_account(),
                region: key.region(),
                service: key.service(),
                usage: key.usage(),
                resource_id: key.resource_id(),
                currency: key.currency(),
            },
            period,
            amount: total.net(),
        });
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
    let mut series = Vec::new();
    series
        .try_reserve_exact(scopes.len())
        .map_err(|_| TrendError::AllocationFailure)?;
    let mut amount_start = 0usize;
    for (scope_index, scope) in scopes.iter().copied().enumerate() {
        let amount_end = scope_end(amounts, amount_start, scope)?;
        let points = build_points(
            amounts,
            amount_start,
            amount_end,
            periods,
            coverage,
            scope,
            scope_index,
        )?;
        series.push(TrendSeries { scope, points });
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
    scope: TrendScope<'_>,
) -> Result<usize, TrendError> {
    let mut end = start;
    while amounts.get(end).is_some_and(|amount| amount.scope == scope) {
        end = end.checked_add(1).ok_or(TrendError::TooManyLedgerTotals)?;
    }
    Ok(end)
}

fn build_points<'a>(
    amounts: &[TrendAmount<'a>],
    start: usize,
    end: usize,
    periods: &[BillingPeriod<'a>],
    coverage: &[TrendPeriodCoverage<'a>],
    scope: TrendScope<'a>,
    scope_index: usize,
) -> Result<Vec<TrendPoint<'a>>, TrendError> {
    let mut points = Vec::new();
    points
        .try_reserve_exact(periods.len())
        .map_err(|_| TrendError::AllocationFailure)?;
    let mut cursor = start;
    let mut previous = None;
    let mut previous_period = None;
    let mut previous_coverage = None;
    for (period_index, period) in periods.iter().copied().enumerate() {
        let total = aggregate_period_amount(amounts, &mut cursor, end, period, scope.currency)?;
        let period_coverage = coverage_entry(
            coverage,
            scope,
            scope_index,
            period_index,
            period,
            periods.len(),
        )?;
        let point = make_point(
            period,
            period_coverage.status,
            total,
            previous,
            previous_period,
            previous_coverage,
            scope.currency,
        )?;
        previous_coverage = Some(period_coverage.status);
        previous_period = Some(period);
        previous = match point.value {
            PointValue::Observed(amount) => Some(amount.scaled_units()),
            PointValue::Gap(_) => None,
        };
        points.push(point);
    }
    Ok(points)
}

fn aggregate_period_amount(
    amounts: &[TrendAmount<'_>],
    cursor: &mut usize,
    end: usize,
    period: BillingPeriod<'_>,
    currency: Currency,
) -> Result<Option<i128>, TrendError> {
    let mut total = None;
    while *cursor < end {
        let amount = amounts
            .get(*cursor)
            .ok_or(TrendError::TooManyLedgerTotals)?;
        match compare_period(amount.period, period) {
            Ordering::Less => {
                *cursor = cursor
                    .checked_add(1)
                    .ok_or(TrendError::TooManyLedgerTotals)?
            }
            Ordering::Equal => {
                if amount.amount.currency() != currency {
                    return Err(TrendError::CoverageConflict);
                }
                total = Some(match total {
                    Some(previous) => {
                        decision::checked_add_units(previous, amount.amount.scaled_units())
                            .ok_or(PriceError::Overflow)?
                    }
                    None => amount.amount.scaled_units(),
                });
                *cursor = cursor
                    .checked_add(1)
                    .ok_or(TrendError::TooManyLedgerTotals)?;
            }
            Ordering::Greater => break,
        }
    }
    Ok(total)
}

fn make_point<'a>(
    period: BillingPeriod<'a>,
    coverage: PeriodCoverage,
    total: Option<i128>,
    previous: Option<i128>,
    previous_period: Option<BillingPeriod<'a>>,
    previous_coverage: Option<PeriodCoverage>,
    currency: Currency,
) -> Result<TrendPoint<'a>, TrendError> {
    let coverage_code = decision::coverage_code(coverage);
    let arm = decision::point_value_arm(coverage_code, total.is_some());
    let value = match arm {
        decision::ARM_OBSERVED => match total {
            Some(units) => PointValue::Observed(Money::new(units, currency)),
            None => return Err(TrendError::CoverageConflict),
        },
        decision::ARM_OBSERVED_ZERO => PointValue::Observed(Money::new(0, currency)),
        decision::ARM_GAP_PARTIAL => PointValue::Gap(GapReason::IncompleteSource),
        decision::ARM_GAP_UNOBSERVED => PointValue::Gap(GapReason::UnobservedSource),
        decision::ARM_GAP_MISSING => PointValue::Gap(GapReason::MissingCoverage),
        _ => return Err(TrendError::CoverageConflict),
    };
    let drift = calculate_drift(
        period,
        value,
        coverage,
        previous,
        previous_period,
        previous_coverage,
        currency,
    )?;
    Ok(TrendPoint {
        period,
        coverage,
        value,
        drift,
    })
}

fn calculate_drift<'a>(
    period: BillingPeriod<'a>,
    value: PointValue,
    current_coverage: PeriodCoverage,
    previous: Option<i128>,
    previous_period: Option<BillingPeriod<'a>>,
    previous_coverage: Option<PeriodCoverage>,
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
    let (previous, previous_period, previous_coverage) =
        match previous_baseline(previous, previous_period, previous_coverage) {
            Ok(baseline) => baseline,
            Err(reason) => return Ok(Drift::Unavailable(reason)),
        };
    if matches!(
        previous_coverage,
        PeriodCoverage::Missing | PeriodCoverage::Unobserved
    ) {
        return Ok(Drift::Unavailable(DriftUnavailable::PreviousPeriodGap));
    }
    if previous_coverage == PeriodCoverage::Partial {
        return Ok(Drift::Unavailable(
            DriftUnavailable::PreviousPeriodIncomplete,
        ));
    }
    if !decision::drift_allowed(
        current_coverage == PeriodCoverage::Complete,
        previous_coverage == PeriodCoverage::Complete,
    ) {
        return Ok(Drift::Unavailable(
            DriftUnavailable::PreviousPeriodIncomplete,
        ));
    }
    if !periods_are_adjacent(previous_period, period) {
        return Ok(Drift::Unavailable(DriftUnavailable::NonAdjacentPeriods));
    }
    let delta = decision::checked_sub_units(current.scaled_units(), previous)
        .ok_or(PriceError::Overflow)?;
    let relative = if previous == 0 {
        RelativeDrift::ZeroBaseline
    } else {
        RelativeDrift::Exact(ExactRatio {
            numerator: delta,
            denominator: previous.unsigned_abs(),
        })
    };
    Ok(Drift::Observed {
        delta: Money::new(delta, currency),
        relative,
    })
}

fn previous_baseline<'a>(
    amount: Option<i128>,
    period: Option<BillingPeriod<'a>>,
    coverage: Option<PeriodCoverage>,
) -> Result<(i128, BillingPeriod<'a>, PeriodCoverage), DriftUnavailable> {
    let Some(amount) = amount else {
        let reason = match coverage {
            Some(PeriodCoverage::Missing | PeriodCoverage::Unobserved) => {
                DriftUnavailable::PreviousPeriodGap
            }
            Some(PeriodCoverage::Partial) => DriftUnavailable::PreviousPeriodIncomplete,
            Some(PeriodCoverage::Complete) | None => DriftUnavailable::NoBaseline,
        };
        return Err(reason);
    };
    let Some(period) = period else {
        return Err(DriftUnavailable::NoBaseline);
    };
    match coverage {
        Some(PeriodCoverage::Complete) => Ok((amount, period, PeriodCoverage::Complete)),
        Some(PeriodCoverage::Missing | PeriodCoverage::Unobserved) => {
            Err(DriftUnavailable::PreviousPeriodGap)
        }
        Some(PeriodCoverage::Partial) => Err(DriftUnavailable::PreviousPeriodIncomplete),
        None => Err(DriftUnavailable::NoBaseline),
    }
}

fn compare_coverage(left: &CoverageEvidence<'_>, right: &CoverageEvidence<'_>) -> Ordering {
    left.scope
        .cmp(&right.scope)
        .then_with(|| compare_period(left.period, right.period))
}

fn coverage_status(
    source: &[CoverageEvidence<'_>],
    scope: TrendScope<'_>,
    period: BillingPeriod<'_>,
) -> Option<CoverageStatus> {
    source
        .binary_search_by(|item| {
            item.scope
                .cmp(&scope)
                .then_with(|| compare_period(item.period, period))
        })
        .ok()
        .and_then(|index| source.get(index))
        .map(|item| item.status)
}

fn coverage_entry<'a>(
    coverage: &[TrendPeriodCoverage<'a>],
    scope: TrendScope<'a>,
    scope_index: usize,
    period_index: usize,
    period: BillingPeriod<'a>,
    period_count: usize,
) -> Result<TrendPeriodCoverage<'a>, TrendError> {
    let index = scope_index
        .checked_mul(period_count)
        .and_then(|start| start.checked_add(period_index))
        .ok_or(TrendError::TooManyPoints)?;
    let entry = coverage
        .get(index)
        .copied()
        .ok_or(TrendError::UnexpectedCoveragePeriod)?;
    if entry.scope != scope || compare_period(entry.period, period) != Ordering::Equal {
        return Err(TrendError::UnexpectedCoveragePeriod);
    }
    Ok(entry)
}

fn periods_are_adjacent(previous: BillingPeriod<'_>, current: BillingPeriod<'_>) -> bool {
    if previous.month() < 12 {
        previous.year() == current.year()
            && previous.month().checked_add(1) == Some(current.month())
    } else {
        previous.year().checked_add(1) == Some(current.year()) && current.month() == 1
    }
}

fn period_index(periods: &[BillingPeriod<'_>], target: BillingPeriod<'_>) -> Option<usize> {
    periods
        .binary_search_by(|period| compare_period(*period, target))
        .ok()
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
fn compare_period(left: BillingPeriod<'_>, right: BillingPeriod<'_>) -> Ordering {
    match decision::period_order_code(left.year(), left.month(), right.year(), right.month()) {
        code if code < 0 => Ordering::Less,
        code if code > 0 => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::finance::annualized_cost::{
    Annualization, FxRate, ObservationWindow, SeriesAnnualization, SeriesUnavailable, annualize,
};
use inventory_assessment::finance::bill::{BillFile, BillReconciliation, reconcile_bill};
use inventory_assessment::finance::cost_trend::{
    CostTrend, CoverageEvidence, CoverageStatus, Drift, DriftUnavailable, GapReason,
    PeriodCoverage, PointValue, RelativeDrift, SourceCoverage, TrendError, TrendPoint, TrendScope,
    TrendScopeInput, TrendSeries, aggregate_trend,
};
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::prices::p01::{Currency, Money};
use std::error::Error;
use std::fmt::{self, Debug};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Debug)]
enum TestError {
    Mismatch {
        context: &'static str,
        actual: String,
        expected: String,
    },
    Unexpected(&'static str),
    Arithmetic(&'static str),
}

impl fmt::Display for TestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mismatch {
                context,
                actual,
                expected,
            } => write!(formatter, "{context}: actual {actual}, expected {expected}"),
            Self::Unexpected(context) => formatter.write_str(context),
            Self::Arithmetic(context) => formatter.write_str(context),
        }
    }
}

impl Error for TestError {}

fn unexpected(context: &'static str) -> Box<dyn Error> {
    Box::new(TestError::Unexpected(context))
}

fn arithmetic(context: &'static str) -> Box<dyn Error> {
    Box::new(TestError::Arithmetic(context))
}

fn require(condition: bool, context: &'static str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(unexpected(context))
    }
}

fn require_eq<T>(actual: &T, expected: &T, context: &'static str) -> TestResult
where
    T: PartialEq + Debug + ?Sized,
{
    if actual == expected {
        Ok(())
    } else {
        Err(Box::new(TestError::Mismatch {
            context,
            actual: format!("{actual:?}"),
            expected: format!("{expected:?}"),
        }))
    }
}

fn require_error<T, E>(result: Result<T, E>, expected: E, context: &'static str) -> TestResult
where
    E: PartialEq + Debug,
{
    match result {
        Ok(_) => Err(unexpected(context)),
        Err(actual) => require_eq(&actual, &expected, context),
    }
}

fn period(value: &'static str) -> TestResult<BillingPeriod<'static>> {
    Ok(BillingPeriod::parse(value)?)
}

const SCALE: i128 = 10_000_000_000;

fn scaled(units: i128) -> TestResult<i128> {
    units
        .checked_mul(SCALE)
        .ok_or_else(|| arithmetic("fixture money scaling overflow"))
}

fn money(units: i128) -> TestResult<Money> {
    Ok(Money::new(scaled(units)?, Currency::USD))
}

fn jan() -> TestResult<BillingPeriod<'static>> {
    period("2026-01")
}

fn feb() -> TestResult<BillingPeriod<'static>> {
    period("2026-02")
}

fn mar() -> TestResult<BillingPeriod<'static>> {
    period("2026-03")
}

fn month_date(month: u8) -> TestResult<&'static str> {
    match month {
        1 => Ok("2026-01-01T00:00:00Z"),
        2 => Ok("2026-02-01T00:00:00Z"),
        3 => Ok("2026-03-01T00:00:00Z"),
        _ => Err(unexpected("fixture month outside January through March")),
    }
}

fn usage_end(month: u8) -> TestResult<&'static str> {
    match month {
        1 => Ok("2026-02-01T00:00:00Z"),
        2 => Ok("2026-03-01T00:00:00Z"),
        3 => Ok("2026-04-01T00:00:00Z"),
        _ => Err(unexpected("fixture usage end outside supported months")),
    }
}

fn row(
    number: usize,
    month: u8,
    amount: &'static str,
    resource_id: Option<&'static str>,
) -> TestResult<Cur2ExportRow<'static>> {
    Ok(Cur2ExportRow {
        row_number: number,
        line_item_type: Some(if amount.starts_with('-') {
            "Credit"
        } else {
            "Usage"
        }),
        reservation_arn: None,
        bill_billing_period_start_date: Some(month_date(month)?),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("Compute"),
        usage_start: Some(month_date(month)?),
        usage_end: Some(usage_end(month)?),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
        bedrock_model: None,
    })
}

fn scope(resource_id: Option<&'static str>) -> TrendScope<'static> {
    TrendScope::new(TrendScopeInput {
        payer_account: "123456789012",
        usage_account: Some("210987654321"),
        region: "us-east-1",
        service: "AmazonEC2",
        usage: "Compute",
        resource_id,
        currency: Currency::USD,
    })
}

fn ledger(rows: &[Cur2ExportRow<'static>]) -> TestResult<BillReconciliation<'static, 'static>> {
    let file = BillFile::ingest("aib20-cur", rows)?;
    Ok(reconcile_bill(&[file])?)
}

fn coverage_for(
    resource_id: Option<&'static str>,
    periods: &[BillingPeriod<'static>],
    statuses: &[CoverageStatus],
) -> Vec<CoverageEvidence<'static>> {
    periods
        .iter()
        .copied()
        .zip(statuses.iter().copied())
        .map(|(period, status)| CoverageEvidence::new(scope(resource_id), period, status))
        .collect()
}

fn complete_coverage(
    resource_id: Option<&'static str>,
    periods: &[BillingPeriod<'static>],
) -> Vec<CoverageEvidence<'static>> {
    coverage_for(
        resource_id,
        periods,
        &vec![CoverageStatus::Complete; periods.len()],
    )
}

fn only_series<'a, 'b>(trend: &'a CostTrend<'b>) -> TestResult<&'a TrendSeries<'b>> {
    match trend.series() {
        [series] => Ok(series),
        _ => Err(unexpected("expected exactly one trend series")),
    }
}

fn point_at<'a, 'b>(
    points: &'a [TrendPoint<'b>],
    index: usize,
    context: &'static str,
) -> TestResult<&'a TrendPoint<'b>> {
    points.get(index).ok_or_else(|| unexpected(context))
}

fn observed_units(point: &TrendPoint<'_>) -> TestResult<i128> {
    match point.value() {
        PointValue::Observed(amount) => Ok(amount.scaled_units()),
        PointValue::Gap(_) => Err(unexpected("expected an observed point, found a gap")),
    }
}

fn period_key(period: BillingPeriod<'_>) -> (u16, u8) {
    (period.year(), period.month())
}

fn check_drift_exact(point: &TrendPoint<'_>, delta: i128, denominator: u128) -> TestResult {
    let Drift::Observed {
        delta: actual_delta,
        relative,
    } = point.drift()
    else {
        return Err(unexpected("expected observed drift"));
    };
    require_eq(&actual_delta, &money(delta)?, "observed drift delta")?;
    let RelativeDrift::Exact(ratio) = relative else {
        return Err(unexpected("expected exact relative drift"));
    };
    require_eq(&ratio.numerator(), &scaled(delta)?, "exact drift numerator")?;
    let scale = u128::try_from(SCALE)?;
    let expected_denominator = denominator
        .checked_mul(scale)
        .ok_or_else(|| arithmetic("fixture drift denominator overflow"))?;
    require_eq(
        &ratio.denominator(),
        &expected_denominator,
        "exact drift denominator",
    )
}

#[test]
fn unrepresentable_drift_retains_observed_period_amounts() -> TestResult {
    let positive = "10000000000000000000000000000.0000000000";
    let negative = "-10000000000000000000000000000.0000000000";
    let rows = [row(1, 1, positive, None)?, row(2, 2, negative, None)?];
    let periods = [jan()?, feb()?];
    let trend = aggregate_trend(
        &ledger(&rows)?,
        &periods,
        &SourceCoverage::new(&complete_coverage(None, &periods)),
    )?;
    let points = only_series(&trend)?.points();
    let first = point_at(points, 0, "missing first observed point")?;
    let second = point_at(points, 1, "missing second observed point")?;
    let expected = 100_000_000_000_000_000_000_000_000_000_000_000_000_i128;
    require_eq(&observed_units(first)?, &expected, "first amount retained")?;
    require_eq(
        &observed_units(second)?,
        &-expected,
        "second amount retained",
    )?;
    require_eq(
        &second.drift(),
        &Drift::Unavailable(DriftUnavailable::Overflow),
        "only the unrepresentable delta is unavailable",
    )?;
    Ok(())
}

#[test]
fn observed_periods_yield_ordered_cost_points() -> TestResult {
    let rows = [
        row(1, 1, "10", None)?,
        row(2, 2, "-2", None)?,
        row(3, 3, "5", None)?,
    ];
    let periods = [jan()?, feb()?, mar()?];
    let trend = aggregate_trend(
        &ledger(&rows)?,
        &periods,
        &SourceCoverage::new(&complete_coverage(None, &periods)),
    )?;
    let points = only_series(&trend)?.points();
    require_eq(&points.len(), &3, "observed point count")?;
    let first = point_at(points, 0, "missing first observed point")?;
    let second = point_at(points, 1, "missing second observed point")?;
    let third = point_at(points, 2, "missing third observed point")?;
    require_eq(&first.period(), &jan()?, "first observed period")?;
    require_eq(&second.period(), &feb()?, "second observed period")?;
    require_eq(&third.period(), &mar()?, "third observed period")?;
    require(
        period_key(first.period()) < period_key(second.period()),
        "first two observed periods are not ordered",
    )?;
    require(
        period_key(second.period()) < period_key(third.period()),
        "last two observed periods are not ordered",
    )?;
    require_eq(
        &observed_units(first)?,
        &scaled(10)?,
        "first observed units",
    )?;
    require_eq(&observed_units(second)?, &scaled(-2)?, "refund units")?;
    require_eq(&observed_units(third)?, &scaled(5)?, "third observed units")?;
    require_eq(
        &first.drift(),
        &Drift::Unavailable(DriftUnavailable::NoBaseline),
        "first point baseline",
    )?;
    check_drift_exact(second, -12, 10)?;
    check_drift_exact(third, 7, 2)?;
    for point in points {
        require_eq(
            &point.coverage(),
            &PeriodCoverage::Complete,
            "observed point coverage",
        )?;
    }
    Ok(())
}

#[test]
fn complete_coverage_without_costs_yields_observed_zero() -> TestResult {
    let rows = [row(1, 1, "10", None)?];
    let periods = [jan()?, feb()?, mar()?];
    let trend = aggregate_trend(
        &ledger(&rows)?,
        &periods,
        &SourceCoverage::new(&complete_coverage(None, &periods)),
    )?;
    let points = only_series(&trend)?.points();
    let first = point_at(points, 0, "missing complete-coverage first point")?;
    let second = point_at(points, 1, "missing complete-coverage second point")?;
    let third = point_at(points, 2, "missing complete-coverage third point")?;
    require_eq(
        &first.value(),
        &PointValue::Observed(money(10)?),
        "complete-coverage first value",
    )?;
    require_eq(
        &second.coverage(),
        &PeriodCoverage::Complete,
        "zero point coverage",
    )?;
    require_eq(
        &second.value(),
        &PointValue::Observed(money(0)?),
        "second complete-coverage zero",
    )?;
    require_eq(
        &third.value(),
        &PointValue::Observed(money(0)?),
        "third complete-coverage zero",
    )
}

#[test]
fn missing_coverage_evidence_yields_missing_gap_not_zero() -> TestResult {
    let rows = [row(1, 1, "10", None)?, row(2, 3, "5", None)?];
    let periods = [jan()?, feb()?, mar()?];
    let coverage = coverage_for(
        None,
        &[jan()?, mar()?],
        &[CoverageStatus::Complete, CoverageStatus::Complete],
    );
    let trend = aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage))?;
    let points = only_series(&trend)?.points();
    let first = point_at(points, 0, "missing gap-test first point")?;
    let second = point_at(points, 1, "missing gap-test gap point")?;
    let third = point_at(points, 2, "missing gap-test recovery point")?;
    require_eq(
        &first.value(),
        &PointValue::Observed(money(10)?),
        "gap-test first value",
    )?;
    require_eq(
        &second.coverage(),
        &PeriodCoverage::Missing,
        "missing point coverage",
    )?;
    require_eq(
        &second.value(),
        &PointValue::Gap(GapReason::MissingCoverage),
        "missing point value",
    )?;
    require_eq(
        &third.value(),
        &PointValue::Observed(money(5)?),
        "gap-test recovery value",
    )?;
    let february = feb()?;
    let february_coverage = trend
        .coverage()
        .iter()
        .filter(|entry| entry.period() == february)
        .map(|entry| entry.status())
        .collect::<Vec<_>>();
    require_eq(
        &february_coverage,
        &vec![PeriodCoverage::Missing],
        "published missing coverage",
    )
}

#[test]
fn missing_coverage_with_costs_is_rejected_at_public_boundary() -> TestResult {
    let rows = [row(1, 1, "10", None)?, row(2, 2, "7", None)?];
    let periods = [jan()?, feb()?];
    let coverage = coverage_for(None, &[jan()?], &[CoverageStatus::Complete]);
    require_error(
        aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage)),
        TrendError::CoverageConflict,
        "costs in a missing-coverage period must not be published",
    )
}

#[test]
fn partial_coverage_with_costs_aggregates_then_annualization_is_incomplete() -> TestResult {
    let rows = [row(1, 1, "10", None)?, row(2, 2, "7", None)?];
    let periods = [jan()?, feb()?];
    let coverage = coverage_for(
        None,
        &periods,
        &[CoverageStatus::Complete, CoverageStatus::Partial],
    );
    let trend = aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage))?;
    let points = only_series(&trend)?.points();
    let partial = point_at(points, 1, "missing partial-coverage cost point")?;
    require_eq(
        &partial.value(),
        &PointValue::Observed(money(7)?),
        "partial-coverage cost remains observed",
    )?;
    let annualized = annualize(
        &trend,
        &ObservationWindow::new(jan()?, feb()?),
        &FxRate::not_required(),
    );
    let Annualization::Series(series) = &annualized else {
        return Err(unexpected(
            "partial-coverage trend must annualize through series",
        ));
    };
    let [SeriesAnnualization::Unavailable { reason, .. }] = series.as_slice() else {
        return Err(unexpected("partial-coverage window published an estimate"));
    };
    require_eq(
        reason,
        &SeriesUnavailable::IncompleteWindow,
        "partial-coverage annualization reason",
    )
}

#[test]
fn zero_net_missing_coverage_with_present_total_is_rejected() -> TestResult {
    let rows = [
        row(1, 1, "10", None)?,
        row(2, 2, "10", None)?,
        row(3, 2, "-10", None)?,
    ];
    let periods = [jan()?, feb()?];
    let coverage = coverage_for(None, &[jan()?], &[CoverageStatus::Complete]);
    require_error(
        aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage)),
        TrendError::CoverageConflict,
        "a present zero-net total in missing coverage must reject",
    )
}

#[test]
fn partial_coverage_without_costs_is_gap_and_later_complete_period_recovers() -> TestResult {
    let rows = [row(1, 1, "10", None)?, row(2, 3, "5", None)?];
    let periods = [jan()?, feb()?, mar()?];
    let coverage = coverage_for(
        None,
        &periods,
        &[
            CoverageStatus::Complete,
            CoverageStatus::Partial,
            CoverageStatus::Complete,
        ],
    );
    let trend = aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage))?;
    let points = only_series(&trend)?.points();
    let partial = point_at(points, 1, "missing partial-coverage gap point")?;
    let recovered = point_at(points, 2, "missing partial-coverage recovery point")?;
    require_eq(
        &partial.value(),
        &PointValue::Gap(GapReason::IncompleteSource),
        "partial-coverage gap",
    )?;
    require_eq(
        &recovered.value(),
        &PointValue::Observed(money(5)?),
        "partial-coverage recovery value",
    )?;
    require_eq(
        &recovered.drift(),
        &Drift::Unavailable(DriftUnavailable::PreviousPeriodIncomplete),
        "partial-coverage recovery drift",
    )
}

#[test]
fn unobserved_coverage_with_costs_is_rejected_not_success() -> TestResult {
    let rows = [row(1, 1, "10", None)?, row(2, 2, "7", None)?];
    let periods = [jan()?, feb()?];
    let coverage = coverage_for(
        None,
        &periods,
        &[CoverageStatus::Complete, CoverageStatus::Unobserved],
    );
    require_error(
        aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage)),
        TrendError::CoverageConflict,
        "unobserved period with costs must reject",
    )
}

#[test]
fn adverse_run_after_valid_run_has_no_stale_result() -> TestResult {
    let rows = [row(1, 1, "10", None)?, row(2, 3, "5", None)?];
    let valid_ledger = ledger(&rows)?;
    let periods = [jan()?, feb()?, mar()?];
    let window = ObservationWindow::new(jan()?, mar()?);
    let valid = aggregate_trend(
        &valid_ledger,
        &periods,
        &SourceCoverage::new(&complete_coverage(None, &periods)),
    )?;
    let valid_annualized = valid.annualize(&window, &FxRate::not_required());
    let Annualization::Series(valid_series) = &valid_annualized else {
        return Err(unexpected("valid trend must annualize through series"));
    };
    let [SeriesAnnualization::Estimate(valid_estimate)] = valid_series.as_slice() else {
        return Err(unexpected("expected one valid annualized estimate"));
    };
    require_eq(
        &valid_estimate.source_total(),
        &money(15)?,
        "valid annualized source total",
    )?;
    require_eq(
        &valid_estimate.annualized(),
        &money(60)?,
        "valid annualized amount",
    )?;
    require_eq(&valid_estimate.months(), &3, "valid annualized months")?;

    let degraded_coverage = coverage_for(
        None,
        &[jan()?, mar()?],
        &[CoverageStatus::Complete, CoverageStatus::Complete],
    );
    let degraded = aggregate_trend(
        &valid_ledger,
        &periods,
        &SourceCoverage::new(&degraded_coverage),
    )?;
    let degraded_points = only_series(&degraded)?.points();
    let degraded_gap = point_at(degraded_points, 1, "missing degraded gap point")?;
    require_eq(
        &degraded_gap.value(),
        &PointValue::Gap(GapReason::MissingCoverage),
        "degraded gap value",
    )?;
    let degraded_annualized = annualize(&degraded, &window, &FxRate::not_required());
    let Annualization::Series(degraded_series) = &degraded_annualized else {
        return Err(unexpected("degraded trend must annualize through series"));
    };
    let [SeriesAnnualization::Unavailable { reason, .. }] = degraded_series.as_slice() else {
        return Err(unexpected("degraded window published a stale estimate"));
    };
    require_eq(
        reason,
        &SeriesUnavailable::IncompleteWindow,
        "degraded annualization reason",
    )
}

#[test]
fn negative_refund_period_preserves_signed_total_through_boundary() -> TestResult {
    let rows = [
        row(1, 1, "10", None)?,
        row(2, 2, "-2", None)?,
        row(3, 3, "-2", None)?,
    ];
    let periods = [jan()?, feb()?, mar()?];
    let trend = aggregate_trend(
        &ledger(&rows)?,
        &periods,
        &SourceCoverage::new(&complete_coverage(None, &periods)),
    )?;
    let points = only_series(&trend)?.points();
    let february = point_at(points, 1, "missing signed February point")?;
    let march = point_at(points, 2, "missing signed March point")?;
    require_eq(
        &february.value(),
        &PointValue::Observed(money(-2)?),
        "signed February value",
    )?;
    require_eq(
        &march.value(),
        &PointValue::Observed(money(-2)?),
        "signed March value",
    )?;
    check_drift_exact(february, -12, 10)?;
    check_drift_exact(march, 0, 2)?;
    let annualized = trend.annualize(
        &ObservationWindow::new(jan()?, mar()?),
        &FxRate::not_required(),
    );
    let Annualization::Series(series) = &annualized else {
        return Err(unexpected("signed trend must annualize through series"));
    };
    let [SeriesAnnualization::Estimate(estimate)] = series.as_slice() else {
        return Err(unexpected("expected one signed annualized estimate"));
    };
    require_eq(
        &estimate.source_total(),
        &money(6)?,
        "signed annualized source total",
    )?;
    require_eq(
        &estimate.annualized(),
        &money(24)?,
        "signed annualized amount",
    )
}

#[test]
fn unallocated_lines_keep_their_own_ordered_scope() -> TestResult {
    let rows = [
        row(1, 1, "10", None)?,
        row(2, 1, "4", Some("i-001"))?,
        row(3, 2, "6", None)?,
    ];
    let periods = [jan()?, feb()?];
    let mut coverage = complete_coverage(None, &periods);
    coverage.extend(complete_coverage(Some("i-001"), &periods));
    let trend = aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage))?;
    require_eq(&trend.series().len(), &2, "allocated series count")?;
    let unallocated = trend
        .series()
        .iter()
        .find(|series| series.scope().resource_id().is_none())
        .ok_or_else(|| unexpected("unallocated scope not retained"))?;
    let allocated = trend
        .series()
        .iter()
        .find(|series| series.scope().resource_id() == Some("i-001"))
        .ok_or_else(|| unexpected("resource scope not retained"))?;
    let unallocated_points = unallocated.points();
    let allocated_points = allocated.points();
    require_eq(
        &observed_units(point_at(
            unallocated_points,
            0,
            "missing unallocated January point",
        )?)?,
        &scaled(10)?,
        "unallocated January units",
    )?;
    require_eq(
        &observed_units(point_at(
            unallocated_points,
            1,
            "missing unallocated February point",
        )?)?,
        &scaled(6)?,
        "unallocated February units",
    )?;
    require_eq(
        &observed_units(point_at(
            allocated_points,
            0,
            "missing allocated January point",
        )?)?,
        &scaled(4)?,
        "allocated January units",
    )?;
    require_eq(
        &observed_units(point_at(
            allocated_points,
            1,
            "missing allocated February point",
        )?)?,
        &0,
        "allocated February units",
    )?;
    for series in trend.series() {
        let points = series.points();
        require_eq(&points.len(), &2, "per-scope point count")?;
        require_eq(
            &point_at(points, 0, "missing scope January point")?.period(),
            &jan()?,
            "scope January period",
        )?;
        require_eq(
            &point_at(points, 1, "missing scope February point")?.period(),
            &feb()?,
            "scope February period",
        )?;
    }
    Ok(())
}

#[test]
fn unsorted_requested_periods_are_rejected() -> TestResult {
    let rows = [row(1, 1, "10", None)?];
    let periods = [mar()?, jan()?, feb()?];
    let coverage = complete_coverage(None, &periods);
    require_error(
        aggregate_trend(&ledger(&rows)?, &periods, &SourceCoverage::new(&coverage)),
        TrendError::InvalidPeriodOrder,
        "unsorted periods must reject",
    )
}

#[test]
fn coverage_outside_requested_window_is_rejected() -> TestResult {
    let rows = [row(1, 1, "10", None)?];
    let coverage = coverage_for(
        None,
        &[jan()?, period("2026-05")?],
        &[CoverageStatus::Complete, CoverageStatus::Complete],
    );
    require_error(
        aggregate_trend(&ledger(&rows)?, &[jan()?], &SourceCoverage::new(&coverage)),
        TrendError::UnexpectedCoveragePeriod,
        "coverage outside window must reject",
    )
}

#[test]
fn duplicate_coverage_for_scope_and_period_is_rejected() -> TestResult {
    let rows = [row(1, 1, "10", None)?];
    let coverage = coverage_for(
        None,
        &[jan()?, jan()?],
        &[CoverageStatus::Complete, CoverageStatus::Complete],
    );
    require_error(
        aggregate_trend(&ledger(&rows)?, &[jan()?], &SourceCoverage::new(&coverage)),
        TrendError::DuplicateCoveragePeriod,
        "duplicate coverage must reject",
    )
}

#[test]
fn caller_trend_periods_require_canonical_month_identity() -> TestResult {
    let rows = [row(1, 1, "10", None)?];
    let bill = ledger(&rows)?;
    let canonical = jan()?;
    let canonical_coverage = complete_coverage(None, &[canonical]);
    let mut raw_mismatch = canonical;
    raw_mismatch.raw = "2026-02";
    let mut year_mismatch = canonical;
    year_mismatch.year = 2027;
    let mut month_mismatch = canonical;
    month_mismatch.month = 2;
    let mut invalid_month = canonical;
    invalid_month.month = 13;
    let mut invalid_year = canonical;
    invalid_year.year = 0;
    let mut unlabeled_invalid_month = invalid_month;
    unlabeled_invalid_month.raw = "";
    let mut unlabeled_invalid_year = invalid_year;
    unlabeled_invalid_year.raw = "";
    for invalid in [
        raw_mismatch,
        year_mismatch,
        month_mismatch,
        invalid_month,
        invalid_year,
        unlabeled_invalid_month,
        unlabeled_invalid_year,
    ] {
        let evidence = complete_coverage(None, &[invalid]);
        require_error(
            aggregate_trend(&bill, &[invalid], &SourceCoverage::new(&evidence)),
            TrendError::InvalidPeriod,
            "malformed requested month must reject",
        )?;
        let expected = if period_key(invalid) == period_key(canonical) {
            TrendError::InvalidPeriod
        } else {
            TrendError::UnexpectedCoveragePeriod
        };
        require_error(
            aggregate_trend(&bill, &[canonical], &SourceCoverage::new(&evidence)),
            expected,
            "malformed coverage month must reject",
        )?;
    }
    let trend = aggregate_trend(
        &bill,
        &[canonical],
        &SourceCoverage::new(&canonical_coverage),
    )?;
    let point = point_at(only_series(&trend)?.points(), 0, "expected one point")?;
    require_eq(&point.period(), &canonical, "canonical month retained")?;
    require_eq(
        &observed_units(point)?,
        &scaled(10)?,
        "canonical cost retained",
    )
}

#[test]
fn unlabeled_requested_months_are_accepted_when_the_month_is_valid() -> TestResult {
    let rows = [row(1, 1, "10", None)?];
    let bill = ledger(&rows)?;
    let canonical = jan()?;
    let mut unlabeled = canonical;
    unlabeled.raw = "";
    let coverage = complete_coverage(None, &[canonical]);
    let trend = aggregate_trend(&bill, &[unlabeled], &SourceCoverage::new(&coverage))?;
    let point = point_at(only_series(&trend)?.points(), 0, "expected one point")?;
    require_eq(
        &observed_units(point)?,
        &scaled(10)?,
        "January cost retained",
    )
}

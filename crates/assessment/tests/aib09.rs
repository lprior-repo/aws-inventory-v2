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

use inventory_assessment::finance::cost_explorer_adapter::{
    CeDimension, CeGroup, CeMetric, CeMetricAmount, CeRawPeriod, CeResponse, CeResultByTime,
};
use inventory_assessment::finance::cost_explorer_query::{
    RequestedMonthRange, consume_cost_explorer_response,
};
use inventory_assessment::finance::cost_reconciliation::{
    ComparisonPeriod, ComparisonPolicy, ComparisonScope, IncomparableReason, IncompleteReason,
    Reconciliation, ReconciliationRequest, SourceCoverage, SourcePrecision, ToleranceResult,
    decide_delta, reconcile_cur_and_cost_explorer,
};
use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, Cur2Line, adapt_cur2_row};
use inventory_assessment::prices::p01::{Currency, Money, PriceDate};
use std::error::Error;

const PAYER: &str = "123456789012";
const ACCOUNT: &str = "210987654321";
const SOURCE: &str = "aib09-test-source";

fn scope(
    account: &'static str,
    currency: Currency,
) -> Result<ComparisonScope<'static>, Box<dyn Error>> {
    Ok(ComparisonScope::new(
        PAYER,
        account,
        ComparisonPeriod::new(2026, 1)?,
        CeMetric::UnblendedCost,
        currency,
    )?)
}

fn policy(digits: u8, tolerance: i128) -> Result<ComparisonPolicy, Box<dyn Error>> {
    Ok(ComparisonPolicy::new(
        Money::new(tolerance, Currency::USD),
        digits,
    )?)
}

fn cur_line<'a>(account: &'a str, amount: &'a str) -> Result<Cur2Line<'a>, Box<dyn Error>> {
    let row = Cur2ExportRow {
        row_number: 1,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some(PAYER),
        usage_account: Some(account),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-03T00:00:00Z"),
        usage_end: Some("2026-01-03T01:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: None,

        bedrock_model: None,
    };
    Ok(adapt_cur2_row(&row)?)
}

fn reconcile_group<'a>(
    lines: &[Cur2Line<'a>],
    dimensions: &[CeDimension<'a>],
    account: &'a str,
    amount: &'a str,
    currency: &'a str,
    estimated: bool,
    next_page_token: Option<&'a str>,
    cur_scope: ComparisonScope<'a>,
    ce_scope: ComparisonScope<'a>,
    cur_coverage: SourceCoverage,
    cur_precision: SourcePrecision,
    ce_precision: SourcePrecision,
    policy: ComparisonPolicy,
) -> Result<Reconciliation, Box<dyn Error>> {
    let metrics = [CeMetricAmount {
        name: "UnblendedCost",
        amount: Some(amount),
        unit: Some(currency),
    }];
    let keys = [account];
    let groups = [CeGroup {
        keys: &keys,
        metrics: &metrics,
    }];
    reconcile_observation(
        lines,
        dimensions,
        &groups,
        estimated,
        next_page_token,
        cur_scope,
        ce_scope,
        cur_coverage,
        cur_precision,
        ce_precision,
        policy,
        january_range()?,
    )
}

fn reconcile_empty<'a>(
    lines: &[Cur2Line<'a>],
    dimensions: &[CeDimension<'a>],
    cur_scope: ComparisonScope<'a>,
    ce_scope: ComparisonScope<'a>,
    cur_coverage: SourceCoverage,
    policy: ComparisonPolicy,
) -> Result<Reconciliation, Box<dyn Error>> {
    let groups: [CeGroup<'_>; 0] = [];
    reconcile_observation(
        lines,
        dimensions,
        &groups,
        false,
        None,
        cur_scope,
        ce_scope,
        cur_coverage,
        SourcePrecision::exact(),
        SourcePrecision::exact(),
        policy,
        january_range()?,
    )
}

fn reconcile_observation(
    lines: &[Cur2Line<'_>],
    dimensions: &[CeDimension<'_>],
    groups: &[CeGroup<'_>],
    estimated: bool,
    next_page_token: Option<&str>,
    cur_scope: ComparisonScope<'_>,
    ce_scope: ComparisonScope<'_>,
    cur_coverage: SourceCoverage,
    cur_precision: SourcePrecision,
    ce_precision: SourcePrecision,
    policy: ComparisonPolicy,
    requested_range: RequestedMonthRange,
) -> Result<Reconciliation, Box<dyn Error>> {
    let periods = [CeResultByTime {
        period: CeRawPeriod {
            start: Some("2026-01-01"),
            end: Some("2026-02-01"),
        },
        groups,
        estimated,
    }];
    let response = CeResponse {
        source_id: SOURCE,
        results_by_time: &periods,
        next_page_token,
    };
    let query = consume_cost_explorer_response(
        &response,
        dimensions,
        CeMetric::UnblendedCost,
        requested_range,
    )
    .map_err(|error| std::io::Error::other(error.to_string()))?;
    let request = ReconciliationRequest::new(
        cur_scope,
        ce_scope,
        cur_coverage,
        cur_precision,
        ce_precision,
        policy,
    );
    Ok(reconcile_cur_and_cost_explorer(lines, &query, request)?)
}

fn january_range() -> Result<RequestedMonthRange, Box<dyn Error>> {
    Ok(RequestedMonthRange::new(
        PriceDate::new(2026, 1, 1)?,
        PriceDate::new(2026, 2, 1)?,
    )?)
}

fn dimensions() -> Result<[CeDimension<'static>; 1], Box<dyn Error>> {
    Ok([CeDimension::parse("LINKED_ACCOUNT")?])
}

fn exact() -> SourcePrecision {
    SourcePrecision::exact()
}

#[test]
fn matching_totals_and_signed_delta_flow_through_the_production_consumer()
-> Result<(), Box<dyn Error>> {
    let dimensions = dimensions()?;
    let first = cur_line(ACCOUNT, "60")?;
    let second = cur_line(ACCOUNT, "40")?;
    let lines = [first, second];
    let matched = reconcile_group(
        &lines,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert_eq!(
        matched,
        Reconciliation::Comparable {
            delta: Money::new(0, Currency::USD),
            tolerance: Money::new(0, Currency::USD),
            tolerance_result: ToleranceResult::Within,
        }
    );

    let positive = reconcile_group(
        &lines,
        &dimensions,
        ACCOUNT,
        "98",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(positive, Reconciliation::Comparable { delta, .. }
        if delta == Money::new(20_000_000_000, Currency::USD)));

    let reverse = [cur_line(ACCOUNT, "98")?];
    let negative = reconcile_group(
        &reverse,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(negative, Reconciliation::Comparable { delta, .. }
        if delta == Money::new(-20_000_000_000, Currency::USD)));
    Ok(())
}

#[test]
fn mismatched_scope_cannot_reuse_prior_success_and_a_fresh_call_recovers()
-> Result<(), Box<dyn Error>> {
    let dimensions = dimensions()?;
    let line = [cur_line(ACCOUNT, "100")?];
    let good = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(good, Reconciliation::Comparable { delta, .. }
        if delta == Money::new(0, Currency::USD)));

    let rejected = reconcile_group(
        &line,
        &dimensions,
        "999999999999",
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert_eq!(
        rejected,
        Reconciliation::Incomparable(IncomparableReason::ScopeMismatch)
    );

    let recovered = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert_eq!(recovered, good);
    Ok(())
}

#[test]
fn absent_period_and_partial_sources_remain_incomplete_not_zero() -> Result<(), Box<dyn Error>> {
    let dimensions = dimensions()?;
    let line = [cur_line(ACCOUNT, "100")?];
    let absent = reconcile_empty(
        &line,
        &dimensions,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        policy(10, 0)?,
    )?;
    assert!(matches!(absent, Reconciliation::Incomplete {
        reason: IncompleteReason::CostExplorerPeriodUnobserved,
        cur_amount: Some(cur_amount), ce_amount: None, observed_delta: None,
    } if cur_amount == Money::new(1_000_000_000_000, Currency::USD)));

    let partial_ce = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "98",
        "USD",
        false,
        Some("next"),
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(partial_ce, Reconciliation::Incomplete {
        reason: IncompleteReason::CostExplorerCoverage,
        observed_delta: Some(delta), ..
    } if delta == Money::new(20_000_000_000, Currency::USD)));

    let partial_cur = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Partial,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(partial_cur, Reconciliation::Incomplete {
        reason: IncompleteReason::CurCoverage,
        observed_delta: Some(delta), ..
    } if delta == Money::new(0, Currency::USD)));

    let partial_without_ce = reconcile_empty(
        &line,
        &dimensions,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Partial,
        policy(10, 0)?,
    )?;
    assert!(matches!(partial_without_ce, Reconciliation::Incomplete {
        reason: IncompleteReason::CurCoverage,
        cur_amount: Some(cur_amount), ce_amount: None, observed_delta: None,
    } if cur_amount == Money::new(1_000_000_000_000, Currency::USD)));

    let empty_cur: [Cur2Line<'_>; 0] = [];
    let partial_without_rows = reconcile_empty(
        &empty_cur,
        &dimensions,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Partial,
        policy(10, 0)?,
    )?;
    assert!(matches!(
        partial_without_rows,
        Reconciliation::Incomplete {
            reason: IncompleteReason::CurCoverage,
            cur_amount: None,
            ce_amount: None,
            observed_delta: None,
        }
    ));

    let empty_cur_against_ce = reconcile_group(
        &empty_cur,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(empty_cur_against_ce, Reconciliation::Comparable {
        delta, tolerance_result: ToleranceResult::Exceeded, ..
    } if delta == Money::new(-1_000_000_000_000, Currency::USD)));

    let observed_empty = reconcile_empty(
        &empty_cur,
        &dimensions,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        policy(10, 0)?,
    )?;
    assert!(matches!(observed_empty, Reconciliation::Incomplete {
        reason: IncompleteReason::CostExplorerPeriodUnobserved,
        cur_amount: Some(cur_amount), ce_amount: None, observed_delta: None,
    } if cur_amount == Money::new(0, Currency::USD)));
    let missing_cur = reconcile_empty(
        &empty_cur,
        &dimensions,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Unobserved,
        policy(10, 0)?,
    )?;
    assert!(matches!(
        missing_cur,
        Reconciliation::Incomplete {
            reason: IncompleteReason::CurCoverage,
            cur_amount: None,
            ..
        }
    ));
    Ok(())
}

#[test]
fn zero_row_eur_scope_against_usd_scope_is_incomparable() -> Result<(), Box<dyn Error>> {
    let line = [cur_line(ACCOUNT, "100")?];
    let empty_eur = reconcile_empty(
        &line,
        &[],
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::EUR)?,
        SourceCoverage::Complete,
        policy(10, 0)?,
    )?;
    let expected = Reconciliation::Incomparable(IncomparableReason::CurrencyMismatch);
    if empty_eur != expected {
        return Err(format!("expected {expected:?}, got {empty_eur:?}").into());
    }
    Ok(())
}

#[test]
fn missing_requested_months_remain_incomplete_with_observed_delta() -> Result<(), Box<dyn Error>> {
    let dimensions = dimensions()?;
    let line = [cur_line(ACCOUNT, "100")?];
    let metrics = [CeMetricAmount {
        name: "UnblendedCost",
        amount: Some("98"),
        unit: Some("USD"),
    }];
    let keys = [ACCOUNT];
    let groups = [CeGroup {
        keys: &keys,
        metrics: &metrics,
    }];
    let requested =
        RequestedMonthRange::new(PriceDate::new(2026, 1, 1)?, PriceDate::new(2026, 3, 1)?)?;
    let result = reconcile_observation(
        &line,
        &dimensions,
        &groups,
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
        requested,
    )?;
    assert!(matches!(result, Reconciliation::Incomplete {
        reason: IncompleteReason::CostExplorerCoverage,
        observed_delta: Some(delta), ..
    } if delta == Money::new(20_000_000_000, Currency::USD)));
    Ok(())
}
#[test]
fn partial_ce_scope_absence_reports_coverage_and_partial_cur_precision_wins()
-> Result<(), Box<dyn Error>> {
    let dimensions = dimensions()?;
    let line = [cur_line(ACCOUNT, "1.0000000001")?];
    let partial_missing_account = reconcile_group(
        &line,
        &dimensions,
        "999999999999",
        "2",
        "USD",
        false,
        Some("next"),
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(
        partial_missing_account,
        Reconciliation::Incomplete {
            reason: IncompleteReason::CostExplorerCoverage,
            ..
        }
    ));

    let partial_cur_with_excess_precision = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "1.0000000000",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Partial,
        exact(),
        exact(),
        policy(0, 0)?,
    )?;
    assert_eq!(
        partial_cur_with_excess_precision,
        Reconciliation::Incomparable(IncomparableReason::PrecisionMismatch),
    );
    Ok(())
}

#[test]
fn precision_currency_estimates_and_tolerance_boundaries_are_explicit() -> Result<(), Box<dyn Error>>
{
    let dimensions = dimensions()?;
    let line = [cur_line(ACCOUNT, "100.00")?];
    let at_tolerance = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "99.99",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(2, 100_000_000)?,
    )?;
    assert!(matches!(at_tolerance, Reconciliation::Comparable {
        delta, tolerance_result: ToleranceResult::Within, ..
    } if delta == Money::new(100_000_000, Currency::USD)));

    let beyond = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "99.98",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(2, 100_000_000)?,
    )?;
    assert!(matches!(
        beyond,
        Reconciliation::Comparable {
            tolerance_result: ToleranceResult::Exceeded,
            ..
        }
    ));

    let excessive_precision = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "99.9999999999",
        "USD",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(2, 100_000_000)?,
    )?;
    assert_eq!(
        excessive_precision,
        Reconciliation::Incomparable(IncomparableReason::PrecisionMismatch)
    );

    let wrong_currency = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "100",
        "EUR",
        false,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert_eq!(
        wrong_currency,
        Reconciliation::Incomparable(IncomparableReason::CurrencyMismatch)
    );

    let estimate = reconcile_group(
        &line,
        &dimensions,
        ACCOUNT,
        "100",
        "USD",
        true,
        None,
        scope(ACCOUNT, Currency::USD)?,
        scope(ACCOUNT, Currency::USD)?,
        SourceCoverage::Complete,
        exact(),
        exact(),
        policy(10, 0)?,
    )?;
    assert!(matches!(
        estimate,
        Reconciliation::Incomplete {
            reason: IncompleteReason::CostExplorerEstimated,
            ..
        }
    ));

    assert!(ComparisonPolicy::new(Money::new(0, Currency::USD), 11).is_err());
    assert!(ComparisonPolicy::new(Money::new(-1, Currency::USD), 10).is_err());
    assert!(SourcePrecision::new(11).is_err());
    Ok(())
}

#[test]
fn delta_decision_handles_signed_extremes_and_overflow_without_absolute_value() {
    let positive = decide_delta(1_000_000_000_000, 980_000_000_000, 0);
    assert!(matches!(positive, Ok(value)
        if value.delta() == 20_000_000_000 && !value.within_tolerance()));
    let negative = decide_delta(i128::MIN, 0, i128::MAX);
    assert!(matches!(negative, Ok(value)
        if value.delta() == i128::MIN && !value.within_tolerance()));
    assert!(matches!(
        decide_delta(i128::MAX, i128::MIN, 0),
        Err(inventory_assessment::finance::cost_reconciliation::DeltaError::Overflow)
    ));
    assert!(matches!(
        decide_delta(0, 0, -1),
        Err(inventory_assessment::finance::cost_reconciliation::DeltaError::NegativeTolerance)
    ));
}

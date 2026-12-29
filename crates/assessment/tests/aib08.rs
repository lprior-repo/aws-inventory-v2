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
    CeDimension, CeError, CeGroup, CeMetric, CeMetricAmount, CeRawPeriod, CeResponse,
    CeResultByTime, CoverageStatus, DimensionKind, GroupField, MAX_CE_AMOUNT_BYTES,
    MAX_CE_DIMENSIONS, MAX_CE_GROUPS_PER_PERIOD, MAX_CE_METRICS_PER_GROUP, MAX_CE_PERIODS,
    adapt_ce_response,
};
use inventory_assessment::finance::cost_explorer_query::{
    CostExplorerQuery, PageCoverage, QueryError, RangeCoverage, RequestedMonthRange,
    RequestedRangeError, consume_cost_explorer_response,
};
use inventory_assessment::prices::p01::{PriceDate, PriceError};
use num_bigint::BigInt;
use proptest::prelude::*;
use std::error::Error;

const SOURCE: &str = "cost-explorer/query-17";

fn dimensions() -> Result<
    [CeDimension<'static>; 2],
    inventory_assessment::finance::cost_explorer_adapter::CeDimensionError,
> {
    Ok([
        CeDimension::parse("SERVICE")?,
        CeDimension::parse("REGION")?,
    ])
}

fn response<'a>(
    periods: &'a [CeResultByTime<'a>],
    next_page_token: Option<&'a str>,
) -> CeResponse<'a> {
    CeResponse {
        source_id: SOURCE,
        results_by_time: periods,
        next_page_token,
    }
}

fn observe<'a>(
    periods: &'a [CeResultByTime<'a>],
    dimensions: &'a [CeDimension<'a>],
    next_page_token: Option<&'a str>,
) -> Result<inventory_assessment::finance::cost_explorer_adapter::CeObservation<'a>, String> {
    adapt_ce_response(
        &response(periods, next_page_token),
        dimensions,
        CeMetric::UnblendedCost,
    )
    .map_err(|error| error.to_string())
}

fn period<'a>(groups: &'a [CeGroup<'a>], estimated: bool) -> CeResultByTime<'a> {
    CeResultByTime {
        period: CeRawPeriod {
            start: Some("2026-01-01"),
            end: Some("2026-02-01"),
        },
        groups,
        estimated,
    }
}

fn period_in_month<'a>(groups: &'a [CeGroup<'a>], month: usize) -> CeResultByTime<'a> {
    let (start, end) = match month {
        0 => ("2026-01-01", "2026-02-01"),
        1 => ("2026-02-01", "2026-03-01"),
        2 => ("2026-03-01", "2026-04-01"),
        3 => ("2026-04-01", "2026-05-01"),
        4 => ("2026-05-01", "2026-06-01"),
        5 => ("2026-06-01", "2026-07-01"),
        6 => ("2026-07-01", "2026-08-01"),
        7 => ("2026-08-01", "2026-09-01"),
        8 => ("2026-09-01", "2026-10-01"),
        9 => ("2026-10-01", "2026-11-01"),
        10 => ("2026-11-01", "2026-12-01"),
        _ => ("2026-12-01", "2027-01-01"),
    };
    CeResultByTime {
        period: CeRawPeriod {
            start: Some(start),
            end: Some(end),
        },
        groups,
        estimated: false,
    }
}

fn metric<'a>(amount: &'a str, unit: &'a str) -> CeMetricAmount<'a> {
    CeMetricAmount {
        name: "UnblendedCost",
        amount: Some(amount),
        unit: Some(unit),
    }
}

fn group<'a>(keys: &'a [&'a str], metrics: &'a [CeMetricAmount<'a>]) -> CeGroup<'a> {
    CeGroup { keys, metrics }
}

#[test]
fn grouped_production_consumer_preserves_period_dimensions_order_amount_and_provenance()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let keys_a = ["EC2", "us-east-1"];
    let keys_b = ["S3", "eu-west-1"];
    let metric_a = [metric("1.2345678901", "USD")];
    let metric_b = [metric("-0.0000000001", "USD")];
    let groups = [
        CeGroup {
            keys: &keys_a,
            metrics: &metric_a,
        },
        CeGroup {
            keys: &keys_b,
            metrics: &metric_b,
        },
    ];
    let periods = [period(&groups, false)];
    let observed = observe(&periods, &dims, None)?;
    assert_eq!(observed.points().len(), 2);
    let first = observed
        .points()
        .first()
        .copied()
        .ok_or("missing first point")?;
    let second = observed
        .points()
        .get(1)
        .copied()
        .ok_or("missing second point")?;
    assert_eq!(first.period().start().year(), 2026);
    assert_eq!(first.period().start().month(), 1);
    assert_eq!(first.period().end().day(), 1);
    let first_dimension = first
        .key()
        .dimensions()
        .first()
        .copied()
        .ok_or("missing first dimension")?;
    let second_dimension = first
        .key()
        .dimensions()
        .get(1)
        .copied()
        .ok_or("missing second dimension")?;
    assert_eq!(first_dimension.kind(), DimensionKind::Service);
    assert_eq!(second_dimension.kind(), DimensionKind::Region);
    assert_eq!(
        first.key().ordered().collect::<Vec<_>>(),
        vec![(first_dimension, "EC2"), (second_dimension, "us-east-1"),]
    );
    assert_eq!(first.amount().scaled_units(), 12_345_678_901);
    assert_eq!(second.key().values(), &["S3", "eu-west-1"]);
    assert_eq!(second.amount().scaled_units(), -1);
    assert_eq!(first.provenance().source_id(), SOURCE);
    assert_eq!(
        (
            first.provenance().period_index(),
            first.provenance().group_index()
        ),
        (0, 0)
    );
    assert_eq!(
        observed.coverage().status(),
        CoverageStatus::ResponseComplete
    );
    assert_eq!(observed.coverage().groups_observed(), 2);
    assert_eq!(first.metric(), CeMetric::UnblendedCost);
    Ok(())
}

#[test]
fn empty_result_is_observed_empty_and_partial_pages_are_not_marked_complete()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let empty: [CeResultByTime<'_>; 0] = [];
    let observed = observe(&empty, &dims, None)?;
    assert!(observed.points().is_empty());
    assert_eq!(observed.coverage().periods_observed(), 0);
    assert_eq!(observed.coverage().status(), CoverageStatus::ObservedEmpty);

    let one_metric = [metric("0", "USD")];
    let groups = [group(&["EC2", "us-east-1"], &one_metric)];
    let periods = [period(&groups, true)];
    let partial = observe(&periods, &dims, Some("next-page"))?;
    assert_eq!(partial.coverage().status(), CoverageStatus::Partial);
    assert_eq!(partial.coverage().estimated_periods(), 1);
    let partial_point = partial.points().first().ok_or("missing estimated point")?;
    assert_eq!(partial_point.amount().scaled_units(), 0);
    assert!(partial_point.estimated());
    Ok(())
}

#[test]
fn malformed_amount_after_success_has_provenance_and_later_call_recovers()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let valid_metric = [metric("1", "USD")];
    let valid_groups = [group(&["EC2", "us-east-1"], &valid_metric)];
    let valid_periods = [period(&valid_groups, false)];
    let valid = observe(&valid_periods, &dims, None)?;
    assert_eq!(
        valid
            .points()
            .first()
            .ok_or("missing first point")?
            .amount()
            .scaled_units(),
        10_000_000_000
    );

    let malformed_metric = [metric("1.12345678901", "USD")];
    let malformed_groups = [group(&["EC2", "us-east-1"], &malformed_metric)];
    let malformed_periods = [period(&malformed_groups, false)];
    assert_eq!(
        adapt_ce_response(
            &response(&malformed_periods, None),
            &dims,
            CeMetric::UnblendedCost
        ),
        Err(CeError::InvalidAmount {
            source_id: SOURCE,
            period_index: 0,
            group_index: 0,
            error: PriceError::TooPrecise,
        }),
    );
    let recovered = observe(&valid_periods, &dims, None)?;
    assert_eq!(
        recovered
            .points()
            .first()
            .ok_or("missing recovered point")?
            .amount()
            .scaled_units(),
        10_000_000_000
    );
    Ok(())
}

#[test]
fn malformed_group_keys_reject_and_dimensional_boundary_recovers() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let invalid_metric = [metric("1", "USD")];
    let too_few = [group(&["EC2"], &invalid_metric)];
    let periods = [period(&too_few, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::InvalidGroup {
            field: GroupField::KeyCount,
            ..
        })
    ));

    let mut too_many = dims.to_vec();
    too_many.extend([
        CeDimension::parse("USAGE_TYPE")?,
        CeDimension::parse("OPERATION")?,
        CeDimension::parse("AZ")?,
        CeDimension::parse("TENANCY")?,
    ]);
    assert_eq!(too_many.len(), MAX_CE_DIMENSIONS + 1);
    assert!(matches!(
        adapt_ce_response(&response(&[], None), &too_many, CeMetric::UnblendedCost),
        Err(CeError::TooManyDimensions { .. })
    ));
    let valid_metric = [metric("0.0000000001", "USD")];
    let valid_keys = ["EC2", "us-east-1"];
    let valid = [group(&valid_keys, &valid_metric)];
    let periods = [period(&valid, false)];
    let observed = observe(&periods, &dims, None)?;
    let point = observed.points().first().ok_or("missing recovery point")?;
    assert_eq!(point.amount().scaled_units(), 1);
    Ok(())
}

#[test]
fn rejects_duplicate_groups_dimensions_metrics_and_bad_currency() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let valid = [metric("1", "USD")];
    let duplicate = [
        group(&["EC2", "us-east-1"], &valid),
        group(&["EC2", "us-east-1"], &valid),
    ];
    let periods = [period(&duplicate, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::DuplicateGroup {
            period_index: 0,
            group_index: 1,
            ..
        })
    ));

    let repeated_dimensions = [
        CeDimension::parse("SERVICE")?,
        CeDimension::parse("SERVICE")?,
    ];
    assert!(matches!(
        adapt_ce_response(
            &response(&[], None),
            &repeated_dimensions,
            CeMetric::UnblendedCost
        ),
        Err(CeError::DuplicateDimension { .. })
    ));

    let duplicate_metrics = [metric("1", "USD"), metric("2", "USD")];
    let groups = [group(&["EC2", "us-east-1"], &duplicate_metrics)];
    let periods = [period(&groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::DuplicateAnyMetric {
            period_index: 0,
            group_index: 0,
            ..
        })
    ));

    let bad_currency = [metric("1", "US$")];
    let groups = [group(&["EC2", "us-east-1"], &bad_currency)];
    let periods = [period(&groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::InvalidUnit { .. })
    ));
    Ok(())
}

#[test]
fn dimension_and_metric_boundaries_recover_with_real_grouped_input() -> Result<(), Box<dyn Error>> {
    let two_dimensions = dimensions()?;
    let five_dimensions = [
        CeDimension::parse("SERVICE")?,
        CeDimension::parse("REGION")?,
        CeDimension::parse("USAGE_TYPE")?,
        CeDimension::parse("OPERATION")?,
        CeDimension::parse("AZ")?,
    ];
    let keys = ["EC2", "us-east-1", "Compute", "RunInstances", "use1-az1"];
    let amount = [metric("0.0000000001", "USD")];
    let groups = [group(&keys, &amount)];
    let periods = [period(&groups, false)];
    let exact_dimensions = observe(&periods, &five_dimensions, None)?;
    assert_eq!(exact_dimensions.points().len(), 1);
    assert_eq!(
        exact_dimensions
            .points()
            .first()
            .ok_or("missing five-dimension point")?
            .key()
            .values(),
        &keys
    );

    let six_dimensions = [
        CeDimension::parse("SERVICE")?,
        CeDimension::parse("REGION")?,
        CeDimension::parse("USAGE_TYPE")?,
        CeDimension::parse("OPERATION")?,
        CeDimension::parse("AZ")?,
        CeDimension::parse("TENANCY")?,
    ];
    assert!(matches!(
        adapt_ce_response(
            &response(&periods, None),
            &six_dimensions,
            CeMetric::UnblendedCost
        ),
        Err(CeError::TooManyDimensions { .. })
    ));
    let token_periods: [CeResultByTime<'_>; 0] = [];
    let too_long_token = "t".repeat(
        inventory_assessment::finance::cost_explorer_adapter::MAX_CE_CONTINUATION_BYTES + 1,
    );
    assert!(matches!(
        adapt_ce_response(
            &response(&token_periods, Some(&too_long_token)),
            &two_dimensions,
            CeMetric::UnblendedCost
        ),
        Err(CeError::ContinuationTokenTooLong { .. })
    ));

    Ok(())
}

#[test]
fn metric_boundary_recovers_with_real_grouped_input() -> Result<(), Box<dyn Error>> {
    let dimensions = dimensions()?;
    let other_names: Vec<_> = (0..MAX_CE_METRICS_PER_GROUP - 1)
        .map(|index| format!("OtherMetric{index}"))
        .collect();
    let metrics: Vec<_> = std::iter::once(metric("0", "USD"))
        .chain(other_names.iter().map(|name| CeMetricAmount {
            name,
            amount: Some("0"),
            unit: Some("USD"),
        }))
        .collect();
    let keys = ["EC2", "us-east-1"];
    let groups = [group(&keys, &metrics)];
    let periods = [period(&groups, false)];
    let exact = observe(&periods, &dimensions, None)?;
    assert_eq!(exact.points().len(), 1);

    let mut too_many = metrics.clone();
    too_many.push(CeMetricAmount {
        name: "OverflowMetric",
        amount: Some("0"),
        unit: Some("USD"),
    });
    let groups = [group(&keys, &too_many)];
    let periods = [period(&groups, false)];
    assert!(matches!(
        adapt_ce_response(
            &response(&periods, None),
            &dimensions,
            CeMetric::UnblendedCost
        ),
        Err(CeError::TooManyMetrics { .. })
    ));
    Ok(())
}

fn group_key_values(count: usize) -> Vec<[String; 2]> {
    (0..count)
        .map(|index| ["EC2".to_owned(), format!("region-{index}")])
        .collect()
}

fn groups_from_keys<'a>(keys: &'a [[&'a str; 2]]) -> Vec<CeGroup<'a>> {
    keys.iter().map(|keys| group(keys, &ZERO_METRIC)).collect()
}

const ZERO_METRIC: [CeMetricAmount<'static>; 1] = [CeMetricAmount {
    name: "UnblendedCost",
    amount: Some("0"),
    unit: Some("USD"),
}];

#[test]
fn group_boundary_accepts_more_than_sixteen_accounts_and_rejects_excess()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let key_values = group_key_values(17);
    let keys: Vec<[&str; 2]> = key_values
        .iter()
        .map(|keys| [keys[0].as_str(), keys[1].as_str()])
        .collect();
    let groups = groups_from_keys(&keys);
    let periods = [period(&groups, false)];
    let exact = observe(&periods, &dims, None)?;
    assert_eq!(exact.points().len(), 17);

    let duplicate_key = ["EC2", "region-0"];
    let excess_groups = MAX_CE_GROUPS_PER_PERIOD + 1;
    let over_groups = vec![group(&duplicate_key, &ZERO_METRIC); excess_groups];
    let periods = [period(&over_groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::TooManyGroups { .. })
    ));
    Ok(())
}

#[test]
fn scientific_notation_amounts_preserve_scale_and_reject_nonzero_underflow()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    for (text, expected) in [
        ("1.23E-5", 123_000),
        ("0E-10", 0),
        ("-1.25e+2", -1_250_000_000_000),
    ] {
        let metrics = [metric(text, "USD")];
        let keys = ["EC2", "us-east-1"];
        let groups = [group(&keys, &metrics)];
        let periods = [period(&groups, false)];
        let observed = observe(&periods, &dims, None)?;
        assert_eq!(observed.points()[0].amount().scaled_units(), expected);
    }

    let metrics = [metric("1E-11", "USD")];
    let keys = ["EC2", "us-east-1"];
    let groups = [group(&keys, &metrics)];
    let periods = [period(&groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::InvalidAmount {
            error: PriceError::TooPrecise,
            ..
        })
    ));
    Ok(())
}

#[test]
fn period_boundary_accepts_exact_limit_and_rejects_excess() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let keys = [["EC2", "us-east-1"]];
    let groups = [group(&keys[0], &ZERO_METRIC)];
    let mut max_periods = Vec::with_capacity(MAX_CE_PERIODS);
    for month in 0..MAX_CE_PERIODS {
        max_periods.push(period_in_month(&groups, month));
    }
    let exact = observe(&max_periods, &dims, None)?;
    assert_eq!(exact.coverage().periods_observed(), MAX_CE_PERIODS);
    assert_eq!(exact.points().len(), MAX_CE_PERIODS);

    let mut over_periods = Vec::with_capacity(MAX_CE_PERIODS + 1);
    for month in 0..=MAX_CE_PERIODS {
        over_periods.push(period_in_month(&groups, month));
    }
    assert!(matches!(
        adapt_ce_response(
            &response(&over_periods, None),
            &dims,
            CeMetric::UnblendedCost
        ),
        Err(CeError::TooManyPeriods { .. })
    ));
    Ok(())
}

#[test]
fn token_and_amount_byte_boundaries_recover() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let empty_periods: [CeResultByTime<'_>; 0] = [];
    let max_token =
        "t".repeat(inventory_assessment::finance::cost_explorer_adapter::MAX_CE_CONTINUATION_BYTES);
    let token_at_limit = observe(&empty_periods, &dims, Some(&max_token))?;
    assert_eq!(token_at_limit.coverage().status(), CoverageStatus::Partial);
    let oversized_token = format!("{max_token}t");
    assert!(matches!(
        adapt_ce_response(
            &response(&empty_periods, Some(&oversized_token)),
            &dims,
            CeMetric::UnblendedCost
        ),
        Err(CeError::ContinuationTokenTooLong { .. })
    ));

    let max_keys = ["EC2", "us-east-1"];
    let exact_amount = "0".repeat(MAX_CE_AMOUNT_BYTES);
    let exact_metric = [metric(&exact_amount, "USD")];
    let exact_group = [group(&max_keys, &exact_metric)];
    let exact_period = [period(&exact_group, false)];
    let exact = observe(&exact_period, &dims, None)?;
    assert_eq!(
        exact
            .points()
            .first()
            .ok_or("exact amount point")?
            .amount()
            .scaled_units(),
        0
    );

    let too_long_amount = "0".repeat(MAX_CE_AMOUNT_BYTES + 1);
    let oversized_metric = [metric(&too_long_amount, "USD")];
    let oversized_group = [group(&max_keys, &oversized_metric)];
    let oversized_period = [period(&oversized_group, false)];
    assert!(matches!(
        adapt_ce_response(
            &response(&oversized_period, None),
            &dims,
            CeMetric::UnblendedCost
        ),
        Err(CeError::InvalidAmount {
            error: PriceError::DecimalTooLong,
            ..
        })
    ));
    Ok(())
}

fn requested_january_to_march() -> Result<RequestedMonthRange, Box<dyn Error>> {
    Ok(RequestedMonthRange::new(
        PriceDate::parse("2026-01-01")?,
        PriceDate::parse("2026-03-01")?,
    )?)
}

#[test]
fn requested_range_bounds_are_month_aligned_and_bounded() -> Result<(), Box<dyn Error>> {
    let start = PriceDate::parse("2026-01-01")?;
    let max_end = PriceDate::parse("2027-01-01")?;
    let maximum = RequestedMonthRange::new(start, max_end)?;
    assert_eq!(maximum.months(), MAX_CE_PERIODS);

    let too_far = PriceDate::parse("2027-02-01")?;
    assert!(matches!(
        RequestedMonthRange::new(start, too_far),
        Err(RequestedRangeError::InvalidRange)
    ));
    let midmonth = PriceDate::parse("2026-01-02")?;
    assert!(matches!(
        RequestedMonthRange::new(midmonth, max_end),
        Err(RequestedRangeError::InvalidRange)
    ));
    Ok(())
}

#[test]
fn offline_empty_query_is_observed_empty_not_complete_or_zero() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let empty: [CeResultByTime<'_>; 0] = [];
    let query = consume(&empty, &dims, None, requested_january_to_march()?)
        .map_err(|error| error.to_string())?;
    assert!(query.observation().points().is_empty());
    assert_eq!(
        query.observation().coverage().status(),
        CoverageStatus::ObservedEmpty
    );
    assert_eq!(query.page_coverage(), PageCoverage::Complete);
    assert_eq!(query.range_coverage(), RangeCoverage::Incomplete);
    assert!(!query.is_complete());
    Ok(())
}

fn consume<'a>(
    result: &'a [CeResultByTime<'a>],
    dimensions: &'a [CeDimension<'a>],
    token: Option<&'a str>,
    requested: RequestedMonthRange,
) -> Result<CostExplorerQuery<'a>, QueryError<'a>> {
    consume_cost_explorer_response(
        &response(result, token),
        dimensions,
        CeMetric::UnblendedCost,
        requested,
    )
}

#[test]
fn offline_query_enforces_requested_months_and_separates_page_coverage()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let range = requested_january_to_march()?;
    let january_metrics = [metric("1.25", "USD"), metric("2.75", "USD")];
    let february_metrics = [metric("3", "USD"), metric("4", "USD")];
    let ec2_region = ["EC2", "us-east-1"];
    let s3_region = ["S3", "eu-west-1"];
    let january_groups = [
        group(&ec2_region, &january_metrics[..1]),
        group(&s3_region, &january_metrics[1..]),
    ];
    let february_groups = [
        group(&ec2_region, &february_metrics[..1]),
        group(&s3_region, &february_metrics[1..]),
    ];
    let periods = [
        period(&january_groups, false),
        period_in_month(&february_groups, 1),
    ];
    let range_only =
        consume(&periods, &dims, Some("next-page"), range).map_err(|error| error.to_string())?;
    assert_eq!(range_only.range_coverage(), RangeCoverage::Complete);
    assert_eq!(range_only.page_coverage(), PageCoverage::MorePages);
    assert!(!range_only.is_complete());

    let complete = consume(&periods, &dims, None, range).map_err(|error| error.to_string())?;
    assert_eq!(complete.requested_range().start(), range.start());
    assert_eq!(complete.requested_range().end(), range.end());
    assert_eq!(complete.range_coverage(), RangeCoverage::Complete);
    assert_eq!(complete.page_coverage(), PageCoverage::Complete);
    assert!(complete.is_complete());
    assert_eq!(complete.observation().points().len(), 4);
    let points = complete.observation().points();
    let january_ec2 = points.first().ok_or("missing January EC2 point")?;
    let january_s3 = points.get(1).ok_or("missing January S3 point")?;
    let february_ec2 = points.get(2).ok_or("missing February EC2 point")?;
    let february_s3 = points.get(3).ok_or("missing February S3 point")?;
    assert_eq!(january_ec2.key().values(), &ec2_region);
    assert_eq!(january_ec2.amount().scaled_units(), 12_500_000_000);
    assert_eq!(january_s3.key().values(), &s3_region);
    assert_eq!(january_s3.amount().scaled_units(), 27_500_000_000);
    assert_eq!(january_ec2.period().start().month(), 1);
    assert_eq!(february_ec2.period().start().month(), 2);
    assert_eq!(february_ec2.amount().scaled_units(), 30_000_000_000);
    assert_eq!(february_s3.amount().scaled_units(), 40_000_000_000);

    let paged =
        consume(&periods, &dims, Some("next-page"), range).map_err(|error| error.to_string())?;
    assert_eq!(paged.page_coverage(), PageCoverage::MorePages);
    assert_eq!(paged.range_coverage(), RangeCoverage::Complete);
    assert!(!paged.is_complete());

    let partial_periods = [period(&january_groups, false)];
    let range_partial =
        consume(&partial_periods, &dims, None, range).map_err(|error| error.to_string())?;
    assert_eq!(range_partial.page_coverage(), PageCoverage::Complete);
    assert_eq!(range_partial.range_coverage(), RangeCoverage::Incomplete);
    assert!(!range_partial.is_complete());

    let outside_periods = [period_in_month(&january_groups, 2)];
    let crossing_period = [CeResultByTime {
        period: CeRawPeriod {
            start: Some("2026-01-01"),
            end: Some("2026-04-01"),
        },
        groups: &january_groups,
        estimated: false,
    }];
    assert!(matches!(
        consume(&crossing_period, &dims, None, range),
        Err(QueryError::PeriodOutsideRequestedRange { period_index: 0 })
    ));
    assert!(matches!(
        consume(&outside_periods, &dims, None, range),
        Err(QueryError::PeriodOutsideRequestedRange { period_index: 0 })
    ));
    Ok(())
}

#[test]
fn offline_query_preserves_typed_adapter_errors_and_recovers_after_rejection()
-> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let range = requested_january_to_march()?;
    let ec2_region = ["EC2", "us-east-1"];
    let malformed_amount = [metric("1.12345678901", "USD")];
    let malformed_groups = [group(&ec2_region, &malformed_amount)];
    let malformed_periods = [period(&malformed_groups, false)];
    let adapter_error = consume(&malformed_periods, &dims, None, range);
    match adapter_error {
        Err(QueryError::Adapter(CeError::InvalidAmount {
            error: PriceError::TooPrecise,
            ..
        })) => {}
        _ => return Err("expected the typed too-precise adapter error".into()),
    }

    let valid_metrics = [metric("1", "USD")];
    let valid_groups = [group(&ec2_region, &valid_metrics)];
    let valid_periods = [
        period(&valid_groups, false),
        period_in_month(&valid_groups, 1),
    ];
    let recovered =
        consume(&valid_periods, &dims, None, range).map_err(|error| error.to_string())?;
    assert_eq!(recovered.observation().points().len(), 2);
    assert_eq!(recovered.range_coverage(), RangeCoverage::Complete);

    let valid_after_missing = [
        period(&valid_groups, false),
        period_in_month(&valid_groups, 1),
    ];
    let missing_metric_recovery =
        consume(&valid_after_missing, &dims, None, range).map_err(|error| error.to_string())?;
    assert_eq!(missing_metric_recovery.observation().points().len(), 2);
    assert!(missing_metric_recovery.is_complete());

    let no_metrics: [CeMetricAmount<'_>; 0] = [];
    let missing_metric_groups = [group(&ec2_region, &no_metrics)];
    let missing_metric_periods = [period(&missing_metric_groups, false)];
    match consume(&missing_metric_periods, &dims, None, range) {
        Err(QueryError::Adapter(CeError::MissingMetric { .. })) => {}
        _ => return Err("expected a typed missing-metric adapter error".into()),
    }

    let missing_amount = [CeMetricAmount {
        name: "UnblendedCost",
        amount: None,
        unit: Some("USD"),
    }];
    let missing_amount_groups = [group(&ec2_region, &missing_amount)];
    let missing_amount_periods = [period(&missing_amount_groups, false)];
    match consume(&missing_amount_periods, &dims, None, range) {
        Err(QueryError::Adapter(CeError::MissingAmount { .. })) => {}
        _ => return Err("expected a typed missing-amount adapter error".into()),
    }

    let missing_unit = [CeMetricAmount {
        name: "UnblendedCost",
        amount: Some("1"),
        unit: None,
    }];
    let missing_unit_groups = [group(&ec2_region, &missing_unit)];
    let missing_unit_periods = [period(&missing_unit_groups, false)];
    match consume(&missing_unit_periods, &dims, None, range) {
        Err(QueryError::Adapter(CeError::MissingUnit { .. })) => {}
        _ => return Err("expected a typed missing-unit adapter error".into()),
    }

    let invalid_period = [CeResultByTime {
        period: CeRawPeriod {
            start: None,
            end: Some("2026-02-01"),
        },
        groups: &valid_groups,
        estimated: false,
    }];
    assert!(matches!(
        consume(&invalid_period, &dims, None, range),
        Err(QueryError::Adapter(CeError::InvalidPeriod {
            field: inventory_assessment::finance::cost_explorer_adapter::PeriodField::Start,
            ..
        }))
    ));

    let missing_start = [CeResultByTime {
        period: CeRawPeriod {
            start: None,
            end: Some("2026-02-01"),
        },
        groups: &valid_groups,
        estimated: false,
    }];
    assert!(matches!(
        consume(&missing_start, &dims, None, range),
        Err(QueryError::Adapter(CeError::InvalidPeriod {
            field: inventory_assessment::finance::cost_explorer_adapter::PeriodField::Start,
            ..
        }))
    ));

    let duplicate_groups = [
        group(&ec2_region, &valid_metrics),
        group(&ec2_region, &valid_metrics),
    ];
    let duplicate_periods = [period(&duplicate_groups, false)];
    assert!(matches!(
        consume(&duplicate_periods, &dims, None, range),
        Err(QueryError::Adapter(CeError::DuplicateGroup {
            group_index: 1,
            ..
        }))
    ));
    Ok(())
}

// The CE grammar accepts scientific notation and exact redundant trailing zeros.
// Use an independent arbitrary-precision coefficient/scale oracle, not the plain
// decimal parser (which intentionally rejects both encodings).
fn oracle_ce_units(value: &str) -> Result<i128, PriceError> {
    if value.len() > MAX_CE_AMOUNT_BYTES {
        return Err(PriceError::DecimalTooLong);
    }
    let (mantissa, exponent) = match value.split_once(|c| c == 'e' || c == 'E') {
        Some((mantissa, exponent)) => {
            let (negative, digits) = decimal_sign(exponent);
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(PriceError::InvalidDecimal);
            }
            let magnitude =
                BigInt::parse_bytes(digits.as_bytes(), 10).ok_or(PriceError::InvalidDecimal)?;
            (mantissa, if negative { -magnitude } else { magnitude })
        }
        None => (value, BigInt::from(0)),
    };
    let (negative, unsigned) = decimal_sign(mantissa);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((_, "")) => return Err(PriceError::InvalidDecimal),
        Some((whole, fraction)) => (whole, fraction),
        None => (unsigned, ""),
    };
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(PriceError::InvalidDecimal);
    }
    let coefficient = BigInt::parse_bytes(format!("{whole}{fraction}").as_bytes(), 10)
        .ok_or(PriceError::InvalidDecimal)?;
    let zero = BigInt::from(0);
    if coefficient == zero {
        return Ok(0);
    }

    // With at most MAX_CE_AMOUNT_BYTES coefficient digits, any scale below
    // -(MAX_CE_AMOUNT_BYTES + 40) leaves a nonzero fractional unit; any scale
    // above that bound necessarily exceeds the signed 128-bit range. Avoid
    // generating enormous BigInts for arbitrarily long exponent spellings.
    let shift = exponent + BigInt::from(10) - BigInt::from(fraction.len());
    let bound = BigInt::from(MAX_CE_AMOUNT_BYTES + 40);
    if shift > bound {
        return Err(PriceError::Overflow);
    }
    if shift < -bound {
        return Err(PriceError::TooPrecise);
    }
    let shift = shift
        .to_string()
        .parse::<i32>()
        .map_err(|_| PriceError::Overflow)?;
    let scaled = if shift < 0 {
        let divisor = BigInt::from(10).pow(shift.unsigned_abs());
        if &coefficient % &divisor != zero {
            return Err(PriceError::TooPrecise);
        }
        coefficient / divisor
    } else {
        coefficient * BigInt::from(10).pow(shift.unsigned_abs())
    };
    let signed = if negative { -scaled } else { scaled };
    signed
        .to_string()
        .parse::<i128>()
        .map_err(|_| PriceError::Overflow)
}

fn decimal_sign(value: &str) -> (bool, &str) {
    if let Some(unsigned) = value.strip_prefix('-') {
        (true, unsigned)
    } else if let Some(unsigned) = value.strip_prefix('+') {
        (false, unsigned)
    } else {
        (false, value)
    }
}

fn observed_ce_units(value: &str) -> Result<Result<i128, PriceError>, Box<dyn Error>> {
    let dims = dimensions()?;
    let keys = ["EC2", "us-east-1"];
    let amount_metric = [metric(value, "USD")];
    let groups = [group(&keys, &amount_metric)];
    let periods = [period(&groups, false)];
    match adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost) {
        Ok(observed) => {
            let [point] = observed.points() else {
                return Err("expected exactly one observed point".into());
            };
            Ok(Ok(point.amount().scaled_units()))
        }
        Err(CeError::InvalidAmount { error, .. }) => Ok(Err(error)),
        Err(error) => Err(error.to_string().into()),
    }
}

#[test]
fn ce_oracle_agrees_with_explicit_scientific_and_redundant_scale_controls()
-> Result<(), Box<dyn Error>> {
    for (text, expected) in [
        ("1E2", Ok(1_000_000_000_000)),
        ("1.00000000000", Ok(10_000_000_000)),
        ("0.000000000010e1", Ok(1)),
        ("-1.25e+2", Ok(-1_250_000_000_000)),
        ("-0.00000000000E-9999999", Ok(0)),
        ("1E-11", Err(PriceError::TooPrecise)),
        ("1E-9999999", Err(PriceError::TooPrecise)),
        ("1E+9999999", Err(PriceError::Overflow)),
        ("0e-", Err(PriceError::InvalidDecimal)),
        ("1.2e3e4", Err(PriceError::InvalidDecimal)),
        ("17014118346046923173168730371.5884105727", Ok(i128::MAX)),
        ("-17014118346046923173168730371.5884105728", Ok(i128::MIN)),
        ("17014118346046923173168730371.5884105728", Err(PriceError::Overflow)),
        ("-17014118346046923173168730371.5884105729", Err(PriceError::Overflow)),
    ] {
        assert_eq!(oracle_ce_units(text), expected, "oracle: {text}");
        assert_eq!(observed_ce_units(text)?, expected, "adapter: {text}");
    }
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_amount_text_never_panics_and_success_matches_exact_scale_ten(
        amount in prop_oneof![
            3 => ".{0,160}",
            2 => r"[+-]?[0-9]{1,40}(\.[0-9]{1,44})?([eE][+-]?[0-9]{1,5})?"
        ]
    ) {
        let actual = observed_ce_units(&amount)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(actual, oracle_ce_units(&amount));
    }
}

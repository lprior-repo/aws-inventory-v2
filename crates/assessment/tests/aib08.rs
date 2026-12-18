use inventory_assessment::finance::cost_explorer_adapter::{
    CeDimension, CeError, CeGroup, CeMetric, CeMetricAmount, CeRawPeriod, CeResponse,
    CeResultByTime, CoverageStatus, DimensionKind, GroupField, MAX_CE_AMOUNT_BYTES,
    MAX_CE_DIMENSIONS, MAX_CE_GROUPS_PER_PERIOD, MAX_CE_METRICS_PER_GROUP,
    MAX_CE_PERIODS, adapt_ce_response,
};
use inventory_assessment::prices::p01::PriceError;
use proptest::prelude::*;
use std::error::Error;

const SOURCE: &str = "cost-explorer/query-17";

fn dimensions() -> Result<[CeDimension<'static>; 2], inventory_assessment::finance::cost_explorer_adapter::CeDimensionError> {
    Ok([
        CeDimension::parse("SERVICE")?,
        CeDimension::parse("REGION")?,
    ])
}

fn response<'a>(
    periods: &'a [CeResultByTime<'a>],
    next_page_token: Option<&'a str>,
) -> CeResponse<'a> {
    CeResponse { source_id: SOURCE, results_by_time: periods, next_page_token }
}

fn observe<'a>(
    periods: &'a [CeResultByTime<'a>],
    dimensions: &'a [CeDimension<'a>],
    next_page_token: Option<&'a str>,
) -> Result<inventory_assessment::finance::cost_explorer_adapter::CeObservation<'a>, std::io::Error> {
    adapt_ce_response(&response(periods, next_page_token), dimensions, CeMetric::UnblendedCost)
        .map_err(|error| std::io::Error::other(error.to_string()))
}



fn period<'a>(groups: &'a [CeGroup<'a>], estimated: bool) -> CeResultByTime<'a> {
    CeResultByTime {
        period: CeRawPeriod { start: Some("2026-01-01"), end: Some("2026-02-01") },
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
    CeResultByTime { period: CeRawPeriod { start: Some(start), end: Some(end) }, groups, estimated: false }
}

fn metric<'a>(amount: &'a str, unit: &'a str) -> CeMetricAmount<'a> {
    CeMetricAmount { name: "UnblendedCost", amount: Some(amount), unit: Some(unit) }
}

fn group<'a>(keys: &'a [&'a str], metrics: &'a [CeMetricAmount<'a>]) -> CeGroup<'a> {
    CeGroup { keys, metrics }
}

#[test]
fn grouped_production_consumer_preserves_period_dimensions_order_amount_and_provenance() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let dims_ref = &dims;
    let keys_a = ["EC2", "us-east-1"];
    let keys_b = ["S3", "eu-west-1"];
    let metric_a = [metric("1.2345678901", "USD")];
    let metric_b = [metric("-0.0000000001", "USD")];
    let groups = [
        CeGroup { keys: &keys_a, metrics: &metric_a },
        CeGroup { keys: &keys_b, metrics: &metric_b },
    ];
    let periods = [period(&groups, false)];
    let observed = observe(&periods, dims_ref, None)?;
    assert_eq!(observed.points().len(), 2);
    let first = observed.points().first().copied().ok_or("missing first point")?;
    let second = observed.points().get(1).copied().ok_or("missing second point")?;
    assert_eq!(first.period().start().year(), 2026);
    assert_eq!(first.period().start().month(), 1);
    assert_eq!(first.period().end().day(), 1);
    let first_dimension = first.key().dimensions().first().copied().ok_or("missing first dimension")?;
    let second_dimension = first.key().dimensions().get(1).copied().ok_or("missing second dimension")?;
    assert_eq!(first_dimension.kind(), DimensionKind::Service);
    assert_eq!(second_dimension.kind(), DimensionKind::Region);
    assert_eq!(first.key().ordered().collect::<Vec<_>>(), vec![
        (first_dimension, "EC2"), (second_dimension, "us-east-1"),
    ]);
    assert_eq!(first.amount().scaled_units(), 12_345_678_901);
    assert_eq!(second.key().values(), &["S3", "eu-west-1"]);
    assert_eq!(second.amount().scaled_units(), -1);
    assert_eq!(first.provenance().source_id(), SOURCE);
    assert_eq!((first.provenance().period_index(), first.provenance().group_index()), (0, 0));
    assert_eq!(observed.coverage().status(), CoverageStatus::ResponseComplete);
    assert_eq!(observed.coverage().groups_observed(), 2);
    assert_eq!(first.metric(), CeMetric::UnblendedCost);
    Ok(())
}

#[test]
fn empty_result_is_observed_empty_and_partial_pages_are_not_marked_complete() -> Result<(), Box<dyn Error>> {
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
fn malformed_amount_after_success_has_provenance_and_later_call_recovers() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let valid_metric = [metric("1", "USD")];
    let valid_groups = [group(&["EC2", "us-east-1"], &valid_metric)];
    let valid_periods = [period(&valid_groups, false)];
    let valid = observe(&valid_periods, &dims, None)?;
    assert_eq!(valid.points().first().ok_or("missing first point")?.amount().scaled_units(), 10_000_000_000);

    let malformed_metric = [metric("1.12345678901", "USD")];
    let malformed_groups = [group(&["EC2", "us-east-1"], &malformed_metric)];
    let malformed_periods = [period(&malformed_groups, false)];
    assert_eq!(
        adapt_ce_response(&response(&malformed_periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::InvalidAmount {
            source_id: SOURCE,
            period_index: 0,
            group_index: 0,
            error: PriceError::TooPrecise,
        }),
    );
    let recovered = observe(&valid_periods, &dims, None)?;
    assert_eq!(recovered.points().first().ok_or("missing recovered point")?.amount().scaled_units(), 10_000_000_000);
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
        Err(CeError::InvalidGroup { field: GroupField::KeyCount, .. })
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
    let duplicate = [group(&["EC2", "us-east-1"], &valid), group(&["EC2", "us-east-1"], &valid)];
    let periods = [period(&duplicate, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::DuplicateGroup { period_index: 0, group_index: 1, .. })
    ));

    let repeated_dimensions = [CeDimension::parse("SERVICE")?, CeDimension::parse("SERVICE")?];
    assert!(matches!(
        adapt_ce_response(&response(&[], None), &repeated_dimensions, CeMetric::UnblendedCost),
        Err(CeError::DuplicateDimension { .. })
    ));

    let duplicate_metrics = [metric("1", "USD"), metric("2", "USD")];
    let groups = [group(&["EC2", "us-east-1"], &duplicate_metrics)];
    let periods = [period(&groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::DuplicateAnyMetric { period_index: 0, group_index: 0, .. })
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
    assert_eq!(exact_dimensions.points().first().ok_or("missing five-dimension point")?.key().values(), &keys);

    let six_dimensions = [
        CeDimension::parse("SERVICE")?,
        CeDimension::parse("REGION")?,
        CeDimension::parse("USAGE_TYPE")?,
        CeDimension::parse("OPERATION")?,
        CeDimension::parse("AZ")?,
        CeDimension::parse("TENANCY")?,
    ];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &six_dimensions, CeMetric::UnblendedCost),
        Err(CeError::TooManyDimensions { .. })
    ));
    let token_periods: [CeResultByTime<'_>; 0] = [];
    let too_long_token = "t".repeat(inventory_assessment::finance::cost_explorer_adapter::MAX_CE_CONTINUATION_BYTES + 1);
    assert!(matches!(
        adapt_ce_response(&response(&token_periods, Some(&too_long_token)), &two_dimensions, CeMetric::UnblendedCost),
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
    too_many.push(CeMetricAmount { name: "OverflowMetric", amount: Some("0"), unit: Some("USD") });
    let groups = [group(&keys, &too_many)];
    let periods = [period(&groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dimensions, CeMetric::UnblendedCost),
        Err(CeError::TooManyMetrics { .. })
    ));
    Ok(())
}

const MAX_GROUP_KEYS: [[&str; 2]; MAX_CE_GROUPS_PER_PERIOD] = [
    ["EC2", "us-east-1"], ["S3", "us-west-2"], ["RDS", "eu-west-1"],
    ["Lambda", "ap-south-1"], ["EBS", "ca-central-1"], ["CloudFront", "eu-north-1"],
    ["DynamoDB", "ap-northeast-1"], ["ECS", "sa-east-1"], ["EKS", "af-south-1"],
    ["Bedrock", "me-south-1"], ["SNS", "eu-central-1"], ["SQS", "us-east-2"],
    ["Route53", "ap-southeast-1"], ["Glue", "us-east-1"], ["Athena", "eu-west-2"],
    ["Redshift", "ap-southeast-2"],
];
const ZERO_METRIC: [CeMetricAmount<'static>; 1] = [CeMetricAmount {
    name: "UnblendedCost", amount: Some("0"), unit: Some("USD"),
}];

fn max_groups() -> Vec<CeGroup<'static>> {
    let mut groups = Vec::with_capacity(MAX_CE_GROUPS_PER_PERIOD);
    for keys in &MAX_GROUP_KEYS {
        groups.push(group(keys, &ZERO_METRIC));
    }
    groups
}

#[test]
fn group_boundary_accepts_exact_limit_and_rejects_excess() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let groups = max_groups();
    let periods = [period(&groups, false)];
    let exact = observe(&periods, &dims, None)?;
    assert_eq!(exact.points().len(), MAX_CE_GROUPS_PER_PERIOD);

    let first_key = MAX_GROUP_KEYS.first().ok_or("missing group key fixture")?;
    let over_groups = vec![group(first_key, &ZERO_METRIC); MAX_CE_GROUPS_PER_PERIOD + 1];
    let periods = [period(&over_groups, false)];
    assert!(matches!(
        adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::TooManyGroups { .. })
    ));
    Ok(())
}

#[test]
fn period_boundary_accepts_exact_limit_and_rejects_excess() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let groups = max_groups();
    let mut max_periods = Vec::with_capacity(MAX_CE_PERIODS);
    for month in 0..MAX_CE_PERIODS {
        max_periods.push(period_in_month(&groups, month));
    }
    let exact = observe(&max_periods, &dims, None)?;
    assert_eq!(exact.coverage().periods_observed(), MAX_CE_PERIODS);
    assert_eq!(exact.points().len(), MAX_CE_PERIODS * MAX_CE_GROUPS_PER_PERIOD);

    let mut over_periods = Vec::with_capacity(MAX_CE_PERIODS + 1);
    for month in 0..=MAX_CE_PERIODS {
        over_periods.push(period_in_month(&groups, month));
    }
    assert!(matches!(
        adapt_ce_response(&response(&over_periods, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::TooManyPeriods { .. })
    ));
    Ok(())
}

#[test]
fn token_and_amount_byte_boundaries_recover() -> Result<(), Box<dyn Error>> {
    let dims = dimensions()?;
    let empty_periods: [CeResultByTime<'_>; 0] = [];
    let max_token = "t".repeat(inventory_assessment::finance::cost_explorer_adapter::MAX_CE_CONTINUATION_BYTES);
    let token_at_limit = observe(&empty_periods, &dims, Some(&max_token))?;
    assert_eq!(token_at_limit.coverage().status(), CoverageStatus::Partial);
    let oversized_token = format!("{max_token}t");
    assert!(matches!(
        adapt_ce_response(&response(&empty_periods, Some(&oversized_token)), &dims, CeMetric::UnblendedCost),
        Err(CeError::ContinuationTokenTooLong { .. })
    ));

    let max_keys = MAX_GROUP_KEYS.first().ok_or("missing group key fixture")?;
    let exact_amount = "0".repeat(MAX_CE_AMOUNT_BYTES);
    let exact_metric = [metric(&exact_amount, "USD")];
    let exact_group = [group(max_keys, &exact_metric)];
    let exact_period = [period(&exact_group, false)];
    let exact = observe(&exact_period, &dims, None)?;
    assert_eq!(exact.points().first().ok_or("exact amount point")?.amount().scaled_units(), 0);

    let too_long_amount = "0".repeat(MAX_CE_AMOUNT_BYTES + 1);
    let oversized_metric = [metric(&too_long_amount, "USD")];
    let oversized_group = [group(max_keys, &oversized_metric)];
    let oversized_period = [period(&oversized_group, false)];
    assert!(matches!(
        adapt_ce_response(&response(&oversized_period, None), &dims, CeMetric::UnblendedCost),
        Err(CeError::InvalidAmount { error: PriceError::DecimalTooLong, .. })
    ));
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_amount_text_never_panics_and_success_matches_exact_scale_ten(amount in ".{0,160}") {
        let dims = dimensions()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let keys = ["EC2", "us-east-1"];
        let amount_metric = [metric(&amount, "USD")];
        let groups = [group(&keys, &amount_metric)];
        let periods = [period(&groups, false)];
        let result = adapt_ce_response(&response(&periods, None), &dims, CeMetric::UnblendedCost);
        match result {
            Ok(observed) => {
                prop_assert_eq!(observed.points().len(), 1);
                let point = observed.points().first()
                    .ok_or_else(|| TestCaseError::fail("successful response omitted point"))?;
                let expected = inventory_assessment::prices::p01::parse_decimal(&amount)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                prop_assert_eq!(point.amount().scaled_units(), expected.scaled_units());
            }
            Err(CeError::InvalidAmount { error: PriceError::DecimalTooLong, .. }) if amount.len() > MAX_CE_AMOUNT_BYTES => {}
            Err(CeError::InvalidAmount { .. }) if amount.len() <= MAX_CE_AMOUNT_BYTES => {
                prop_assert!(inventory_assessment::prices::p01::parse_decimal(&amount).is_err());
            }
            Err(CeError::InvalidGroup { .. }) => prop_assert!(amount.chars().any(char::is_control)),
            Err(error) => {
                prop_assert!(false, "unexpected adapter error: {error}");
            }
        }
    }
}


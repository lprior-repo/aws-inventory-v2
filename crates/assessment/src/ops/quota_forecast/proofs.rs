use super::{
    QuotaForecast, QuotaForecastInput, QuotaForecastPairing, QuotaPeriod, QuotaUsageObservation,
    QuotaUsageObservationInput, forecast_quota_exhaustion,
};
use crate::evidence::fact::CoverageClass;
use crate::ops::quota_usage_window::QuotaUsagePoint;
use crate::ops::quota_value::{
    QuotaCode, QuotaQuantity, QuotaSnapshotRecord, QuotaUnit, QuotaValue, parse_quota_value,
};
use inventory_core::inventory::{AccountId, Region, ServiceId};
use time::OffsetDateTime;

fn timestamp(seconds: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(seconds).ok()
}

fn quota(limit: &str) -> Option<QuotaValue> {
    parse_quota_value(&QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "us-west-2",
        limit,
        usage: None,
        unit: "Count",
    })
    .ok()
}

fn forecast_input(quota: &QuotaValue) -> Option<QuotaForecastInput<'_>> {
    Some(QuotaForecastInput::new(
        quota,
        ServiceId::parse("ec2").ok()?,
        QuotaPeriod::parse("2026-12").ok()?,
    ))
}

fn evaluate(
    quota: Option<&QuotaValue>,
    observations: &[QuotaUsageObservation],
    start: i64,
    end: i64,
) -> Option<QuotaForecast> {
    evaluate_with_coverage(quota, observations, start, end, CoverageClass::Fresh)
}

fn evaluate_with_coverage(
    quota: Option<&QuotaValue>,
    observations: &[QuotaUsageObservation],
    start: i64,
    end: i64,
    coverage: CoverageClass,
) -> Option<QuotaForecast> {
    let input = match quota {
        Some(quota) => Some(forecast_input(quota)?),
        None => None,
    };
    let pairing = input
        .as_ref()
        .map(|input| QuotaForecastPairing::new(input, observations))
        .transpose()
        .ok()?;
    forecast_quota_exhaustion(
        pairing.as_ref(),
        timestamp(start)?,
        timestamp(end)?,
        coverage,
    )
    .ok()
}

fn point(seconds: i64, usage: &str) -> Option<QuotaUsageObservation> {
    Some(QuotaUsageObservation::new(QuotaUsageObservationInput {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-west-2").ok()?,
        code: QuotaCode::parse("L-1").ok()?,
        unit: QuotaUnit::parse("Count").ok()?,
        service: ServiceId::parse("ec2").ok()?,
        period: QuotaPeriod::parse("2026-12").ok()?,
        point: QuotaUsagePoint::new(timestamp(seconds)?, Some(QuotaQuantity::parse(usage).ok()?)),
    }))
}

#[kani::proof]
#[kani::unwind(18)]
fn valid_positive_slope_returns_future_utc_forecast() {
    let quota = quota("100");
    let points = [point(100, "40"), point(120, "60")];
    let points = [points[0].unwrap(), points[1].unwrap()];
    let result = evaluate(quota.as_ref(), &points, 100, 120);
    kani::cover!(result.is_some(), "valid public boundary input is reachable");
    assert_eq!(
        result,
        Some(QuotaForecast::Forecast {
            exhaustion_at_utc: timestamp(160).unwrap(),
        })
    );
}

#[kani::proof]
#[kani::unwind(18)]
fn decreasing_slope_after_success_cannot_retain_forecast() {
    let quota = quota("100");
    let increasing = [point(100, "40").unwrap(), point(120, "60").unwrap()];
    let accepted = evaluate(quota.as_ref(), &increasing, 100, 120);
    assert!(matches!(accepted, Some(QuotaForecast::Forecast { .. })));

    let decreasing = [point(100, "60").unwrap(), point(120, "40").unwrap()];
    let rejected = evaluate(quota.as_ref(), &decreasing, 100, 120);
    kani::cover!(
        rejected.is_some(),
        "decreasing public boundary input is reachable"
    );
    assert_eq!(rejected, Some(QuotaForecast::Unknown));

    let flat = [point(100, "50").unwrap(), point(120, "50").unwrap()];
    let unchanged = evaluate(quota.as_ref(), &flat, 100, 120);
    kani::cover!(
        unchanged.is_some(),
        "flat public boundary input is reachable"
    );
    assert_eq!(unchanged, Some(QuotaForecast::Unknown));
}

#[kani::proof]
#[kani::unwind(18)]
fn unknown_limit_or_fewer_than_two_in_window_samples_is_unknown() {
    let known_quota = quota("100");
    let one_inside = [
        point(9, "20").unwrap(),
        point(10, "40").unwrap(),
        point(11, "60").unwrap(),
    ];
    let insufficient = evaluate(known_quota.as_ref(), &one_inside, 10, 10);
    kani::cover!(
        insufficient.is_some(),
        "fewer than two in-window samples reach the public boundary"
    );
    assert_eq!(insufficient, Some(QuotaForecast::Unknown));

    let two_inside = [point(10, "40").unwrap(), point(11, "60").unwrap()];
    let unknown_limit = evaluate(None, &two_inside, 10, 11);
    kani::cover!(unknown_limit.is_some(), "unknown public limit is reachable");
    assert_eq!(unknown_limit, Some(QuotaForecast::Unknown));
}

#[kani::proof]
#[kani::unwind(18)]
fn unknown_usage_and_nonfresh_coverage_do_not_become_zero_or_forecast() {
    let quota = quota("100");
    let forecastable = [point(10, "40").unwrap(), point(11, "60").unwrap()];
    assert_eq!(
        evaluate_with_coverage(
            quota.as_ref(),
            &forecastable,
            10,
            11,
            CoverageClass::Partial
        ),
        Some(QuotaForecast::Unknown)
    );
    assert_eq!(
        evaluate_with_coverage(quota.as_ref(), &forecastable, 10, 11, CoverageClass::Stale),
        Some(QuotaForecast::Unknown)
    );

    let incomplete = [
        point(10, "40").unwrap(),
        QuotaUsageObservation::new(QuotaUsageObservationInput {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-west-2").unwrap(),
            code: QuotaCode::parse("L-1").unwrap(),
            unit: QuotaUnit::parse("Count").unwrap(),
            service: ServiceId::parse("ec2").unwrap(),
            period: QuotaPeriod::parse("2026-12").unwrap(),
            point: QuotaUsagePoint::new(timestamp(11).unwrap(), None),
        }),
    ];
    assert_eq!(
        evaluate(quota.as_ref(), &incomplete, 10, 11),
        Some(QuotaForecast::Unknown)
    );
}

#[kani::proof]
#[kani::unwind(18)]
fn adjacent_decimal_values_forecast_and_invalid_values_remain_unknown() {
    let quota = quota("0.000003");
    let adjacent = [
        point(100, "0.000001").unwrap(),
        point(101, "0.000002").unwrap(),
    ];
    let forecast = evaluate(quota.as_ref(), &adjacent, 100, 101);
    kani::cover!(
        forecast.is_some(),
        "adjacent valid decimal values reach the public boundary"
    );
    assert_eq!(
        forecast,
        Some(QuotaForecast::Forecast {
            exhaustion_at_utc: timestamp(102).unwrap(),
        })
    );

    let invalid_limit = quota("-0.000001");
    kani::cover!(invalid_limit.is_none(), "negative quota limit is rejected");
    assert_eq!(
        evaluate(invalid_limit.as_ref(), &adjacent, 100, 101),
        Some(QuotaForecast::Unknown)
    );

    let invalid_usage = point(101, "0.0000001");
    kani::cover!(invalid_usage.is_none(), "over-precision usage is rejected");
    let incomplete = [
        point(100, "0.000001").unwrap(),
        QuotaUsageObservation::new(QuotaUsageObservationInput {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-west-2").unwrap(),
            code: QuotaCode::parse("L-1").unwrap(),
            unit: QuotaUnit::parse("Count").unwrap(),
            service: ServiceId::parse("ec2").unwrap(),
            period: QuotaPeriod::parse("2026-12").unwrap(),
            point: QuotaUsagePoint::new(timestamp(101).unwrap(), None),
        }),
    ];
    assert_eq!(
        evaluate(quota.as_ref(), &incomplete, 100, 101),
        Some(QuotaForecast::Unknown)
    );
}

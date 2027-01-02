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

use std::error::Error;

use inventory_assessment::evidence::fact::CoverageClass;
use inventory_assessment::ops::quota_forecast::{
    MAX_FORECAST_OBSERVATIONS, QuotaForecast, QuotaForecastInput, QuotaForecastPairing,
    QuotaForecastPairingError, QuotaPeriod, QuotaUsageObservation, QuotaUsageObservationInput,
    forecast_quota_exhaustion,
};
use inventory_assessment::ops::quota_usage_window::QuotaUsagePoint;
use inventory_assessment::ops::quota_value::{
    QuotaCode, QuotaQuantity, QuotaSnapshotRecord, QuotaUnit, QuotaValue, parse_quota_value,
};
use inventory_core::inventory::{AccountId, Region, ServiceId};
use time::{OffsetDateTime, UtcOffset};

fn timestamp(nanoseconds: i128) -> Result<OffsetDateTime, time::error::ComponentRange> {
    OffsetDateTime::from_unix_timestamp_nanos(nanoseconds)
}

fn quota(limit: &str, usage: Option<&str>) -> Result<QuotaValue, Box<dyn Error>> {
    Ok(parse_quota_value(&QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "us-west-2",
        limit,
        usage,
        unit: "Count",
    })?)
}

fn point(nanoseconds: i128, usage: Option<&str>) -> Result<QuotaUsageObservation, Box<dyn Error>> {
    observation(
        nanoseconds,
        usage,
        "123456789012",
        "us-west-2",
        "L-1",
        "Count",
    )
}

fn forecast_input(quota: &QuotaValue) -> Result<QuotaForecastInput<'_>, Box<dyn Error>> {
    Ok(QuotaForecastInput::new(
        quota,
        ServiceId::parse("ec2")?,
        QuotaPeriod::parse("2026-12")?,
    ))
}

fn observation(
    nanoseconds: i128,
    usage: Option<&str>,
    account: &str,
    region: &str,
    code: &str,
    unit: &str,
) -> Result<QuotaUsageObservation, Box<dyn Error>> {
    observation_with_identity(
        nanoseconds,
        usage,
        account,
        region,
        code,
        unit,
        "ec2",
        "2026-12",
    )
}

fn observation_with_identity(
    nanoseconds: i128,
    usage: Option<&str>,
    account: &str,
    region: &str,
    code: &str,
    unit: &str,
    service: &str,
    period: &str,
) -> Result<QuotaUsageObservation, Box<dyn Error>> {
    let parsed_usage = usage.map(QuotaQuantity::parse).transpose()?;
    Ok(QuotaUsageObservation::new(QuotaUsageObservationInput {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        code: QuotaCode::parse(code)?,
        unit: QuotaUnit::parse(unit)?,
        service: ServiceId::parse(service)?,
        period: QuotaPeriod::parse(period)?,
        point: QuotaUsagePoint::new(timestamp(nanoseconds)?, parsed_usage),
    }))
}

fn evaluate(
    quota: Option<&QuotaValue>,
    observations: &[QuotaUsageObservation],
    start: OffsetDateTime,
    end: OffsetDateTime,
    coverage: CoverageClass,
) -> Result<QuotaForecast, Box<dyn Error>> {
    let input = quota.map(forecast_input).transpose()?;
    let pairing = input
        .as_ref()
        .map(|item_input| QuotaForecastPairing::new(item_input, observations))
        .transpose()?;
    Ok(forecast_quota_exhaustion(
        pairing.as_ref(),
        start,
        end,
        coverage,
    )?)
}

fn forecast_at(nanoseconds: i128) -> Result<QuotaForecast, Box<dyn Error>> {
    Ok(QuotaForecast::Forecast {
        exhaustion_at_utc: timestamp(nanoseconds)?,
    })
}

#[test]
fn positive_window_slope_forecasts_exact_utc_exhaustion_using_distinct_evidence()
-> Result<(), Box<dyn Error>> {
    let limit = quota("5", Some("2"))?;
    let points = [
        point(3_000_000_000, Some("999"))?,
        point(2_000_000_000, Some("4"))?,
        point(0, Some("1"))?,
        point(1_000_000_000, Some("3"))?,
        point(-1_000_000_000, Some("999"))?,
    ];

    let forecast = evaluate(
        Some(&limit),
        &points,
        timestamp(0)?,
        timestamp(2_000_000_000)?,
        CoverageClass::Fresh,
    )?;

    assert_eq!(forecast, forecast_at(2_666_666_667)?);
    let QuotaForecast::Forecast { exhaustion_at_utc } = forecast else {
        return Err("positive, fresh in-window usage evidence must forecast exhaustion".into());
    };
    assert_eq!(exhaustion_at_utc.offset(), UtcOffset::UTC);
    assert_eq!(exhaustion_at_utc.unix_timestamp_nanos(), 2_666_666_667);
    Ok(())
}

#[test]
fn forecast_rejects_excess_evidence_instead_of_using_a_truncated_window()
-> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let input = forecast_input(&limit)?;
    let mut rows = vec![point(1, Some("2"))?; MAX_FORECAST_OBSERVATIONS - 2];
    rows.push(point(2, Some("3"))?);
    rows.push(point(0, Some("1"))?);
    assert_eq!(
        evaluate(
            Some(&limit),
            &rows,
            timestamp(0)?,
            timestamp(2)?,
            CoverageClass::Fresh
        )?,
        forecast_at(4)?,
    );
    rows.push(point(2, None)?);
    assert!(matches!(
        QuotaForecastPairing::new(&input, &rows),
        Err(QuotaForecastPairingError::TooManyObservations)
    ));
    Ok(())
}

#[test]
fn duplicate_endpoint_conflicts_are_order_independent_and_equal_decimals_are_accepted()
-> Result<(), Box<dyn Error>> {
    let limit = quota("10", None)?;
    let run = |samples: &[QuotaUsageObservation]| {
        evaluate(
            Some(&limit),
            samples,
            timestamp(0)?,
            timestamp(10)?,
            CoverageClass::Fresh,
        )
    };
    let mut rows = [
        point(0, Some("1"))?,
        point(0, Some("9"))?,
        point(10, Some("4"))?,
    ];
    assert_eq!(run(&rows)?, QuotaForecast::Unknown);
    rows.swap(0, 1);
    assert_eq!(run(&rows)?, QuotaForecast::Unknown);
    rows[0] = point(10, Some("5"))?;
    assert_eq!(run(&rows)?, QuotaForecast::Unknown);
    rows.reverse();
    assert_eq!(run(&rows)?, QuotaForecast::Unknown);
    let mut equal = vec![
        point(10, Some("4.0"))?,
        point(0, Some("1"))?,
        point(10, Some("4"))?,
        point(0, Some("1.000000"))?,
    ];
    assert_eq!(run(&equal)?, forecast_at(30)?);
    equal.push(point(1, None)?);
    assert_eq!(run(&equal)?, QuotaForecast::Unknown);
    let interior = [
        point(5, Some("2"))?,
        point(5, Some("3"))?,
        point(10, Some("4"))?,
        point(0, Some("1"))?,
    ];
    assert_eq!(run(&interior)?, forecast_at(30)?);
    Ok(())
}

#[test]
fn final_utc_nanosecond_is_representable_but_the_next_is_unknown() -> Result<(), Box<dyn Error>> {
    let max = time::PrimitiveDateTime::MAX
        .assume_utc()
        .unix_timestamp_nanos();
    let start = max.checked_sub(2).ok_or("invalid upper bound")?;
    let end = max.checked_sub(1).ok_or("invalid upper bound")?;
    let rows = [point(start, Some("0"))?, point(end, Some("1"))?];
    let run = |capacity: &str| {
        evaluate(
            Some(&quota(capacity, None)?),
            &rows,
            timestamp(start)?,
            timestamp(end)?,
            CoverageClass::Fresh,
        )
    };
    assert_eq!(run("2")?, forecast_at(max)?);
    assert_eq!(run("3")?, QuotaForecast::Unknown);
    assert_eq!(run("2")?, forecast_at(max)?);
    Ok(())
}

#[test]
fn wide_product_preserves_a_representable_date_but_not_an_unbounded_forecast()
-> Result<(), Box<dyn Error>> {
    let limit = quota("90000000000000000000000000000000000001", None)?;
    let first = point(-10, Some("0"))?;
    let last = point(0, Some("30000000000000000000000000000000000000"))?;
    let run = |samples: &[QuotaUsageObservation]| {
        evaluate(
            Some(&limit),
            samples,
            timestamp(-10)?,
            timestamp(0)?,
            CoverageClass::Fresh,
        )
    };
    assert_eq!(run(&[first, last])?, forecast_at(21)?);
    assert_eq!(
        run(&[point(-10, Some("0"))?, point(0, Some("1"))?])?,
        QuotaForecast::Unknown
    );
    Ok(())
}

#[test]
fn mixed_scale_overflow_preserves_exact_increase_and_remaining_capacity()
-> Result<(), Box<dyn Error>> {
    let limit = quota("99999999999999999999999999999999999999", None)?;
    let run = |start: &str, end: &str| {
        let samples = [point(1, Some(end))?, point(0, Some(start))?];
        evaluate(
            Some(&limit),
            &samples,
            timestamp(0)?,
            timestamp(1)?,
            CoverageClass::Fresh,
        )
    };
    assert_eq!(
        run("0.1", "90000000000000000000000000000000000000")?,
        forecast_at(2)?
    );
    assert_eq!(
        run("0.000001", "50000000000000000000000000000000000000")?,
        forecast_at(2)?
    );
    assert_eq!(
        run("90000000000000000000000000000000000000", "0.1")?,
        QuotaForecast::Unknown
    );
    assert_eq!(
        run("0.1", "99999999999999999999999999999999999999")?,
        QuotaForecast::Unknown
    );
    assert_eq!(run("0.1", "0.2")?, QuotaForecast::Unknown);
    Ok(())
}

#[test]
fn integral_forecast_does_not_add_a_nanosecond() -> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let points = [point(0, Some("1"))?, point(2_000_000_000, Some("3"))?];
    assert_eq!(
        evaluate(
            Some(&limit),
            &points,
            timestamp(0)?,
            timestamp(2_000_000_000)?,
            CoverageClass::Fresh,
        )?,
        forecast_at(4_000_000_000)?,
    );
    Ok(())
}

#[test]
fn positive_slope_with_nonzero_division_remainder_rounds_up_to_exact_utc_nanosecond()
-> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let points = [point(0, Some("1"))?, point(1_000_000_000, Some("4"))?];

    let forecast = evaluate(
        Some(&limit),
        &points,
        timestamp(0)?,
        timestamp(1_000_000_000)?,
        CoverageClass::Fresh,
    )?;

    assert_eq!(forecast, forecast_at(1_333_333_334)?);
    let QuotaForecast::Forecast { exhaustion_at_utc } = forecast else {
        return Err("positive, fresh in-window usage evidence must forecast exhaustion".into());
    };
    assert_eq!(exhaustion_at_utc.offset(), UtcOffset::UTC);
    assert_eq!(exhaustion_at_utc.unix_timestamp_nanos(), 1_333_333_334);
    Ok(())
}

#[test]
fn flat_and_decreasing_usage_after_success_return_unknown_without_stale_forecast()
-> Result<(), Box<dyn Error>> {
    let limit = quota("10", None)?;
    let positive = [point(0, Some("1"))?, point(2_000_000_000, Some("4"))?];
    let flat = [point(0, Some("4"))?, point(2_000_000_000, Some("4"))?];
    let decreasing = [point(0, Some("8"))?, point(2_000_000_000, Some("3"))?];
    let start = timestamp(0)?;
    let end = timestamp(2_000_000_000)?;

    let accepted = evaluate(Some(&limit), &positive, start, end, CoverageClass::Fresh)?;
    assert_eq!(accepted, forecast_at(6_000_000_000)?);

    assert_eq!(
        evaluate(Some(&limit), &flat, start, end, CoverageClass::Fresh,)?,
        QuotaForecast::Unknown
    );
    assert_eq!(
        evaluate(Some(&limit), &decreasing, start, end, CoverageClass::Fresh,)?,
        QuotaForecast::Unknown
    );
    assert_eq!(
        evaluate(Some(&limit), &positive, start, end, CoverageClass::Fresh,)?,
        accepted
    );
    Ok(())
}

#[test]
fn partial_or_missing_evidence_and_missing_quota_remain_unknown() -> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let complete = [point(0, Some("1"))?, point(2_000_000_000, Some("4"))?];
    let incomplete = [
        point(0, None)?,
        point(1_000_000_000, Some("2"))?,
        point(2_000_000_000, Some("4"))?,
    ];
    let single = [point(0, Some("1"))?];
    let start = timestamp(0)?;
    let end = timestamp(2_000_000_000)?;

    assert_eq!(
        evaluate(Some(&limit), &complete, start, end, CoverageClass::Partial,)?,
        QuotaForecast::Unknown
    );
    assert_eq!(
        evaluate(Some(&limit), &incomplete, start, end, CoverageClass::Fresh,)?,
        QuotaForecast::Unknown
    );
    assert_eq!(
        evaluate(Some(&limit), &single, start, end, CoverageClass::Fresh,)?,
        QuotaForecast::Unknown
    );
    assert_eq!(
        evaluate(None, &complete, start, end, CoverageClass::Fresh,)?,
        QuotaForecast::Unknown
    );
    Ok(())
}

#[test]
fn nonfresh_coverage_after_a_valid_forecast_remains_unknown() -> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let points = [point(0, Some("1"))?, point(2_000_000_000, Some("4"))?];
    let start = timestamp(0)?;
    let end = timestamp(2_000_000_000)?;
    let accepted = evaluate(Some(&limit), &points, start, end, CoverageClass::Fresh)?;
    assert_eq!(accepted, forecast_at(2_666_666_667)?);

    for coverage in [
        CoverageClass::Stale,
        CoverageClass::NoCoverage,
        CoverageClass::Unreadable,
    ] {
        assert_eq!(
            evaluate(Some(&limit), &points, start, end, coverage)?,
            QuotaForecast::Unknown
        );
    }
    assert_eq!(
        evaluate(Some(&limit), &points, start, end, CoverageClass::Fresh,)?,
        accepted
    );
    Ok(())
}

#[test]
fn usage_at_or_above_the_quota_limit_cannot_forecast_a_future_exhaustion()
-> Result<(), Box<dyn Error>> {
    let limit = quota("10", None)?;
    let over_limit = [point(0, Some("8"))?, point(2_000_000_000, Some("11"))?];
    let at_limit = [point(0, Some("8"))?, point(2_000_000_000, Some("10"))?];
    let start = timestamp(0)?;
    let end = timestamp(2_000_000_000)?;

    for points in [&over_limit, &at_limit] {
        assert_eq!(
            evaluate(Some(&limit), points, start, end, CoverageClass::Fresh,)?,
            QuotaForecast::Unknown
        );
    }
    Ok(())
}

#[test]
fn mismatched_observation_identity_is_rejected_before_forecasting() -> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let input = forecast_input(&limit)?;
    let valid = [point(0, Some("1"))?, point(2_000_000_000, Some("4"))?];
    let accepted = evaluate(
        Some(&limit),
        &valid,
        timestamp(0)?,
        timestamp(2_000_000_000)?,
        CoverageClass::Fresh,
    )?;
    assert_eq!(accepted, forecast_at(2_666_666_667)?);
    let outside = [
        point(0, Some("1"))?,
        point(2_000_000_000, Some("4"))?,
        observation(
            2_000_000_001,
            Some("4"),
            "210987654321",
            "us-west-2",
            "L-1",
            "Count",
        )?,
    ];
    assert!(matches!(
        QuotaForecastPairing::new(&input, &outside),
        Err(QuotaForecastPairingError::AccountMismatch)
    ));
    let cases = [
        (
            observation(0, Some("1"), "210987654321", "us-west-2", "L-1", "Count")?,
            QuotaForecastPairingError::AccountMismatch,
        ),
        (
            observation(0, Some("1"), "123456789012", "eu-west-1", "L-1", "Count")?,
            QuotaForecastPairingError::RegionMismatch,
        ),
        (
            observation(0, Some("1"), "123456789012", "us-west-2", "L-2", "Count")?,
            QuotaForecastPairingError::CodeMismatch,
        ),
        (
            observation(
                0,
                Some("1"),
                "123456789012",
                "us-west-2",
                "L-1",
                "requests/second",
            )?,
            QuotaForecastPairingError::UnitMismatch,
        ),
        (
            observation_with_identity(
                0,
                Some("1"),
                "123456789012",
                "us-west-2",
                "L-1",
                "Count",
                "s3",
                "2026-12",
            )?,
            QuotaForecastPairingError::ServiceMismatch,
        ),
        (
            observation_with_identity(
                0,
                Some("1"),
                "123456789012",
                "us-west-2",
                "L-1",
                "Count",
                "ec2",
                "2026-11",
            )?,
            QuotaForecastPairingError::PeriodMismatch,
        ),
    ];

    for (observation, expected_error) in cases {
        assert!(matches!(
            QuotaForecastPairing::new(&input, &[observation]),
            Err(actual_error) if actual_error == expected_error
        ));
    }

    let foreign = [
        observation(0, Some("1"), "210987654321", "us-west-2", "L-1", "Count")?,
        observation(
            2_000_000_000,
            Some("4"),
            "210987654321",
            "us-west-2",
            "L-1",
            "Count",
        )?,
    ];
    assert!(matches!(
        QuotaForecastPairing::new(&input, &foreign),
        Err(QuotaForecastPairingError::AccountMismatch)
    ));
    let mixed_service = [
        valid[0].clone(),
        observation_with_identity(
            2_000_000_000,
            Some("4"),
            "123456789012",
            "us-west-2",
            "L-1",
            "Count",
            "s3",
            "2026-12",
        )?,
    ];
    assert!(matches!(
        QuotaForecastPairing::new(&input, &mixed_service),
        Err(QuotaForecastPairingError::ServiceMismatch)
    ));
    let mixed_period = [
        valid[0].clone(),
        observation_with_identity(
            2_000_000_000,
            Some("4"),
            "123456789012",
            "us-west-2",
            "L-1",
            "Count",
            "ec2",
            "2026-11",
        )?,
    ];
    assert!(matches!(
        QuotaForecastPairing::new(&input, &mixed_period),
        Err(QuotaForecastPairingError::PeriodMismatch)
    ));
    assert_eq!(
        evaluate(
            Some(&limit),
            &valid,
            timestamp(0)?,
            timestamp(2_000_000_000)?,
            CoverageClass::Fresh,
        )?,
        accepted
    );
    Ok(())
}

#[test]
fn quota_identity_mismatches_are_rejected_even_when_units_match() -> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let input = forecast_input(&limit)?;
    let cases = [
        (
            observation(0, Some("1"), "210987654321", "us-west-2", "L-1", "Count")?,
            QuotaForecastPairingError::AccountMismatch,
        ),
        (
            observation(0, Some("1"), "123456789012", "eu-west-1", "L-1", "Count")?,
            QuotaForecastPairingError::RegionMismatch,
        ),
        (
            observation(0, Some("1"), "123456789012", "us-west-2", "L-2", "Count")?,
            QuotaForecastPairingError::CodeMismatch,
        ),
    ];

    for (observation, expected_error) in cases {
        assert!(matches!(
            QuotaForecastPairing::new(&input, &[observation]),
            Err(actual_error) if actual_error == expected_error
        ));
    }

    let foreign = [
        observation(0, Some("1"), "210987654321", "us-west-2", "L-1", "Count")?,
        observation(
            2_000_000_000,
            Some("4"),
            "210987654321",
            "us-west-2",
            "L-1",
            "Count",
        )?,
    ];
    assert!(matches!(
        QuotaForecastPairing::new(&input, &foreign),
        Err(QuotaForecastPairingError::AccountMismatch)
    ));
    Ok(())
}

#[test]
fn mismatched_observation_unit_is_rejected_before_forecasting() -> Result<(), Box<dyn Error>> {
    let limit = quota("5", None)?;
    let input = forecast_input(&limit)?;
    let mismatch = [
        observation(
            0,
            Some("1"),
            "123456789012",
            "us-west-2",
            "L-1",
            "requests/second",
        )?,
        observation(
            2_000_000_000,
            Some("4"),
            "123456789012",
            "us-west-2",
            "L-1",
            "requests/second",
        )?,
    ];
    assert!(matches!(
        QuotaForecastPairing::new(&input, &mismatch),
        Err(QuotaForecastPairingError::UnitMismatch)
    ));
    Ok(())
}

#[test]
fn quota_period_requires_canonical_valid_year_and_month() -> Result<(), Box<dyn Error>> {
    assert!(QuotaPeriod::parse("2026-12").is_ok());
    for invalid in ["026-12", "2026-1", "2026-00", "2026-13", "0000-01"] {
        assert!(QuotaPeriod::parse(invalid).is_err());
    }
    Ok(())
}

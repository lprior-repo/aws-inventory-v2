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

use inventory_assessment::ops::quota_trend::{QuotaTrendDirection, summarize_quota_trend};
use inventory_assessment::ops::quota_usage_window::{
    QuotaUsagePoint, UtcWindow, select_quota_usage_window,
};
use inventory_assessment::ops::quota_value::{QuotaQuantity, QuotaUnit};
use time::OffsetDateTime;

fn timestamp(seconds: i64) -> Result<OffsetDateTime, time::error::ComponentRange> {
    OffsetDateTime::from_unix_timestamp(seconds)
}

fn point(seconds: i64, usage: Option<&str>) -> Result<QuotaUsagePoint, Box<dyn Error>> {
    let parsed_usage = usage.map(QuotaQuantity::parse).transpose()?;
    Ok(QuotaUsagePoint::new(timestamp(seconds)?, parsed_usage))
}

#[test]
fn selected_observations_produce_exact_first_last_summary_and_extrema() -> Result<(), Box<dyn Error>>
{
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(10)?, timestamp(30)?)?;
    let points = [
        point(30, Some("1.5"))?,
        point(9, Some("999"))?,
        point(20, Some("9"))?,
        point(10, Some("2.000001"))?,
        point(31, Some("999"))?,
        point(15, None)?,
    ];

    let selected = select_quota_usage_window(&unit, &points, window)?;
    let mut observations = selected.observations();
    let [Some(first), Some(unknown), Some(middle), Some(last)] = [
        observations.next(),
        observations.next(),
        observations.next(),
        observations.next(),
    ] else {
        return Err("the inclusive window must select its four observations".into());
    };
    assert!(observations.next().is_none());
    assert_eq!(first.timestamp().unix_timestamp(), 10);
    assert_eq!(
        first
            .usage()
            .map(|usage| (usage.coefficient(), usage.scale())),
        Some((2_000_001, 6))
    );
    assert_eq!(unknown.timestamp().unix_timestamp(), 15);
    assert_eq!(unknown.usage(), None);
    assert_eq!(middle.timestamp().unix_timestamp(), 20);
    assert_eq!(last.timestamp().unix_timestamp(), 30);
    assert_eq!(
        last.usage()
            .map(|usage| (usage.coefficient(), usage.scale())),
        Some((15, 1))
    );

    let samples = [first.usage(), unknown.usage(), middle.usage(), last.usage()];
    let Some(summary) = summarize_quota_trend(&samples) else {
        return Err("known observations must produce a summary".into());
    };

    assert_eq!(summary.minimum(), QuotaQuantity::parse("1.5")?);
    assert_eq!(summary.maximum(), QuotaQuantity::parse("9")?);
    let Some(change) = summary.net_change() else {
        return Err("two known endpoint observations must produce a net change".into());
    };
    assert_eq!(change.direction(), QuotaTrendDirection::Decrease);
    assert_eq!(change.whole(), 0);
    assert_eq!(change.fractional(), 500_001);
    assert_eq!(change.scale(), 6);
    Ok(())
}

#[test]
fn missing_and_partial_observations_do_not_reuse_a_success_and_recovery_is_exact()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(10)?, timestamp(30)?)?;
    let points = [
        point(10, Some("4"))?,
        point(20, None)?,
        point(30, Some("8"))?,
    ];
    let selected = select_quota_usage_window(&unit, &points, window)?;
    let mut observations = selected.observations();
    let [Some(first), Some(unknown), Some(last)] = [
        observations.next(),
        observations.next(),
        observations.next(),
    ] else {
        return Err("the window must select all three observations".into());
    };
    assert!(observations.next().is_none());
    let accepted = summarize_quota_trend(&[first.usage(), unknown.usage(), last.usage()]);
    let Some(summary) = accepted else {
        return Err("partial known observations must produce a summary".into());
    };
    assert_eq!(summary.minimum(), QuotaQuantity::parse("4")?);
    assert_eq!(summary.maximum(), QuotaQuantity::parse("8")?);
    let Some(change) = summary.net_change() else {
        return Err("two known observations must produce a net change".into());
    };
    assert_eq!(change.direction(), QuotaTrendDirection::Increase);
    assert_eq!(change.whole(), 4);
    assert_eq!(change.fractional(), 0);
    assert_eq!(change.scale(), 6);

    let missing_points = [point(10, None)?, point(20, None)?];
    let missing = select_quota_usage_window(&unit, &missing_points, window)?;
    let mut missing_observations = missing.observations();
    let [Some(missing_first), Some(missing_last)] =
        [missing_observations.next(), missing_observations.next()]
    else {
        return Err("the missing-evidence window must retain both timestamps".into());
    };
    assert!(missing_observations.next().is_none());
    assert_eq!(
        summarize_quota_trend(&[missing_first.usage(), missing_last.usage()]),
        None
    );
    assert_eq!(summarize_quota_trend(&[]), None);

    let recovered = select_quota_usage_window(&unit, &points, window)?;
    let mut recovered_observations = recovered.observations();
    let [
        Some(recovered_first),
        Some(recovered_unknown),
        Some(recovered_last),
    ] = [
        recovered_observations.next(),
        recovered_observations.next(),
        recovered_observations.next(),
    ]
    else {
        return Err("recovery must select all three observations".into());
    };
    assert!(recovered_observations.next().is_none());
    assert_eq!(
        summarize_quota_trend(&[
            recovered_first.usage(),
            recovered_unknown.usage(),
            recovered_last.usage(),
        ]),
        accepted
    );
    Ok(())
}

#[test]
fn fourth_known_sample_is_the_endpoint_even_when_neither_extreme() -> Result<(), Box<dyn Error>> {
    let samples = [
        None,
        Some(QuotaQuantity::parse("1")?),
        Some(QuotaQuantity::parse("9")?),
        Some(QuotaQuantity::parse("2")?),
        None,
        Some(QuotaQuantity::parse("3")?),
        None,
    ];
    let summary = summarize_quota_trend(&samples).ok_or("missing known observations")?;
    assert_eq!(summary.minimum(), QuotaQuantity::parse("1")?);
    assert_eq!(summary.maximum(), QuotaQuantity::parse("9")?);
    let change = summary.net_change().ok_or("missing endpoint change")?;
    assert_eq!(change.direction(), QuotaTrendDirection::Increase);
    assert_eq!(
        (change.whole(), change.fractional(), change.scale()),
        (2, 0, 6)
    );
    Ok(())
}

#[test]
fn one_known_observation_has_extrema_but_no_net_change() -> Result<(), Box<dyn Error>> {
    let only = QuotaQuantity::parse("7.250000")?;
    let Some(summary) = summarize_quota_trend(&[Some(only)]) else {
        return Err("one known observation must retain its extrema".into());
    };

    assert_eq!(summary.minimum(), only);
    assert_eq!(summary.maximum(), only);
    assert_eq!(summary.net_change(), None);
    Ok(())
}

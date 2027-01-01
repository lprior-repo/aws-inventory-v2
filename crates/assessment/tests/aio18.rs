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

use inventory_assessment::ops::quota_usage_window::{
    QuotaUsagePoint, QuotaUsageWindowError, UtcWindow, select_quota_usage_window,
};
use inventory_assessment::ops::quota_value::{QuotaQuantity, QuotaUnit};
use proptest::prelude::*;
use time::{Date, Duration, Month, OffsetDateTime, Time, UtcOffset};

fn timestamp(seconds: i64) -> Result<OffsetDateTime, time::error::ComponentRange> {
    OffsetDateTime::from_unix_timestamp(seconds)
}

fn timestamp_nanos(nanoseconds: i128) -> Result<OffsetDateTime, time::error::ComponentRange> {
    OffsetDateTime::from_unix_timestamp_nanos(nanoseconds)
}

fn point(seconds: i64, usage: Option<&str>) -> Result<QuotaUsagePoint, Box<dyn Error>> {
    let parsed_usage = usage.map(QuotaQuantity::parse).transpose()?;
    Ok(QuotaUsagePoint::new(timestamp(seconds)?, parsed_usage))
}

fn point_from_timestamp(
    timestamp: OffsetDateTime,
    usage: Option<&str>,
) -> Result<QuotaUsagePoint, Box<dyn Error>> {
    let parsed_usage = usage.map(QuotaQuantity::parse).transpose()?;
    Ok(QuotaUsagePoint::new(timestamp, parsed_usage))
}

fn observations(
    result: &inventory_assessment::ops::quota_usage_window::QuotaUsageWindow<'_>,
) -> Vec<QuotaUsagePoint> {
    result.observations().copied().collect()
}

#[test]
fn in_window_points_are_returned_in_timestamp_order_with_boundaries_and_missing_values()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("requests/second")?;
    let window = UtcWindow::new(timestamp(100)?, timestamp(300)?)?;
    let points = [
        point(300, Some("12.5"))?,
        point(200, None)?,
        point(99, Some("999"))?,
        point(100, Some("2"))?,
        point(200, Some("8"))?,
        point(301, Some("999"))?,
    ];

    let selected = select_quota_usage_window(&unit, &points, window)?;
    let actual = observations(&selected);
    assert_eq!(actual, vec![points[3], points[1], points[4], points[0]]);
    assert_eq!(selected.observation_count(), 4);
    assert_eq!(selected.unit().as_str(), "requests/second");
    assert_eq!(actual.get(1).map(QuotaUsagePoint::usage), Some(None));
    assert_eq!(
        actual.first().map(QuotaUsagePoint::timestamp),
        Some(timestamp(100)?)
    );
    assert_eq!(
        actual.last().map(QuotaUsagePoint::timestamp),
        Some(timestamp(300)?)
    );
    Ok(())
}

#[test]
fn selected_points_borrow_the_exact_matching_source_entries() -> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(10)?, timestamp(20)?)?;
    let points = [
        point(20, Some("3"))?,
        point(15, None)?,
        point(10, Some("1"))?,
        point(15, None)?,
        point(9, Some("99"))?,
    ];

    let selected = select_quota_usage_window(&unit, &points, window)?;
    let actual = selected.observations().collect::<Vec<_>>();
    let expected = [&points[2], &points[1], &points[3], &points[0]];
    assert_eq!(actual.len(), expected.len());
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(item_actual, item_expected)| std::ptr::eq(*item_actual, item_expected))
    );
    assert_eq!(selected.unit().as_str(), "Count");
    Ok(())
}

#[test]
fn repeating_the_accepted_selection_preserves_the_consumers_observable_result()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(10)?, timestamp(20)?)?;
    let points = [
        point(10, Some("1"))?,
        point(15, None)?,
        point(20, Some("3"))?,
    ];

    let first = select_quota_usage_window(&unit, &points, window)?;
    let second = select_quota_usage_window(&unit, &points, window)?;
    let expected = vec![points[0], points[1], points[2]];
    assert_eq!(observations(&first).as_slice(), expected.as_slice());
    assert_eq!(observations(&second).as_slice(), expected.as_slice());
    assert_eq!(second.observation_count(), expected.len());
    assert_eq!(second.unit().as_str(), "Count");
    Ok(())
}

#[test]
fn same_source_can_repeat_then_select_a_changed_window_and_its_exact_endpoint()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let source = [
        point(20, Some("3"))?,
        point(15, None)?,
        point(10, Some("1"))?,
    ];
    let accepted_window = UtcWindow::new(timestamp(10)?, timestamp(20)?)?;
    let accepted = select_quota_usage_window(&unit, &source, accepted_window)?;
    let repeated = select_quota_usage_window(&unit, &source, accepted_window)?;
    let expected = vec![source[2], source[1], source[0]];
    assert_eq!(observations(&accepted), expected);
    assert_eq!(observations(&repeated), expected);

    let changed_window = UtcWindow::new(timestamp(30)?, timestamp(40)?)?;
    let adverse = select_quota_usage_window(&unit, &source, changed_window)?;
    assert_eq!(adverse.observation_count(), 0);
    assert!(observations(&adverse).is_empty());

    let endpoint = timestamp(15)?;
    let endpoint_window = UtcWindow::new(endpoint, endpoint)?;
    let boundary = select_quota_usage_window(&unit, &source, endpoint_window)?;
    assert_eq!(observations(&boundary), vec![source[1]]);
    assert_eq!(
        boundary
            .observations()
            .next()
            .and_then(QuotaUsagePoint::usage),
        None
    );
    Ok(())
}

#[test]
fn empty_window_after_success_has_no_observations_or_invented_zero() -> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(100)?, timestamp(200)?)?;
    let accepted_points = [point(150, Some("7"))?];
    let accepted = select_quota_usage_window(&unit, &accepted_points, window)?;
    assert_eq!(observations(&accepted), accepted_points);

    let outside_points = [point(99, Some("0"))?, point(201, Some("0"))?];
    let adverse = select_quota_usage_window(&unit, &outside_points, window)?;
    assert_eq!(adverse.observation_count(), 0);
    assert_eq!(observations(&adverse), Vec::<QuotaUsagePoint>::new());
    Ok(())
}

#[test]
fn mixed_offsets_and_nanosecond_adjacent_points_respect_inclusive_utc_bounds()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("requests/second")?;
    let start = timestamp_nanos(10)?.to_offset(UtcOffset::from_hms(3, 0, 0)?);
    let end = timestamp_nanos(20)?.to_offset(UtcOffset::from_hms(-4, 0, 0)?);
    let window = UtcWindow::new(start, end)?;
    assert_eq!(window.start().offset(), UtcOffset::UTC);
    assert_eq!(window.end().offset(), UtcOffset::UTC);
    let points = [
        point_from_timestamp(
            timestamp_nanos(20)?.to_offset(UtcOffset::from_hms(2, 0, 0)?),
            Some("2"),
        )?,
        point_from_timestamp(
            timestamp_nanos(9)?.to_offset(UtcOffset::from_hms(-5, 0, 0)?),
            Some("99"),
        )?,
        point_from_timestamp(
            timestamp_nanos(10)?.to_offset(UtcOffset::from_hms(-1, 0, 0)?),
            Some("1"),
        )?,
        point_from_timestamp(
            timestamp_nanos(15)?.to_offset(UtcOffset::from_hms(5, 0, 0)?),
            None,
        )?,
        point_from_timestamp(
            timestamp_nanos(21)?.to_offset(UtcOffset::from_hms(1, 0, 0)?),
            Some("99"),
        )?,
    ];

    let selected = select_quota_usage_window(&unit, &points, window)?;
    assert_eq!(selected.window().start().offset(), UtcOffset::UTC);
    assert_eq!(selected.window().end().offset(), UtcOffset::UTC);
    let actual = observations(&selected);
    assert_eq!(actual.as_slice(), &[points[2], points[3], points[0]]);
    assert_eq!(actual.get(1).map(QuotaUsagePoint::usage), Some(None));
    assert_eq!(
        actual.first().map(QuotaUsagePoint::timestamp),
        Some(timestamp_nanos(10)?)
    );
    assert_eq!(
        actual.last().map(QuotaUsagePoint::timestamp),
        Some(timestamp_nanos(20)?)
    );
    Ok(())
}

#[test]
fn consuming_iterator_preserves_timestamped_samples_across_adjacent_utc_dates()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let plus_two = UtcOffset::from_hms(2, 0, 0)?;
    let minus_two = UtcOffset::from_hms(-2, 0, 0)?;
    let minus_five = UtcOffset::from_hms(-5, 0, 0)?;
    let plus_three = UtcOffset::from_hms(3, 0, 0)?;
    let plus_nine = UtcOffset::from_hms(9, 0, 0)?;
    let start_local = OffsetDateTime::new_in_offset(
        Date::from_calendar_date(2026, Month::January, 1)?,
        Time::from_hms_nano(1, 59, 59, 999_999_999)?,
        plus_two,
    );
    let end_local = OffsetDateTime::new_in_offset(
        Date::from_calendar_date(2025, Month::December, 31)?,
        Time::from_hms_nano(19, 0, 0, 1)?,
        minus_five,
    );
    let window = UtcWindow::new(start_local, end_local)?;
    assert_eq!(
        window.start().date(),
        Date::from_calendar_date(2025, Month::December, 31)?
    );
    assert_eq!(
        window.end().date(),
        Date::from_calendar_date(2026, Month::January, 1)?
    );

    let points = [
        point_from_timestamp(
            OffsetDateTime::new_in_offset(
                Date::from_calendar_date(2026, Month::January, 1)?,
                Time::from_hms(3, 0, 0)?,
                plus_three,
            ),
            Some("2"),
        )?,
        point_from_timestamp(
            OffsetDateTime::new_in_offset(
                Date::from_calendar_date(2026, Month::January, 1)?,
                Time::from_hms_nano(9, 0, 0, 1)?,
                plus_nine,
            ),
            Some("3"),
        )?,
        point_from_timestamp(
            OffsetDateTime::new_in_offset(
                Date::from_calendar_date(2026, Month::January, 1)?,
                Time::from_hms_nano(9, 0, 0, 2)?,
                plus_nine,
            ),
            Some("900"),
        )?,
        point_from_timestamp(
            OffsetDateTime::new_in_offset(
                Date::from_calendar_date(2025, Month::December, 31)?,
                Time::from_hms_nano(21, 59, 59, 999_999_999)?,
                minus_two,
            ),
            None,
        )?,
        point_from_timestamp(
            OffsetDateTime::new_in_offset(
                Date::from_calendar_date(2025, Month::December, 31)?,
                Time::from_hms_nano(18, 59, 59, 999_999_998)?,
                minus_five,
            ),
            Some("800"),
        )?,
        point_from_timestamp(
            OffsetDateTime::new_in_offset(
                Date::from_calendar_date(2025, Month::December, 31)?,
                Time::from_hms(19, 0, 0)?,
                minus_five,
            ),
            Some("4"),
        )?,
    ];

    let selected = select_quota_usage_window(&unit, &points, window)?;
    assert_eq!(
        UtcWindow::new(end_local, start_local),
        Err(QuotaUsageWindowError::InvalidWindow)
    );
    let actual = selected.observations().collect::<Vec<_>>();
    let expected = [&points[3], &points[0], &points[5], &points[1]];
    assert_eq!(actual.len(), expected.len());
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(item_actual, item_expected)| std::ptr::eq(*item_actual, item_expected))
    );
    let consumed_samples = actual
        .iter()
        .map(|point| (point.timestamp().unix_timestamp_nanos(), point.usage()))
        .collect::<Vec<_>>();
    let expected_samples = expected
        .iter()
        .map(|point| (point.timestamp().unix_timestamp_nanos(), point.usage()))
        .collect::<Vec<_>>();
    assert_eq!(consumed_samples, expected_samples);
    assert_eq!(actual[1].timestamp().offset(), plus_three);
    assert_eq!(actual[2].timestamp().offset(), minus_five);
    assert_eq!(actual[0].usage(), None);
    Ok(())
}

#[test]
fn utc_endpoint_conversion_out_of_range_is_a_typed_error() -> Result<(), Box<dyn Error>> {
    let start = timestamp(0)?;
    let end = OffsetDateTime::new_in_offset(
        Date::MAX,
        Time::from_hms(23, 30, 0)?,
        UtcOffset::from_hms(-1, 0, 0)?,
    );
    assert_eq!(
        UtcWindow::new(start, end),
        Err(QuotaUsageWindowError::UtcConversionOutOfRange)
    );
    Ok(())
}

#[test]
fn utc_start_conversion_out_of_range_is_rejected_with_a_valid_end() -> Result<(), Box<dyn Error>> {
    let offset = UtcOffset::from_hms(1, 0, 0)?;
    let end = OffsetDateTime::UNIX_EPOCH;
    let valid_start = OffsetDateTime::new_in_offset(Date::MIN, Time::from_hms(1, 0, 0)?, offset);
    let window = UtcWindow::new(valid_start, end)?;
    assert_eq!(window.start().date(), Date::MIN);
    assert_eq!(window.start().time(), Time::MIDNIGHT);
    assert_eq!(window.start().offset(), UtcOffset::UTC);
    assert_eq!(window.end(), end);

    let invalid_start = OffsetDateTime::new_in_offset(Date::MIN, Time::MIDNIGHT, offset);
    assert_eq!(
        UtcWindow::new(invalid_start, end),
        Err(QuotaUsageWindowError::UtcConversionOutOfRange)
    );
    Ok(())
}

#[test]
fn invalid_window_is_rejected_and_equal_endpoints_are_inclusive() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        UtcWindow::new(timestamp(2)?, timestamp(1)?),
        Err(QuotaUsageWindowError::InvalidWindow)
    );
    let unit = QuotaUnit::parse("Count")?;
    let instant = timestamp(5)?;
    let window = UtcWindow::new(instant, instant)?;
    let points = [point(4, Some("1"))?, point(5, None)?, point(6, Some("2"))?];
    let selected = select_quota_usage_window(&unit, &points, window)?;
    assert_eq!(observations(&selected), vec![points[1]]);
    assert_eq!(
        selected
            .observations()
            .next()
            .and_then(QuotaUsagePoint::usage),
        None
    );
    Ok(())
}

#[test]
fn no_matching_points_produce_empty_observations_even_for_a_large_series()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(1)?, timestamp(1)?)?;
    let outside = vec![point(0, Some("7"))?; 513];

    let selected = select_quota_usage_window(&unit, &outside, window)?;
    assert_eq!(selected.observation_count(), 0);
    assert!(observations(&selected).is_empty());
    Ok(())
}

#[test]
fn more_than_512_matching_points_are_returned_as_an_ordered_projection()
-> Result<(), Box<dyn Error>> {
    let unit = QuotaUnit::parse("Count")?;
    let window = UtcWindow::new(timestamp(0)?, timestamp(512)?)?;
    let source = (0..513)
        .rev()
        .map(|second| point(second, None))
        .collect::<Result<Vec<_>, _>>()?;

    let selected = select_quota_usage_window(&unit, &source, window)?;
    let actual = observations(&selected);
    let expected = source.iter().rev().copied().collect::<Vec<_>>();
    assert_eq!(actual, expected);
    assert_eq!(selected.observation_count(), 513);
    assert_eq!(selected.unit().as_str(), "Count");
    assert!(actual.iter().all(|point| point.usage().is_none()));
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_accepted_points_are_exactly_the_inclusive_sorted_projection(
        start in -1_000_i64..=1_000,
        span in 0_i64..=100,
        raw_points in prop::collection::vec((-1_100_i64..=1_100, prop::option::of(0_u8..=100)), 0..=128),
    ) {
        let Some(end) = start.checked_add(span) else {
            return Err(TestCaseError::fail("bounded window arithmetic overflowed"));
        };
        let Some(start_at) = OffsetDateTime::UNIX_EPOCH.checked_add(Duration::seconds(start)) else {
            return Err(TestCaseError::fail("bounded start timestamp was invalid"));
        };
        let Some(end_at) = OffsetDateTime::UNIX_EPOCH.checked_add(Duration::seconds(end)) else {
            return Err(TestCaseError::fail("bounded end timestamp was invalid"));
        };
        let window = UtcWindow::new(start_at, end_at)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let unit = QuotaUnit::parse("requests/second")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let points = raw_points.iter().map(|(seconds, value)| {
            let timestamp = OffsetDateTime::UNIX_EPOCH
                .checked_add(Duration::seconds(*seconds))?;
            let usage = (*value)
                .map(|number| QuotaQuantity::parse(&number.to_string()))
                .transpose()
                .ok()?;
            Some(QuotaUsagePoint::new(timestamp, usage))
        }).collect::<Option<Vec<_>>>();
        let Some(present_points) = points else {
            return Err(TestCaseError::fail("bounded generated point was invalid"));
        };
        let selected = select_quota_usage_window(&unit, &present_points, window)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let actual = observations(&selected);
        let mut expected = present_points.iter()
            .filter(|point| point.timestamp() >= start_at && point.timestamp() <= end_at)
            .copied()
            .collect::<Vec<_>>();
        expected.sort_by_key(QuotaUsagePoint::timestamp);
        prop_assert_eq!(actual.as_slice(), expected.as_slice());
        prop_assert_eq!(selected.observation_count(), expected.len());
        prop_assert!(actual.windows(2).all(|pair| matches!(
            pair,
            [left, right] if left.timestamp() <= right.timestamp()
        )));
        prop_assert_eq!(selected.unit().as_str(), "requests/second");
    }

    #[test]
    fn accepted_then_empty_input_never_reuses_a_previous_success(
        start in -100_i64..=100,
        span in 0_i64..=20,
    ) {
        let Some(end) = start.checked_add(span) else {
            return Err(TestCaseError::fail("bounded window arithmetic overflowed"));
        };
        let Some(start_at) = OffsetDateTime::UNIX_EPOCH.checked_add(Duration::seconds(start)) else {
            return Err(TestCaseError::fail("bounded start timestamp was invalid"));
        };
        let Some(end_at) = OffsetDateTime::UNIX_EPOCH.checked_add(Duration::seconds(end)) else {
            return Err(TestCaseError::fail("bounded end timestamp was invalid"));
        };
        let Some(before) = start.checked_sub(1) else {
            return Err(TestCaseError::fail("bounded outside timestamp was invalid"));
        };
        let Some(after) = end.checked_add(1) else {
            return Err(TestCaseError::fail("bounded outside timestamp was invalid"));
        };
        let Some(outside_before) = OffsetDateTime::UNIX_EPOCH.checked_add(Duration::seconds(before)) else {
            return Err(TestCaseError::fail("bounded outside timestamp was invalid"));
        };
        let Some(outside_after) = OffsetDateTime::UNIX_EPOCH.checked_add(Duration::seconds(after)) else {
            return Err(TestCaseError::fail("bounded outside timestamp was invalid"));
        };
        let window = UtcWindow::new(start_at, end_at)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let unit = QuotaUnit::parse("Count")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let quantity = QuotaQuantity::parse("5")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let good_points = [QuotaUsagePoint::new(start_at, Some(quantity))];
        let good_result = select_quota_usage_window(&unit, &good_points, window)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(observations(&good_result), good_points);
        prop_assert_eq!(good_result.unit().as_str(), "Count");

        let adverse_points = [
            QuotaUsagePoint::new(outside_before, Some(QuotaQuantity::parse("0").map_err(|error| TestCaseError::fail(error.to_string()))?)),
            QuotaUsagePoint::new(outside_after, Some(QuotaQuantity::parse("0").map_err(|error| TestCaseError::fail(error.to_string()))?)),
        ];
        let adverse = select_quota_usage_window(&unit, &adverse_points, window)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(adverse.observation_count(), 0);
        prop_assert!(observations(&adverse).is_empty());
    }
}

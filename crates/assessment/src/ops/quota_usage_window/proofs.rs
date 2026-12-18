use super::decision::{SelectionKey, key_order, select_key, timestamp_in_window};
use super::{
    QuotaQuantity, QuotaUnit, QuotaUsagePoint, QuotaUsageWindowError, UtcWindow,
    select_quota_usage_window,
};
use time::{Date, OffsetDateTime, Time, UtcOffset};

fn timestamp(seconds: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(seconds).ok()
}

fn timestamp_nanos(nanoseconds: i16) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(nanoseconds)).ok()
}

fn quantity() -> Option<QuotaQuantity> {
    QuotaQuantity::parse("1").ok()
}

#[kani::proof]
#[kani::unwind(7)]
fn public_selection_orders_three_rows_with_ties_and_adjacent_utc_points() {
    let offsets = kani::any::<[u8; 3]>();
    let timestamps = offsets.map(|offset| 10 + i16::from(offset % 11));
    let (
        Some(first),
        Some(second),
        Some(third),
        Some(before),
        Some(start),
        Some(end),
        Some(after),
        Ok(unit),
    ) = (
        timestamp_nanos(timestamps[0]),
        timestamp_nanos(timestamps[1]),
        timestamp_nanos(timestamps[2]),
        timestamp_nanos(9),
        timestamp_nanos(10),
        timestamp_nanos(20),
        timestamp_nanos(21),
        QuotaUnit::parse("Count"),
    )
    else {
        assert!(false);
        return;
    };
    let window = match UtcWindow::new(start, end) {
        Ok(window) => window,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let points = [
        QuotaUsagePoint::new(after, None),
        QuotaUsagePoint::new(first, None),
        QuotaUsagePoint::new(second, None),
        QuotaUsagePoint::new(before, None),
        QuotaUsagePoint::new(third, None),
    ];
    kani::cover!(
        timestamps == [10, 15, 20],
        "selected [10,15,20] exercises the three-row retired right-child heap case"
    );
    kani::cover!(
        timestamps[0] == timestamps[1],
        "matching timestamps exercise source-order tie handling"
    );
    kani::cover!(
        points[3].timestamp().unix_timestamp_nanos() + 1 == window.start().unix_timestamp_nanos()
            && window.end().unix_timestamp_nanos() + 1
                == points[0].timestamp().unix_timestamp_nanos(),
        "adjacent UTC points just outside both inclusive endpoints are present"
    );

    let selected = match select_quota_usage_window(&unit, &points, window) {
        Ok(selected) => selected,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(selected.observation_count(), 3);
    let mut observations = selected.observations();
    let (Some(first), Some(second), Some(third)) = (
        observations.next(),
        observations.next(),
        observations.next(),
    ) else {
        assert!(false);
        return;
    };
    assert!(observations.next().is_none());
    assert!(
        (
            first.timestamp().unix_timestamp_nanos(),
            points.iter().position(|point| core::ptr::eq(point, first))
        ) <= (
            second.timestamp().unix_timestamp_nanos(),
            points.iter().position(|point| core::ptr::eq(point, second))
        )
    );
    assert!(
        (
            second.timestamp().unix_timestamp_nanos(),
            points.iter().position(|point| core::ptr::eq(point, second))
        ) <= (
            third.timestamp().unix_timestamp_nanos(),
            points.iter().position(|point| core::ptr::eq(point, third))
        )
    );
    for selected in [first, second, third] {
        let selected_ns = selected.timestamp().unix_timestamp_nanos();
        assert!(window.start().unix_timestamp_nanos() <= selected_ns);
        assert!(selected_ns <= window.end().unix_timestamp_nanos());
        assert!(points.iter().any(|point| core::ptr::eq(point, selected)));
        assert!(selected.usage().is_none());
    }
    assert!(!core::ptr::eq(first, second));
    assert!(!core::ptr::eq(first, third));
    assert!(!core::ptr::eq(second, third));
}

#[kani::proof]
#[kani::unwind(16)]
fn public_selection_includes_boundaries_sorts_points_and_keeps_missing_usage() {
    let (Some(before), Some(start), Some(middle), Some(end), Some(after), Some(quantity), Ok(unit)) = (
        timestamp(9),
        timestamp(10),
        timestamp(15),
        timestamp(20),
        timestamp(21),
        quantity(),
        QuotaUnit::parse("Count"),
    ) else {
        assert!(false);
        return;
    };
    let window = match UtcWindow::new(start, end) {
        Ok(window) => window,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let points = [
        QuotaUsagePoint::new(after, Some(quantity)),
        QuotaUsagePoint::new(end, Some(quantity)),
        QuotaUsagePoint::new(middle, None),
        QuotaUsagePoint::new(start, Some(quantity)),
        QuotaUsagePoint::new(before, Some(quantity)),
    ];

    let selected = match select_quota_usage_window(&unit, &points, window) {
        Ok(selected) => selected,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut observations = selected.observations();
    assert_eq!(observations.next(), Some(&points[3]));
    assert_eq!(observations.next(), Some(&points[2]));
    assert_eq!(observations.next(), Some(&points[1]));
    assert!(observations.next().is_none());
    assert_eq!(selected.observation_count(), 3);
    assert_eq!(selected.unit().as_str(), "Count");
    assert_eq!(points[2].usage(), None);
    kani::cover!(
        selected.observation_count() == 3,
        "both endpoints and interior selected"
    );
    kani::cover!(points[2].usage().is_none(), "missing usage is preserved");

    let outside = [
        QuotaUsagePoint::new(before, Some(quantity)),
        QuotaUsagePoint::new(after, Some(quantity)),
    ];
    let adverse = match select_quota_usage_window(&unit, &outside, window) {
        Ok(adverse) => adverse,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(adverse.observation_count(), 0);
    assert!(adverse.observations().next().is_none());
    assert_eq!(adverse.unit().as_str(), "Count");
    kani::cover!(adverse.observation_count() == 0, "no matching observations");

    assert_eq!(
        UtcWindow::new(end, start),
        Err(QuotaUsageWindowError::InvalidWindow)
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn production_projection_orders_ties_stably_and_preserves_exact_matching_points() {
    let (
        Some(before),
        Some(start),
        Some(tied),
        Some(end),
        Some(after),
        Some(one),
        Some(three),
        Some(eight),
        Some(thirteen),
        Ok(unit),
    ) = (
        timestamp(9),
        timestamp(10),
        timestamp(15),
        timestamp(20),
        timestamp(21),
        QuotaQuantity::parse("1").ok(),
        QuotaQuantity::parse("3").ok(),
        QuotaQuantity::parse("8").ok(),
        QuotaQuantity::parse("13").ok(),
        QuotaUnit::parse("Count"),
    )
    else {
        assert!(false);
        return;
    };
    let window = match UtcWindow::new(start, end) {
        Ok(window) => window,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let points = [
        QuotaUsagePoint::new(tied, Some(three)),
        QuotaUsagePoint::new(start, None),
        QuotaUsagePoint::new(tied, Some(eight)),
        QuotaUsagePoint::new(end, Some(one)),
        QuotaUsagePoint::new(tied, Some(thirteen)),
        QuotaUsagePoint::new(before, Some(one)),
        QuotaUsagePoint::new(after, None),
    ];

    let selected = match select_quota_usage_window(&unit, &points, window) {
        Ok(selected) => selected,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut observations = selected.observations();
    assert_eq!(observations.next(), Some(&points[1]));
    assert_eq!(observations.next(), Some(&points[0]));
    assert_eq!(observations.next(), Some(&points[2]));
    assert_eq!(observations.next(), Some(&points[4]));
    assert_eq!(observations.next(), Some(&points[3]));
    assert!(observations.next().is_none());
    assert_eq!(selected.observation_count(), 5);
    assert_eq!(selected.unit().as_str(), "Count");
    assert_eq!(points[1].usage(), None);
    kani::cover!(
        points[0].timestamp() == points[2].timestamp()
            && points[2].timestamp() == points[4].timestamp(),
        "equal timestamps retain source order and distinct point contents"
    );
    kani::cover!(
        selected.observation_count() == 5,
        "exact in-window projection"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn public_selection_projects_symbolic_nanosecond_boundaries_and_rejects_adjacent_points() {
    let start_ns = i16::from(kani::any::<i8>());
    let end_ns = i16::from(kani::any::<i8>());
    let (Some(start), Some(end), Some(quantity), Ok(unit)) = (
        timestamp_nanos(start_ns),
        timestamp_nanos(end_ns),
        quantity(),
        QuotaUnit::parse("Count"),
    ) else {
        assert!(false);
        return;
    };

    if start_ns > end_ns {
        assert_eq!(
            UtcWindow::new(start, end),
            Err(QuotaUsageWindowError::InvalidWindow)
        );
        kani::cover!(start_ns > end_ns, "reversed public window is rejected");
        return;
    }

    let window = match UtcWindow::new(start, end) {
        Ok(window) => window,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let middle_ns = start_ns + (end_ns - start_ns) / 2;
    let before_ns = start_ns - 1;
    let after_ns = end_ns + 1;
    let (Some(before), Some(middle), Some(after)) = (
        timestamp_nanos(before_ns),
        timestamp_nanos(middle_ns),
        timestamp_nanos(after_ns),
    ) else {
        assert!(false);
        return;
    };
    let points = [
        QuotaUsagePoint::new(after, Some(quantity)),
        QuotaUsagePoint::new(end, Some(quantity)),
        QuotaUsagePoint::new(middle, None),
        QuotaUsagePoint::new(start, Some(quantity)),
        QuotaUsagePoint::new(before, Some(quantity)),
    ];
    let selected = match select_quota_usage_window(&unit, &points, window) {
        Ok(selected) => selected,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut observations = selected.observations();
    if start_ns == end_ns {
        assert_eq!(observations.next(), Some(&points[1]));
        assert_eq!(observations.next(), Some(&points[2]));
        assert_eq!(observations.next(), Some(&points[3]));
        kani::cover!(start_ns == end_ns, "collapsed public window is included");
    } else if middle_ns == start_ns {
        assert_eq!(observations.next(), Some(&points[2]));
        assert_eq!(observations.next(), Some(&points[3]));
        assert_eq!(observations.next(), Some(&points[1]));
    } else {
        assert_eq!(observations.next(), Some(&points[3]));
        assert_eq!(observations.next(), Some(&points[2]));
        assert_eq!(observations.next(), Some(&points[1]));
    }
    assert!(observations.next().is_none());
    assert_eq!(selected.observation_count(), 3);
    assert_eq!(points[2].usage(), None);
    kani::cover!(start_ns < end_ns, "nonempty public window is included");
    kani::cover!(
        selected.observation_count() == 3,
        "both exact nanosecond endpoints and interior selected"
    );
    kani::cover!(
        before_ns + 1 == start_ns && after_ns - 1 == end_ns,
        "adjacent nanosecond values surround the inclusive window"
    );
    kani::cover!(
        start_ns == 10 && end_ns == 20,
        "10ns and 20ns UTC endpoints exclude adjacent 9ns and 21ns points"
    );

    let Some(empty_at) = timestamp_nanos(end_ns + 2) else {
        assert!(false);
        return;
    };
    let empty_window = match UtcWindow::new(empty_at, empty_at) {
        Ok(window) => window,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let adverse = match select_quota_usage_window(&unit, &points, empty_window) {
        Ok(adverse) => adverse,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(adverse.observation_count(), 0);
    assert!(adverse.observations().next().is_none());
    kani::cover!(
        adverse.observation_count() == 0,
        "changed window has no matches"
    );
}

#[kani::proof]
fn utc_conversion_out_of_range_is_rejected_by_public_constructor() {
    let offset = match UtcOffset::from_hms(1, 0, 0) {
        Ok(offset) => offset,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let start = OffsetDateTime::new_in_offset(Date::MIN, Time::MIDNIGHT, offset);
    let result = UtcWindow::new(start, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(result, Err(QuotaUsageWindowError::UtcConversionOutOfRange));
    kani::cover!(
        matches!(result, Err(QuotaUsageWindowError::UtcConversionOutOfRange)),
        "UTC conversion range rejection is reached"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn public_constructor_accepts_exact_utc_date_limits_and_rejects_adjacent_overflow() {
    let upper = kani::any::<bool>();
    let (date, hours, exact, outside, utc) = if upper {
        (
            Date::MAX,
            -1,
            Time::from_hms_nano(22, 59, 59, 999_999_999),
            Time::from_hms(23, 0, 0),
            Time::from_hms_nano(23, 59, 59, 999_999_999),
        )
    } else {
        (
            Date::MIN,
            1,
            Time::from_hms(1, 0, 0),
            Time::from_hms_nano(0, 59, 59, 999_999_999),
            Ok(Time::MIDNIGHT),
        )
    };
    let (Ok(offset), Ok(exact), Ok(outside), Ok(utc)) =
        (UtcOffset::from_hms(hours, 0, 0), exact, outside, utc)
    else {
        assert!(false, "invalid date-limit fixture");
        return;
    };
    let exact = OffsetDateTime::new_in_offset(date, exact, offset);
    let outside = OffsetDateTime::new_in_offset(date, outside, offset);
    let epoch = OffsetDateTime::UNIX_EPOCH;
    let (valid, invalid) = if upper {
        (UtcWindow::new(epoch, exact), UtcWindow::new(epoch, outside))
    } else {
        (UtcWindow::new(exact, epoch), UtcWindow::new(outside, epoch))
    };
    assert_eq!(invalid, Err(QuotaUsageWindowError::UtcConversionOutOfRange));
    let Ok(window) = valid else {
        assert!(false, "exact UTC limit must be accepted");
        return;
    };
    let normalized = if upper { window.end() } else { window.start() };
    assert_eq!(normalized.date(), date);
    assert_eq!(normalized.time(), utc);
    assert_eq!(normalized.offset(), UtcOffset::UTC);
    kani::cover!(!upper, "earliest UTC instant and preceding nanosecond");
    kani::cover!(upper, "latest UTC instant and following nanosecond");
}

#[kani::proof]
fn inclusive_window_selection_keeps_boundary_points_and_rejects_adjacent_values() {
    let start = i16::from(kani::any::<i8>());
    let end = i16::from(kani::any::<i8>());
    let start_ns = i128::from(start);
    let end_ns = i128::from(end);

    if start <= end {
        assert_eq!(
            select_key(start_ns, start_ns, end_ns, 3),
            Some(SelectionKey {
                timestamp_ns: start_ns,
                source_index: 3,
            })
        );
        assert_eq!(
            select_key(end_ns, start_ns, end_ns, 4),
            Some(SelectionKey {
                timestamp_ns: end_ns,
                source_index: 4,
            })
        );
        kani::cover!(start == end, "degenerate valid window is reachable");
        kani::cover!(start < end, "nonempty valid window is reachable");
        kani::cover!(
            timestamp_in_window(start_ns, start_ns, end_ns),
            "start included"
        );
        kani::cover!(
            timestamp_in_window(end_ns, start_ns, end_ns),
            "end included"
        );

        if let Some(before_start) = start.checked_sub(1) {
            assert_eq!(
                select_key(i128::from(before_start), start_ns, end_ns, 0),
                None
            );
            kani::cover!(
                start > i16::MIN
                    && select_key(i128::from(before_start), start_ns, end_ns, 0).is_none(),
                "point immediately before start excluded"
            );
        }
        if let Some(after_end) = end.checked_add(1) {
            assert_eq!(select_key(i128::from(after_end), start_ns, end_ns, 0), None);
            kani::cover!(
                end < i16::MAX && select_key(i128::from(after_end), start_ns, end_ns, 0).is_none(),
                "point immediately after end excluded"
            );
        }
    } else {
        assert_eq!(select_key(start_ns, start_ns, end_ns, 0), None);
        kani::cover!(start > end, "invalid reversed window is reachable");
    }
}

#[kani::proof]
fn selection_key_order_is_timestamp_then_source_order() {
    let left = SelectionKey {
        timestamp_ns: i128::from(kani::any::<i16>()),
        source_index: usize::from(kani::any::<u8>()),
    };
    let right = SelectionKey {
        timestamp_ns: i128::from(kani::any::<i16>()),
        source_index: usize::from(kani::any::<u8>()),
    };

    assert_eq!(
        key_order(left, right),
        (left.timestamp_ns, left.source_index).cmp(&(right.timestamp_ns, right.source_index))
    );
    kani::cover!(
        left.timestamp_ns < right.timestamp_ns,
        "earlier point sorts first"
    );
    kani::cover!(
        left.timestamp_ns == right.timestamp_ns && left.source_index < right.source_index,
        "equal timestamps retain source order"
    );
    kani::cover!(key_order(left, right).is_eq(), "equal keys are reachable");
    kani::cover!(key_order(left, right).is_gt(), "later point sorts last");
}

#[kani::proof]
#[kani::unwind(516)]
fn no_matching_observations_in_513_inputs_are_empty() {
    let Ok(unit) = QuotaUnit::parse("Count") else {
        assert!(false);
        return;
    };
    let Some(source_time) = timestamp(0) else {
        assert!(false);
        return;
    };
    let Some(window_time) = timestamp(1) else {
        assert!(false);
        return;
    };
    let points = [QuotaUsagePoint::new(source_time, None); 513];
    let Ok(window) = UtcWindow::new(window_time, window_time) else {
        assert!(false);
        return;
    };
    let selected = match select_quota_usage_window(&unit, &points, window) {
        Ok(selected) => selected,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(selected.observation_count(), 0);
    assert!(selected.observations().next().is_none());
    kani::cover!(
        selected.observation_count() == 0,
        "513 nonmatching inputs yield empty observations"
    );
}

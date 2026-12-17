#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ORDERED_ENTRIES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(day: int, has_instant: bool, millis: int))]
pub(crate) struct CalendarOrderKey {
    #[cfg_attr(flux, flux::field(i64[day]))]
    pub(crate) day: i64,
    #[cfg_attr(flux, flux::field(bool[has_instant]))]
    pub(crate) has_instant: bool,
    #[cfg_attr(flux, flux::field(i64[millis]))]
    pub(crate) millis: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
const MILLIS_PER_DAY: i64 = 86_400_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(day => ensures day as int == julian_day as int - 2440588)
)]
pub(crate) fn calendar_day_from_julian(julian_day: i32) -> i64 {
    i64::from(julian_day) - 2_440_588
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(key => ensures
        match instant_millis {
            Some(millis) => key.day as int * MILLIS_PER_DAY as int <= millis as int
                && (millis as int) < (key.day as int + 1) * MILLIS_PER_DAY as int
                && key.has_instant && key.millis == millis,
            None => key.day == date_day && !key.has_instant && key.millis == 0,
        }
    )
)]
pub(crate) fn project_calendar_order_key(
    date_day: i64,
    instant_millis: Option<i64>,
) -> CalendarOrderKey {
    match instant_millis {
        Some(millis) => CalendarOrderKey {
            day: millis.div_euclid(MILLIS_PER_DAY),
            has_instant: true,
            millis,
        },
        None => CalendarOrderKey {
            day: date_day,
            has_instant: false,
            millis: 0,
        },
    }
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(
            left: CalendarOrderKey[@left_day, @left_has_instant, @left_millis],
            right: CalendarOrderKey[@right_day, @right_has_instant, @right_millis]
        ) -> bool[
            left_day < right_day
                || (left_day == right_day
                    && ((!left_has_instant && right_has_instant)
                        || (left_has_instant && right_has_instant && left_millis < right_millis)))
        ]
    )
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(precedes => ensures
        precedes == (
            left.day < right.day
                || (left.day == right.day
                    && ((!left.has_instant && right.has_instant)
                        || (left.has_instant && right.has_instant && left.millis < right.millis)))
        )
    )
)]
pub(crate) fn calendar_key_precedes(left: CalendarOrderKey, right: CalendarOrderKey) -> bool {
    if left.day < right.day {
        return true;
    }
    if right.day < left.day {
        return false;
    }
    if !left.has_instant && right.has_instant {
        return true;
    }
    if left.has_instant && right.has_instant {
        return left.millis < right.millis;
    }
    false
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(precedes => ensures
        precedes == (left.day < right.day
            || (left.day == right.day
                && (left.has_instant && right.has_instant && left.millis < right.millis)))
    )
)]
pub(crate) fn calendar_instant_precedes(left: CalendarOrderKey, right: CalendarOrderKey) -> bool {
    match (left.has_instant, right.has_instant) {
        (true, true) => calendar_key_precedes(left, right),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(order => ensures
        order == if left_key_precedes {
            -1
        } else if right_key_precedes {
            1
        } else if left_source_id_precedes {
            -1
        } else if right_source_id_precedes {
            1
        } else {
            0
        }
    )
)]
pub(crate) fn calendar_entry_order(
    left_key: CalendarOrderKey,
    right_key: CalendarOrderKey,
    left_source_id_precedes: bool,
    right_source_id_precedes: bool,
) -> i8 {

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(ordering => ensures
        ordering == if calendar_key_precedes(left_key, right_key) {
            std::cmp::Ordering::Less
        } else if calendar_key_precedes(right_key, left_key) {
            std::cmp::Ordering::Greater
        } else {
            source_order
        }
    )
)]
pub(crate) fn calendar_entry_ordering(
    left_key: CalendarOrderKey,
    right_key: CalendarOrderKey,
    source_order: std::cmp::Ordering,
) -> std::cmp::Ordering {
    match calendar_entry_order(
        left_key,
        right_key,
        source_order == std::cmp::Ordering::Less,
        source_order == std::cmp::Ordering::Greater,
    ) {
        -1 => std::cmp::Ordering::Less,
        1 => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}
    let left_key_precedes = calendar_key_precedes(left_key, right_key);
    let right_key_precedes = calendar_key_precedes(right_key, left_key);
    if left_key_precedes {
        -1
    } else if right_key_precedes {
        1
    } else if left_source_id_precedes {
        -1
    } else if right_source_id_precedes {
        1
    } else {
        0
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(entry_count: usize) -> bool[entry_count <= 4096])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        entry_count <= MAX_ORDERED_ENTRIES ==> admitted,
        entry_count > MAX_ORDERED_ENTRIES ==> !admitted,
    )
)]
pub(crate) const fn within_entry_limit(entry_count: usize) -> bool {
    entry_count <= MAX_ORDERED_ENTRIES
}

#[cfg(kani)]
mod verification {
    use super::{
        CalendarOrderKey, calendar_key_precedes, calendar_day_from_julian,
        project_calendar_order_key, within_entry_limit,
    };
    use super::super::{CalendarBuild, CalendarEntry, compare_entries, order_calendar_entries};
    use crate::ops::calendar::parse_date;
    use crate::ops::maintenance_calendar::{CalendarSignalKind, CalendarTarget};
    use inventory_core::inventory::EpochMillis;

    fn dated_entry<'a>(
        source_id: &'a str,
        target: &'a str,
        millis: i64,
    ) -> Option<CalendarEntry<'a>> {
        let date = parse_date("1970-01-01").ok()?;
        let instant = EpochMillis::new(millis).ok()?;
        Some(CalendarEntry {
            date,
            instant: Some(instant),
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id,
            target: CalendarTarget::Certificate(target),
        })
    }

    #[kani::proof]
    fn distinct_utc_days_are_ordered_chronologically() {
        let first_day: i16 = kani::any();
        let second_day: i16 = kani::any();
        let first = CalendarOrderKey {
            day: i64::from(first_day),
            has_instant: false,
            millis: 0,
        };
        let second = CalendarOrderKey {
            day: i64::from(second_day),
            has_instant: false,
            millis: 0,
        };
        if first.day < second.day {
            assert!(calendar_key_precedes(first, second));
            assert!(!calendar_key_precedes(second, first));
            kani::cover!(true, "distinct UTC calendar days reach chronological order");
        }
    }

    #[kani::proof]
    fn same_day_orders_instants_and_places_date_only_entries_first() {
        let left_millis: u16 = kani::any();
        let right_millis: u16 = kani::any();
        let first = CalendarOrderKey {
            day: 0,
            has_instant: true,
            millis: i64::from(left_millis),
        };
        let second = CalendarOrderKey {
            day: 0,
            has_instant: true,
            millis: i64::from(right_millis),
        };
        if left_millis < right_millis {
            assert!(calendar_key_precedes(first, second));
            assert!(!calendar_key_precedes(second, first));
        } else {
            assert!(!calendar_key_precedes(first, second));
        }
        let date_only = CalendarOrderKey {
            has_instant: false,
            ..first
        };
        assert!(calendar_key_precedes(date_only, first));
        assert!(!calendar_key_precedes(first, date_only));
        kani::cover!(
            left_millis == right_millis,
            "equal UTC instants are reachable"
        );
        kani::cover!(
            left_millis.checked_add(1) == Some(right_millis)
                || right_millis.checked_add(1) == Some(left_millis),
            "adjacent UTC millisecond instants are reachable"
        );
        kani::cover!(
            left_millis < right_millis,
            "distinct UTC instants are reachable"
        );
    }

    #[kani::proof]
    fn julian_day_projection_uses_unix_epoch_origin() {
        let julian_day: i32 = kani::any();
        let projected = calendar_day_from_julian(julian_day);
        assert_eq!(projected, i64::from(julian_day) - 2_440_588);
        kani::cover!(julian_day == 2_440_588, "Unix epoch Julian day is reachable");
        kani::cover!(julian_day > 2_440_588, "post-epoch day is reachable");
        kani::cover!(julian_day < 2_440_588, "pre-epoch day is reachable");
    }

    #[kani::proof]
    fn projected_instants_order_adjacent_milliseconds_across_utc_day_boundary() {
        let first_day: u16 = kani::any();
        let first_instant = i64::from(first_day) * 86_400_000 + 86_399_999;
        let next_instant = first_instant + 1;
        let first = project_calendar_order_key(0, Some(first_instant));
        let next = project_calendar_order_key(0, Some(next_instant));
        assert!(first.day < next.day);
        assert!(calendar_key_precedes(first, next));
        assert!(!calendar_key_precedes(next, first));
        kani::cover!(first_day == 0, "midnight UTC boundary is reachable");
        kani::cover!(first_day > 0, "a later UTC day boundary is reachable");
    }

    #[kani::proof]
    fn projected_date_only_keys_order_adjacent_days() {
        let first_day: i16 = kani::any();
        if first_day < i16::MAX {
            let second_day = first_day + 1;
            let first = project_calendar_order_key(i64::from(first_day), None);
            let second = project_calendar_order_key(i64::from(second_day), None);
            assert!(calendar_key_precedes(first, second));
            assert!(!calendar_key_precedes(second, first));
            kani::cover!(first_day == 0, "epoch date-only day is reachable");
        }
    }

    #[kani::proof]
    fn entry_limit_accepts_exact_limit_and_rejects_first_excess() {
        assert!(within_entry_limit(4096));
        assert!(!within_entry_limit(4097));
        kani::cover!(within_entry_limit(4096), "exact entry limit is reachable");
        kani::cover!(
            !within_entry_limit(4097),
            "first over-limit input is reachable"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn production_sort_orders_utc_instants_then_identity_and_preserves_full_ties() {
        let left_millis: u16 = kani::any();
        let right_millis: u16 = kani::any();
        let left_id = if kani::any::<bool>() {
            "source-a"
        } else {
            "source-z"
        };
        let right_id = if kani::any::<bool>() {
            "source-a"
        } else {
            "source-z"
        };
        let (Some(left), Some(right)) = (
            dated_entry(left_id, "payload-left", i64::from(left_millis)),
            dated_entry(right_id, "payload-right", i64::from(right_millis)),
        ) else {
            assert!(false, "bounded epoch-millisecond fixtures must be valid");
            return;
        };
        let left = CalendarEntry {
            source_id: left_id,
            ..left
        };
        let right = CalendarEntry {
            source_id: right_id,
            ..right
        };
        let left_precedes = left_millis < right_millis
            || (left_millis == right_millis && left_id <= right_id);
        let expected_first_payload = if left_precedes {
            "payload-left"
        } else {
            "payload-right"
        };
        let expected_second_payload = if left_precedes {
            "payload-right"
        } else {
            "payload-left"
        };
        let expected_first_millis = if left_precedes {
            i64::from(left_millis)
        } else {
            i64::from(right_millis)
        };
        let expected_second_millis = if left_precedes {
            i64::from(right_millis)
        } else {
            i64::from(left_millis)
        };
        let equal_instants = left_millis == right_millis;
        let equal_identity = left_id == right_id;
        let expected_order = if left_millis < right_millis {
            std::cmp::Ordering::Less
        } else if right_millis < left_millis {
            std::cmp::Ordering::Greater
        } else {
            left_id.cmp(right_id)
        };
        assert_eq!(compare_entries(&left, &right), expected_order);
        assert_eq!(
            compare_entries(&right, &left),
            expected_order.reverse()
        );
        let mut calendar = CalendarBuild {
            dated: vec![left, right].into_boxed_slice(),
            undated: Box::default(),
            rejected: Box::default(),
        };

        assert_eq!(order_calendar_entries(&mut calendar), Ok(()));
        assert_eq!(calendar.dated.len(), 2);
        assert_eq!(calendar.dated[0].source_id, if left_precedes { left_id } else { right_id });
        assert_eq!(calendar.dated[1].source_id, if left_precedes { right_id } else { left_id });
        assert_eq!(calendar.dated[0].instant.map(EpochMillis::value), Some(expected_first_millis));
        assert_eq!(calendar.dated[1].instant.map(EpochMillis::value), Some(expected_second_millis));
        assert_eq!(
            match &calendar.dated[0].target {
                CalendarTarget::Certificate(target) => *target,
                _ => "",
            },
            expected_first_payload
        );
        assert_eq!(
            match &calendar.dated[1].target {
                CalendarTarget::Certificate(target) => *target,
                _ => "",
            },
            expected_second_payload
        );
        kani::cover!(
            left_millis < right_millis && left_id > right_id,
            "earlier instant precedes opposing identity order"
        );
        kani::cover!(
            right_millis < left_millis && right_id > left_id,
            "earlier right instant precedes opposing identity order"
        );
        kani::cover!(
            left_millis.checked_add(1) == Some(right_millis)
                || right_millis.checked_add(1) == Some(left_millis),
            "adjacent UTC millisecond instants are reachable"
        );
        kani::cover!(
            equal_instants && !equal_identity,
            "equal-instant identity tie is reachable"
        );
        kani::cover!(
            equal_instants && equal_identity,
            "equal-key same-identity stable tie is reachable"
        );
    }
}

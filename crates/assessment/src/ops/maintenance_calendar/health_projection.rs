#[cfg(flux)]
extern crate flux_core;

use inventory_core::inventory::EpochMillis;
use time::Date;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::decision::CalendarOrigin;
use super::{CalendarSignalKind, CalendarTarget};
use crate::ops::health_change::ScheduledChange;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool))]
pub struct HealthProjection<Date, Instant> {
    #[cfg_attr(flux, flux::field(Option<Date>[present]))]
    pub date: Option<Date>,
    pub start: Instant,
    pub deadline: Option<Instant>,
}

pub(super) fn project_health_change(
    change: &ScheduledChange,
) -> HealthProjection<Date, EpochMillis> {
    project_from_start(change.start(), change.end())
}

fn project_from_start(
    start: EpochMillis,
    deadline: Option<EpochMillis>,
) -> HealthProjection<Date, EpochMillis> {
    project_with_date(date_from_instant(start), start, deadline)
}

pub(super) fn normalize_change(
    change: &ScheduledChange,
) -> (Option<Date>, super::CalendarOrigin<'_>) {
    normalize_origin(
        project_health_change(change),
        CalendarSignalKind::HealthChange {
            category: change.category(),
            status: change.status(),
            delivery: change.delivery(),
        },
        change.source_id(),
        CalendarTarget::HealthChange {
            event_arn: change.event_arn(),
            region: change.region(),
            resources: change.affected_resources(),
        },
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn<Date, Instant>(
    date: Option<Date>[@present], start: Instant, deadline: Option<Instant>
) -> HealthProjection<Date, Instant>[present]))]
#[cfg_attr(inventory_verus, verus_spec(projection => ensures
    projection.date == date,
    projection.start == start,
    projection.deadline == deadline,
))]
fn project_with_date<Date, Instant>(
    date: Option<Date>,
    start: Instant,
    deadline: Option<Instant>,
) -> HealthProjection<Date, Instant> {
    HealthProjection {
        date,
        start,
        deadline,
    }
}

pub(super) fn date_from_instant(instant: EpochMillis) -> Option<Date> {
    const LAST_JULIAN_DAY: i32 = Date::MAX.to_julian_day();

    let day = utc_julian_day(instant.value(), LAST_JULIAN_DAY)?;
    Date::from_julian_day(day).ok()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(millis: i64, last_day: i32) -> Option<i32[millis / 86400000 + 2440588]>[
        0 <= millis && millis / 86400000 + 2440588 <= last_day
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(day => ensures
    day.is_some() == (0 <= millis && millis as int / 86_400_000 + 2_440_588 <= last_day),
    day.is_some() ==> 2_440_588 <= day.unwrap() <= last_day,
    day.is_some() ==> day.unwrap() as int == millis as int / 86_400_000 + 2_440_588,
))]
fn utc_julian_day(millis: i64, last_day: i32) -> Option<i32> {
    const MILLIS_PER_DAY: i64 = 86_400_000;
    const UNIX_EPOCH_JULIAN_DAY: i64 = 2_440_588;

    if millis < 0 {
        return None;
    }
    let day = (millis / MILLIS_PER_DAY).saturating_add(UNIX_EPOCH_JULIAN_DAY);
    if day > i64::from(last_day) {
        return None;
    }
    i32::try_from(day).ok()
}

type HealthRow<Date, Instant, Kind, SourceId, Target> = (
    Option<Date>,
    CalendarOrigin<Option<Instant>, Option<Instant>, Kind, SourceId, Target>,
);

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn<Date, Instant, Kind, SourceId, Target>(
        projection: HealthProjection<Date, Instant>[@present],
        kind: Kind,
        source_id: SourceId,
        target: Target
    ) -> (Option<Date>[present], CalendarOrigin<Option<Instant>, Option<Instant>, Kind, SourceId, Target>))
)]
#[cfg_attr(inventory_verus, verus_spec(row => ensures
    row.0 == projection.date,
    row.1.instant == Some(projection.start),
    row.1.end_instant == projection.deadline,
    row.1.kind == kind,
    row.1.source_id == source_id,
    row.1.target == target,
))]
fn normalize_origin<Date, Instant, Kind, SourceId, Target>(
    projection: HealthProjection<Date, Instant>,
    kind: Kind,
    source_id: SourceId,
    target: Target,
) -> HealthRow<Date, Instant, Kind, SourceId, Target> {
    (
        projection.date,
        CalendarOrigin {
            instant: Some(projection.start),
            end_instant: projection.deadline,
            kind,
            source_id,
            target,
        },
    )
}

#[cfg(kani)]
mod verification {
    use super::project_from_start;
    use inventory_core::inventory::EpochMillis;
    use time::OffsetDateTime;

    #[kani::proof]
    #[kani::unwind(8)]
    fn health_projection_agrees_with_utc_timestamp_at_calendar_boundaries() {
        let case: u8 = kani::any();
        let millis = match case % 7 {
            0 => 0,
            1 => 86_399_999,
            2 => 86_400_000,
            3 => 951_782_400_000,
            4 => 253_402_300_799_999,
            5 => 253_402_300_800_000,
            _ => i64::MAX,
        };
        let start = EpochMillis::new(millis).expect("nonnegative epoch fixture");
        let deadline = kani::any::<bool>()
            .then(|| EpochMillis::new(i64::MAX).expect("valid epoch"));
        let projection = project_from_start(start, deadline);
        let expected = OffsetDateTime::from_unix_timestamp(millis.div_euclid(1_000))
            .ok()
            .map(|date_time| date_time.date());
        assert_eq!(projection.date, expected);
        assert_eq!(projection.start, start);
        assert_eq!(projection.deadline, deadline);
        kani::cover!(millis == 0 && projection.date.is_some() && deadline.is_some());
        kani::cover!(millis == 86_399_999 && projection.date.is_some());
        kani::cover!(millis == 86_400_000 && projection.date.is_some());
        kani::cover!(millis == 951_782_400_000 && projection.date.is_some() && deadline.is_none());
        kani::cover!(millis == 253_402_300_799_999 && projection.date.is_some());
        kani::cover!(millis == 253_402_300_800_000 && projection.date.is_none());
        kani::cover!(millis == i64::MAX && projection.date.is_none());
    }
}

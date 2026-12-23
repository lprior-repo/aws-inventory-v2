#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
pub mod decision;

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64, buckets: u32, complete: bool) -> bool{v: v == (start >= 0 && end > start && end - start == 2_592_000_000 && buckets == 30 && complete)}))]
pub fn complete_thirty_day_window(start: i64, end: i64, buckets: u32, complete: bool) -> bool {
    start >= 0 && end > start && end - start == 2_592_000_000 && buckets == 30 && complete
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_complete_window_is_accepted() -> bool {
    decision::interval_matches(decision::Interval {
        start_ms: 0,
        end_ms: 2_592_000_000,
        daily_buckets: 30,
        complete: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn incomplete_window_is_rejected() -> bool {
    decision::interval_matches(decision::Interval {
        start_ms: 0,
        end_ms: 2_592_000_000,
        daily_buckets: 30,
        complete: false,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn missing_daily_bucket_is_rejected() -> bool {
    decision::interval_matches(decision::Interval {
        start_ms: 0,
        end_ms: 2_592_000_000,
        daily_buckets: 29,
        complete: true,
    })
}

#[cfg_attr(flux, flux::sig(fn(hours: u8) -> bool{v: v == (12 <= hours && hours <= 24)}))]
pub fn one_day_schedule_threshold(hours: u8) -> bool {
    hours >= 12 && hours <= 24
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn twelve_hours_each_day_is_accepted() -> bool {
    decision::schedule_qualifies([12; 30])
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn eleven_hours_on_one_day_is_rejected() -> bool {
    let mut schedule = [12; 30];
    schedule[29] = 11;
    decision::schedule_qualifies(schedule)
}

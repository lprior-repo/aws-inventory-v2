pub const STALE_THRESHOLD_DAYS: i128 = 90;
pub const UNDERUSED_STORAGE_MIN_PEAK_MILLI: i128 = 200;
pub const UNDERUSED_MIN_WINDOWS: i128 = 30;
pub const MILLIS_PER_DAY: i128 = 86_400_000;

#[cfg_attr(flux, flux::sig(fn(total_versions: i128{total_versions >= 2}) -> Option<i128{count: count >= 1 && count + 1 == total_versions}>))]
pub const fn stale_version_count(total_versions: i128) -> Option<i128> {
    total_versions.checked_sub(1)
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, age_days: i128) -> bool[elapsed_ms >= 0 && elapsed_ms / 86400000 == age_days]))]
pub fn elapsed_days_match(elapsed_ms: i128, age_days: i128) -> bool {
    elapsed_ms >= 0 && elapsed_ms / MILLIS_PER_DAY == age_days
}

#[cfg_attr(flux, flux::sig(fn(has_age: bool, age_days: i128, total_versions: i128, protected: bool) -> bool[!protected && has_age && age_days >= 0 && age_days > 90 && total_versions >= 2]))]
pub fn stale_lt_signal(
    has_age: bool,
    age_days: i128,
    total_versions: i128,
    protected: bool,
) -> bool {
    !protected && has_age && age_days >= 0 && age_days > STALE_THRESHOLD_DAYS && total_versions >= 2
}

#[cfg_attr(flux, flux::sig(fn(has_windows: bool, peak_milli: i128, windows: i128, protected: bool) -> bool{result: result == (!protected && has_windows && 0 <= peak_milli && peak_milli <= 200 && 30 <= windows)}))]
pub fn underused_is_signal(
    has_windows: bool,
    peak_milli: i128,
    windows: i128,
    protected: bool,
) -> bool {
    let valid_peak = if peak_milli < 0 {
        false
    } else {
        peak_milli <= UNDERUSED_STORAGE_MIN_PEAK_MILLI
    };
    !protected && has_windows && valid_peak && windows >= UNDERUSED_MIN_WINDOWS
}

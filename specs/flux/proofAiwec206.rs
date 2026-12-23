extern crate flux_core as flux_std_specs;
#[path = "../../crates/assessment/src/waste/wec206/flux_core.rs"]
pub mod flux_core;

use flux_core::{elapsed_days_match, stale_lt_signal, underused_is_signal};

#[cfg_attr(flux, flux::sig(fn(has_age: bool, age_days: i128, total_versions: i128, protected: bool) -> bool{result: result == (!protected && has_age && age_days >= 0 && age_days > 90 && total_versions >= 2)}))]
pub fn stale_launch_template_obligation(
    has_age: bool,
    age_days: i128,
    total_versions: i128,
    protected: bool,
) -> bool {
    stale_lt_signal(has_age, age_days, total_versions, protected)
}

#[cfg_attr(flux, flux::sig(fn(has_windows: bool, peak_milli: i128, windows: i128, protected: bool) -> bool{result: result == (!protected && has_windows && peak_milli >= 0 && peak_milli <= 200 && windows >= 30)}))]
pub fn underused_instance_storage_obligation(
    has_windows: bool,
    peak_milli: i128,
    windows: i128,
    protected: bool,
) -> bool {
    underused_is_signal(has_windows, peak_milli, windows, protected)
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, age_days: i128) -> bool{result: result == (elapsed_ms >= 0 && elapsed_ms / 86400000 == age_days)}))]
pub fn launch_template_elapsed_day_obligation(elapsed_ms: i128, age_days: i128) -> bool {
    elapsed_days_match(elapsed_ms, age_days)
}

#[cfg_attr(flux, flux::sig(fn(total_versions: i128{total_versions >= 2}) -> Option<i128{count: count >= 1 && count + 1 == total_versions}>))]
pub fn stale_version_quantity_obligation(total_versions: i128) -> Option<i128> {
    flux_core::stale_version_count(total_versions)
}
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stale_template_threshold_admitted() -> bool {
    stale_launch_template_obligation(true, 91, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stale_template_threshold_exact_rejected() -> bool {
    !stale_launch_template_obligation(true, 90, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stale_template_insufficient_versions_rejected() -> bool {
    !stale_launch_template_obligation(true, 181, 1, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stale_template_protected_rejected() -> bool {
    !stale_launch_template_obligation(true, 91, 2, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stale_template_missing_age_rejected() -> bool {
    !stale_launch_template_obligation(false, 91, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stale_template_negative_age_rejected() -> bool {
    !stale_launch_template_obligation(true, -1, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_one_below_threshold_admitted() -> bool {
    underused_instance_storage_obligation(true, 199, 30, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_threshold_exact_admitted() -> bool {
    underused_instance_storage_obligation(true, 200, 30, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_threshold_over_rejected() -> bool {
    !underused_instance_storage_obligation(true, 201, 30, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_insufficient_windows_rejected() -> bool {
    !underused_instance_storage_obligation(true, 199, 29, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_protected_rejected() -> bool {
    !underused_instance_storage_obligation(true, 199, 30, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_negative_window_rejected() -> bool {
    !underused_instance_storage_obligation(true, 199, -1, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn storage_missing_windows_rejected() -> bool {
    !underused_instance_storage_obligation(false, 199, 30, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_whole_day_conversion_admitted() -> bool {
    launch_template_elapsed_day_obligation(172_800_000, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn adjacent_incomplete_day_conversion_rejected() -> bool {
    !launch_template_elapsed_day_obligation(172_799_999, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn negative_elapsed_time_rejected() -> bool {
    !launch_template_elapsed_day_obligation(-1, 0)
}

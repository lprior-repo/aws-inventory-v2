//! Universal refinement checks bind directly to the scalar kernel production calls.

#[path = "../../crates/assessment/src/waste/wec206/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(has_age: bool, age_days: i128, total_versions: i128, protected: bool) -> bool[flux_core::stale_lt_signal(has_age, age_days, total_versions, protected)]))]
fn stale_launch_template_obligation(
    has_age: bool,
    age_days: i128,
    total_versions: i128,
    protected: bool,
) -> bool {
    flux_core::stale_lt_signal(has_age, age_days, total_versions, protected)
}

#[cfg_attr(flux, flux::sig(fn(has_windows: bool, peak_milli: i128, windows: i128, protected: bool) -> bool[flux_core::underused_is_signal(has_windows, peak_milli, windows, protected)]))]
fn underused_instance_storage_obligation(
    has_windows: bool,
    peak_milli: i128,
    windows: i128,
    protected: bool,
) -> bool {
    flux_core::underused_is_signal(has_windows, peak_milli, windows, protected)
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, age_days: i128) -> bool[flux_core::elapsed_days_match(elapsed_ms, age_days)]))]
fn launch_template_elapsed_day_obligation(elapsed_ms: i128, age_days: i128) -> bool {
    flux_core::elapsed_days_match(elapsed_ms, age_days)
}

#[cfg_attr(flux, flux::sig(fn(total_versions: i128{total_versions >= 2}) -> i128{count: count >= 1 && count + 1 == total_versions}))]
fn stale_version_quantity_obligation(total_versions: i128) -> i128 {
    flux_core::stale_version_count(total_versions)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::stale_lt_signal(true, 181, 2, false)]))]
fn stale_template_threshold_admitted() -> bool {
    stale_launch_template_obligation(true, 181, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::stale_lt_signal(true, 180, 2, false)]))]
fn stale_template_threshold_exact_rejected() -> bool {
    !stale_launch_template_obligation(true, 180, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::stale_lt_signal(true, 181, 1, false)]))]
fn stale_template_insufficient_versions_rejected() -> bool {
    !stale_launch_template_obligation(true, 181, 1, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::stale_lt_signal(true, 181, 2, true)]))]
fn stale_template_protected_rejected() -> bool {
    !stale_launch_template_obligation(true, 181, 2, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::stale_lt_signal(false, 181, 2, false)]))]
fn stale_template_missing_age_rejected() -> bool {
    !stale_launch_template_obligation(false, 181, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::stale_lt_signal(true, -1, 2, false)]))]
fn stale_template_negative_age_rejected() -> bool {
    !stale_launch_template_obligation(true, -1, 2, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::underused_is_signal(true, 199, 6, false)]))]
fn storage_one_below_threshold_admitted() -> bool {
    underused_instance_storage_obligation(true, 199, 6, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::underused_is_signal(true, 200, 6, false)]))]
fn storage_threshold_exact_rejected() -> bool {
    !underused_instance_storage_obligation(true, 200, 6, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::underused_is_signal(true, 199, 5, false)]))]
fn storage_insufficient_windows_rejected() -> bool {
    !underused_instance_storage_obligation(true, 199, 5, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::underused_is_signal(true, 199, 6, true)]))]
fn storage_protected_rejected() -> bool {
    !underused_instance_storage_obligation(true, 199, 6, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::underused_is_signal(true, 199, -1, false)]))]
fn storage_negative_window_rejected() -> bool {
    !underused_instance_storage_obligation(true, 199, -1, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::underused_is_signal(false, 199, 6, false)]))]
fn storage_missing_windows_rejected() -> bool {
    !underused_instance_storage_obligation(false, 199, 6, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::elapsed_days_match(172800000, 2)]))]
fn exact_whole_day_conversion_admitted() -> bool {
    launch_template_elapsed_day_obligation(172_800_000, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::elapsed_days_match(172799999, 2)]))]
fn adjacent_incomplete_day_conversion_rejected() -> bool {
    !launch_template_elapsed_day_obligation(172_799_999, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::elapsed_days_match(-1, 0)]))]
fn negative_elapsed_time_rejected() -> bool {
    !launch_template_elapsed_day_obligation(-1, 0)
}

//! Flux contracts exercise the exact production arithmetic kernels for WEC205.

#[path = "../../crates/assessment/src/waste/wec205/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(days: i128, required_days: i128, complete: bool) -> bool[v: v == (days >= required_days && complete)]))]
fn lookback_and_scope_gate_matches_policy(days: i128, required_days: i128, complete: bool) -> bool {
    flux_core::observation_admissible(days, required_days, complete)
}

#[cfg_attr(flux, flux::sig(fn(reserved: i128{reserved > 0}) -> i128[reserved]))]
fn unused_reservation_excess_is_exact(reserved: i128) -> i128 {
    flux_core::reservation_excess_units(reserved, 0)
}

#[cfg_attr(flux, flux::sig(fn(min_size: i128{min_size >= 0}, peak: i128{peak >= 0 && peak < min_size}) -> i128{v: v == min_size - peak && v > 0 && v <= min_size}))]
fn asg_floor_excess_is_positive_and_bounded(min_size: i128, peak: i128) -> i128 {
    flux_core::asg_excess_units(min_size, peak)
}

#[cfg_attr(flux, flux::sig(fn(excess: i128, threshold: i128) -> bool[v: v == (excess >= threshold)]))]
fn unit_threshold_is_inclusive(excess: i128, threshold: i128) -> bool {
    flux_core::threshold_met(excess, threshold)
}

#[cfg_attr(flux, flux::sig(fn(reserved: i128{reserved > 0}) -> i128[0]))]
fn utilized_reservation_has_no_unused_capacity(reserved: i128) -> i128 {
    flux_core::reservation_excess_units(reserved, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn reservation_exact_and_adjacent_thresholds() -> bool {
    flux_core::threshold_met(flux_core::reservation_excess_units(1, 0), 1)
        && !flux_core::threshold_met(flux_core::reservation_excess_units(1, 0), 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn asg_exact_and_adjacent_thresholds() -> bool {
    let excess = flux_core::asg_excess_units(2, 1);
    flux_core::threshold_met(excess, 1) && !flux_core::threshold_met(excess, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_reservation_history_is_not_admissible() -> bool {
    flux_core::observation_admissible(14, 14, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn short_asg_history_is_not_admissible() -> bool {
    flux_core::observation_admissible(13, 14, true)
}

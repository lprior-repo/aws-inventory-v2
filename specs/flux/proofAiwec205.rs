#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/wec205/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(days: i128, covered_days: u32, required_days: i128, complete: bool) -> bool{v: v == (days == required_days && covered_days == 1073741823 && complete)}))]
#[allow(dead_code)]
fn lookback_and_scope_gate_matches_policy(
    days: i128,
    covered_days: u32,
    required_days: i128,
    complete: bool,
) -> bool {
    flux_core::observation_admissible(days, covered_days, required_days, complete)
}

#[cfg_attr(flux, flux::sig(fn(reserved: i128{reserved > 0}) -> i128[reserved]))]
#[allow(dead_code)]
fn unused_reservation_excess_is_exact(reserved: i128) -> i128 {
    flux_core::reservation_excess_units(reserved, 0)
}

#[cfg_attr(flux, flux::sig(fn(min_size: i128{min_size >= 4}, demand: i128{demand >= 0 && demand <= 2}) -> Option<i128{v: v == min_size - demand}>[i128::MIN <= min_size - demand && min_size - demand <= i128::MAX]))]
#[allow(dead_code)]
fn asg_floor_excess_is_positive_and_bounded(min_size: i128, demand: i128) -> Option<i128> {
    flux_core::asg_excess_units(min_size, demand)
}

#[cfg_attr(flux, flux::sig(fn(excess: i128, threshold: i128) -> bool{v: v == (excess >= threshold)}))]
#[allow(dead_code)]
fn unit_threshold_is_inclusive(excess: i128, threshold: i128) -> bool {
    flux_core::threshold_met(excess, threshold)
}

#[cfg_attr(flux, flux::sig(fn(reserved: i128{reserved > 0}) -> i128[0]))]
#[allow(dead_code)]
fn utilized_reservation_has_no_unused_capacity(reserved: i128) -> i128 {
    flux_core::reservation_excess_units(reserved, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn reservation_exact_and_adjacent_thresholds() -> bool {
    flux_core::threshold_met(flux_core::reservation_excess_units(1, 0), 1)
        && !flux_core::threshold_met(flux_core::reservation_excess_units(1, 0), 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn asg_exact_and_adjacent_thresholds() -> bool {
    let Some(excess) = flux_core::asg_excess_units(4, 2) else {
        return false;
    };
    flux_core::threshold_met(excess, 2) && !flux_core::threshold_met(excess, 3)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn missing_reservation_history_is_not_admissible() -> bool {
    flux_core::observation_admissible(30, 0, 30, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn short_asg_history_is_not_admissible() -> bool {
    flux_core::observation_admissible(29, 1073741822, 30, true)
}

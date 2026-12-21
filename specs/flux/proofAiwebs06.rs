//! Flux obligations for the production EBS waste arithmetic core.

#[path = "../../crates/assessment/src/waste/webs06/flux_core.rs"]
mod flux_core;

const THRESHOLD: i128 = 100;

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2]>))]
fn legacy_exact_rate_gap() -> Option<i128> {
    flux_core::checked_rate_gap(10, 8)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[1]>))]
fn legacy_adjacent_rate_gap() -> Option<i128> {
    flux_core::checked_rate_gap(10, 9)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_exact_threshold_is_priced() -> bool {
    flux_core::threshold_reached(THRESHOLD, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_one_below_threshold_is_not_priced() -> bool {
    flux_core::threshold_reached(THRESHOLD - 1, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_zero_non_saving_is_not_priced() -> bool {
    flux_core::threshold_reached(0, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_matching_volume_is_admissible() -> bool {
    flux_core::check_volume_admissible(true, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_wrong_volume_is_rejected() -> bool {
    !flux_core::check_volume_admissible(true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_complete_inputs_are_admissible() -> bool {
    flux_core::observation_interval_admissible(24)
        && flux_core::source_rate_present(true)
        && flux_core::target_rate_present(true)
        && flux_core::quantity_admissible(100)
        && flux_core::rate_admissible(10)
        && flux_core::rate_admissible(8)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_zero_interval_is_rejected() -> bool {
    !flux_core::observation_interval_admissible(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_missing_source_rate_is_rejected() -> bool {
    !flux_core::source_rate_present(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_missing_target_rate_is_rejected() -> bool {
    !flux_core::target_rate_present(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_negative_quantity_is_rejected() -> bool {
    !flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[115]>))]
fn oversized_headroom_rounds_up_exactly() -> Option<i128> {
    flux_core::checked_oversized_target(100)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[117]>))]
fn oversized_adjacent_usage_rounds_up() -> Option<i128> {
    flux_core::checked_oversized_target(101)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2]>))]
fn oversized_one_gib_usage_has_two_gib_headroom() -> Option<i128> {
    flux_core::checked_oversized_target(1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn oversized_zero_usage_has_zero_target() -> Option<i128> {
    flux_core::checked_oversized_target(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_matching_volume_is_admissible() -> bool {
    flux_core::check_volume_admissible(false, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_wrong_volume_is_rejected() -> bool {
    !flux_core::check_volume_admissible(false, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_complete_guest_evidence_is_admissible() -> bool {
    flux_core::observation_interval_admissible(24)
        && flux_core::guest_observation_admissible(true, true)
        && flux_core::quantity_admissible(100)
        && flux_core::quantity_admissible(90)
        && flux_core::rate_admissible(10)
        && flux_core::target_rate_present(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_missing_guest_evidence_is_rejected() -> bool {
    !flux_core::guest_observation_admissible(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_incomplete_guest_window_is_rejected() -> bool {
    !flux_core::guest_observation_admissible(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_negative_rate_is_rejected() -> bool {
    !flux_core::rate_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_negative_provisioned_is_rejected() -> bool {
    !flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_negative_used_is_rejected() -> bool {
    !flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[885]>))]
fn oversized_removable_capacity_is_exact() -> Option<i128> {
    match flux_core::checked_oversized_target(100) {
        Some(target) => Some(flux_core::oversized_removable(1000, target)),
        None => None,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[7080]>))]
fn oversized_monthly_savings_is_exact() -> Option<i128> {
    let target = flux_core::checked_oversized_target(100)?;
    let removable = flux_core::oversized_removable(1000, target);
    flux_core::checked_monthly_delta(removable, 8)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[0]))]
fn oversized_adjacent_nonremovable_capacity_is_zero() -> i128 {
    flux_core::oversized_removable(99, 100)
}

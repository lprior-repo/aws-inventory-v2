extern crate flux_core;
#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/webs06/flux_core.rs"]
mod webs06_core;

const THRESHOLD: i128 = 1i128;
#[allow(dead_code)]
const _PROOF_MARKER: () = ();
const _: () = ();

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2]>))]
fn legacy_exact_rate_gap() -> Option<i128> {
    webs06_core::checked_rate_gap(10i128, 8i128)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[1]>))]
fn legacy_adjacent_rate_gap() -> Option<i128> {
    webs06_core::checked_rate_gap(10i128, 9i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_exact_threshold_is_priced() -> bool {
    webs06_core::threshold_reached(THRESHOLD, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_one_below_threshold_is_priced() -> bool {
    webs06_core::threshold_reached(1i128, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn legacy_zero_non_saving_is_not_priced() -> bool {
    webs06_core::threshold_reached(0i128, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_matching_volume_is_admissible() -> bool {
    webs06_core::check_volume_admissible(true, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_wrong_volume_is_rejected() -> bool {
    !webs06_core::check_volume_admissible(true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_complete_inputs_are_admissible() -> bool {
    webs06_core::observation_interval_admissible(720i128)
        && webs06_core::source_rate_present(true)
        && webs06_core::target_rate_present(true)
        && webs06_core::quantity_admissible(100i128)
        && webs06_core::rate_admissible(10i128)
        && webs06_core::rate_admissible(8i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_zero_interval_is_rejected() -> bool {
    !webs06_core::observation_interval_admissible(0i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_missing_source_rate_is_rejected() -> bool {
    !webs06_core::source_rate_present(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_missing_target_rate_is_rejected() -> bool {
    !webs06_core::target_rate_present(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_zero_delta_is_not_priced() -> bool {
    !webs06_core::threshold_reached(0i128, THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_negative_quantity_is_rejected() -> bool {
    !webs06_core::quantity_admissible(-1i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_production_utilization_gate_accepts_qualifying_usage() -> bool {
    webs06_core::filesystem_utilization_admissible(100i128, 1000i128, 1000i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn oversized_overutilized_filesystem_is_rejected() -> bool {
    webs06_core::filesystem_utilization_admissible(201i128, 1000i128, 1000i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_matching_volume_is_admissible() -> bool {
    webs06_core::check_volume_admissible(false, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_wrong_volume_is_rejected() -> bool {
    !webs06_core::check_volume_admissible(false, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_utilization_boundary_is_admissible() -> bool {
    webs06_core::filesystem_utilization_admissible(200i128, 1000i128, 500i128)
        && webs06_core::quantity_admissible(200i128)
        && webs06_core::rate_admissible(8i128)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[100]>))]
fn oversized_supported_target_is_exact() -> Option<i128> {
    webs06_core::checked_oversized_target(100i128)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn oversized_zero_usage_has_zero_target() -> Option<i128> {
    webs06_core::checked_oversized_target(0i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_complete_guest_evidence_is_admissible() -> bool {
    webs06_core::observation_interval_admissible(720i128)
        && webs06_core::guest_observation_admissible(true, true)
        && webs06_core::quantity_admissible(100i128)
        && webs06_core::quantity_admissible(90i128)
        && webs06_core::rate_admissible(10i128)
        && webs06_core::target_rate_present(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_missing_guest_evidence_is_rejected() -> bool {
    !webs06_core::guest_observation_admissible(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_incomplete_guest_window_is_rejected() -> bool {
    !webs06_core::guest_observation_admissible(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_incomplete_guest_never_enters_priced_path() -> bool {
    !webs06_core::guest_observation_admissible(true, false)
        && webs06_core::guest_observation_admissible(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn legacy_missing_rate_never_enters_priced_path() -> bool {
    !webs06_core::source_rate_present(false)
        && webs06_core::source_rate_present(true)
        && webs06_core::target_rate_present(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_negative_rate_is_rejected() -> bool {
    !webs06_core::rate_admissible(-1i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_negative_provisioned_is_rejected() -> bool {
    !webs06_core::quantity_admissible(-1i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_negative_used_is_rejected() -> bool {
    !webs06_core::quantity_admissible(-1i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exclusions_complete_and_clear_are_admissible() -> bool {
    webs06_core::exclusion_evidence_admissible(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[900]>))]
fn oversized_removable_capacity_is_exact() -> Option<i128> {
    webs06_core::oversized_removable(1000i128, 100i128)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[72000000]>))]
fn oversized_monthly_savings_is_exact() -> Option<i128> {
    let _target = webs06_core::checked_oversized_target(100i128)?;
    let removable = webs06_core::oversized_removable(1000i128, 100i128)?;
    webs06_core::checked_monthly_delta(removable, 80_000i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn truncated_micros_boundaries() -> bool {
    webs06_core::truncated_micros(81_000_000_000_000) == 8_100_000_000
        && webs06_core::truncated_micros(9_999) == 0
        && webs06_core::truncated_micros(10_000) == 1
        && webs06_core::truncated_micros(-9_999) == 0
        && webs06_core::truncated_micros(-10_000) == -1
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn oversized_adjacent_nonremovable_capacity_is_zero() -> Option<i128> {
    webs06_core::oversized_removable(99i128, 100i128)
}

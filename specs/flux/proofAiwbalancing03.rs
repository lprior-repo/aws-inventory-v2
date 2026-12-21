//! Flux contracts are attached to the same arithmetic kernel used by production.

#[path = "../../crates/assessment/src/waste/wbalancing03/flux_core.rs"]
mod balancing_kernel;

use balancing_kernel::{
    CAPACITY_RESERVATION_THRESHOLD, LOOKBACK_MS, LOOKBACK_SCALED_HOURS, TARGET_GROUP_THRESHOLD,
    capacity_maximum, capacity_quantity_within, capacity_reservation_counts_agree,
    capacity_reservation_counts_valid, capacity_reservation_inputs_admitted,
    capacity_reservation_is_idle, capacity_reservation_measurements_present, interval_matches,
    scope_matches, target_group_inputs_admitted, target_group_is_unattached,
    target_group_measurements_present, target_group_quantity_within,
};

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_inputs_admitted(true, true, true, true)]))]
fn target_group_matching_kind_source_unit_signal_is_admitted() -> bool {
    target_group_inputs_admitted(true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_inputs_admitted(false, true, true, true)]))]
fn target_group_wrong_kind_is_rejected() -> bool {
    target_group_inputs_admitted(false, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_inputs_admitted(true, false, true, true)]))]
fn target_group_wrong_source_is_rejected() -> bool {
    target_group_inputs_admitted(true, false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_inputs_admitted(true, true, false, true)]))]
fn target_group_wrong_unit_is_rejected() -> bool {
    target_group_inputs_admitted(true, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_inputs_admitted(true, true, true, false)]))]
fn target_group_wrong_signal_is_rejected() -> bool {
    target_group_inputs_admitted(true, true, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true)]))]
fn capacity_matching_kind_source_unit_signal_is_admitted() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_inputs_admitted(false, true, true, true)]))]
fn capacity_wrong_kind_is_rejected() -> bool {
    capacity_reservation_inputs_admitted(false, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_inputs_admitted(true, false, true, true)]))]
fn capacity_wrong_source_is_rejected() -> bool {
    capacity_reservation_inputs_admitted(true, false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_inputs_admitted(true, true, false, true)]))]
fn capacity_wrong_unit_is_rejected() -> bool {
    capacity_reservation_inputs_admitted(true, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_inputs_admitted(true, true, true, false)]))]
fn capacity_wrong_signal_is_rejected() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_measurements_present(true, true)]))]
fn target_group_required_measurements_are_present() -> bool {
    target_group_measurements_present(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_measurements_present(false, true)]))]
fn target_group_missing_attachment_count_is_rejected() -> bool {
    target_group_measurements_present(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_measurements_present(true, false)]))]
fn target_group_missing_unattached_hours_is_rejected() -> bool {
    target_group_measurements_present(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_inputs_admitted(true, true, true, true) && !target_group_measurements_present(false, true)]))]
fn target_group_unattached_without_attachment_observation_has_no_quantity() -> bool {
    target_group_inputs_admitted(true, true, true, true)
        && !target_group_measurements_present(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_inputs_admitted(true, true, true, true) && !target_group_measurements_present(true, false)]))]
fn target_group_unattached_without_hours_observation_has_no_quantity() -> bool {
    target_group_inputs_admitted(true, true, true, true)
        && !target_group_measurements_present(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_measurements_present(true, true, true, true, true, true)]))]
fn capacity_required_measurements_are_present() -> bool {
    capacity_reservation_measurements_present(true, true, true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_measurements_present(false, true, true, true, true, true)]))]
fn capacity_missing_total_instance_count_is_rejected() -> bool {
    capacity_reservation_measurements_present(false, true, true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_measurements_present(true, false, true, true, true, true)]))]
fn capacity_missing_available_instance_count_is_rejected() -> bool {
    capacity_reservation_measurements_present(true, false, true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_measurements_present(true, true, false, true, true, true)]))]
fn capacity_missing_unused_instance_hours_is_rejected() -> bool {
    capacity_reservation_measurements_present(true, true, false, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_measurements_present(true, true, true, false, true, true)]))]
fn capacity_missing_instance_type_is_rejected() -> bool {
    capacity_reservation_measurements_present(true, true, true, false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_measurements_present(true, true, true, true, false, true)]))]
fn capacity_missing_platform_is_rejected() -> bool {
    capacity_reservation_measurements_present(true, true, true, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_measurements_present(true, true, true, true, true, false)]))]
fn capacity_missing_tenancy_is_rejected() -> bool {
    capacity_reservation_measurements_present(true, true, true, true, true, false)
}

#[cfg_attr(flux, flux::sig(fn(total: u16, available: u16) -> bool{v: v == (total > 0 && available <= total)}))]
fn reservation_any_counts_reject_empty_or_overallocated() -> bool {
    capacity_reservation_counts_valid(total, available)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_counts_valid(1, 1)]))]
fn reservation_equal_total_and_available_are_valid() -> bool {
    capacity_reservation_counts_valid(1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_counts_valid(1, 2)]))]
fn reservation_available_one_over_total_is_invalid() -> bool {
    capacity_reservation_counts_valid(1, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_counts_valid(0, 0)]))]
fn reservation_zero_total_is_invalid() -> bool {
    capacity_reservation_counts_valid(0, 0)
}

#[cfg_attr(flux, flux::sig(fn(available: u16{available > 0}, quantity: i128{quantity > 0}) -> bool{v: v == ((available == 0) == (quantity == 0))}))]
fn reservation_positive_capacity_and_hours_agree() -> bool {
    capacity_reservation_counts_agree(available, quantity)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_counts_agree(0, 0)]))]
fn reservation_zero_capacity_matches_zero_hours() -> bool {
    capacity_reservation_counts_agree(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_counts_agree(0, SCALE)]))]
fn reservation_zero_capacity_with_positive_hours_conflicts() -> bool {
    capacity_reservation_counts_agree(0, SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_counts_agree(1, 0)]))]
fn reservation_positive_capacity_with_zero_hours_conflicts() -> bool {
    capacity_reservation_counts_agree(1, 0)
}

#[cfg_attr(flux, flux::sig(fn(available: u16, quantity: i128) -> bool{v: v == (available > 0 && quantity > 0)}))]
fn reservation_idle_requires_positive_capacity_and_hours() -> bool {
    capacity_reservation_is_idle(available, quantity)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_is_idle(1, 1)]))]
fn reservation_positive_capacity_and_hours_is_idle() -> bool {
    capacity_reservation_is_idle(1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_is_idle(0, 0)]))]
fn reservation_zero_capacity_is_not_idle() -> bool {
    capacity_reservation_is_idle(0, 0)
}

#[cfg_attr(flux, flux::sig(fn(attachments: u64) -> bool{v: v == (attachments == 0)}))]
fn target_group_unattached_requires_zero_attachments() -> bool {
    target_group_is_unattached(attachments)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_is_unattached(0)]))]
fn target_group_zero_attachments_is_unattached() -> bool {
    target_group_is_unattached(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_is_unattached(1)]))]
fn target_group_one_attachment_is_not_unattached() -> bool {
    target_group_is_unattached(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true) && !capacity_reservation_measurements_present(false, true, true, true, true, true)]))]
fn reservation_without_total_instances_has_no_quantity() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
        && !capacity_reservation_measurements_present(false, true, true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true) && !capacity_reservation_measurements_present(true, false, true, true, true, true)]))]
fn reservation_without_available_instances_has_no_quantity() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
        && !capacity_reservation_measurements_present(true, false, true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true) && !capacity_reservation_measurements_present(true, true, false, true, true, true)]))]
fn reservation_without_unused_hours_has_no_quantity() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
        && !capacity_reservation_measurements_present(true, true, false, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true) && !capacity_reservation_measurements_present(true, true, true, false, true, true)]))]
fn reservation_without_instance_type_has_no_quantity() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
        && !capacity_reservation_measurements_present(true, true, true, false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true) && !capacity_reservation_measurements_present(true, true, true, true, false, true)]))]
fn reservation_without_platform_has_no_quantity() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
        && !capacity_reservation_measurements_present(true, true, true, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_inputs_admitted(true, true, true, true) && !capacity_reservation_measurements_present(true, true, true, true, true, false)]))]
fn reservation_without_tenancy_has_no_quantity() -> bool {
    capacity_reservation_inputs_admitted(true, true, true, true)
        && !capacity_reservation_measurements_present(true, true, true, true, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[scope_matches(true, 77, 77)]))]
fn target_group_complete_scope_is_admitted() -> bool {
    scope_matches(true, 77, 77)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!scope_matches(false, 77, 77)]))]
fn target_group_incomplete_scope_is_rejected() -> bool {
    scope_matches(false, 77, 77)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!scope_matches(true, 78, 77)]))]
fn capacity_reservation_wrong_scope_is_rejected() -> bool {
    scope_matches(true, 78, 77)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[interval_matches(true, 1_000_000, 1_000_000 + LOOKBACK_MS, LOOKBACK_MS)]))]
fn target_group_exact_seven_day_observation_is_admitted() -> bool {
    interval_matches(true, 1_000_000, 1_000_000 + LOOKBACK_MS, LOOKBACK_MS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!interval_matches(false, 1_000_000, 1_000_000 + LOOKBACK_MS, LOOKBACK_MS)]))]
fn capacity_reservation_incomplete_observation_is_rejected() -> bool {
    interval_matches(false, 1_000_000, 1_000_000 + LOOKBACK_MS, LOOKBACK_MS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!interval_matches(true, 1_000_000, 1_000_000 + LOOKBACK_MS - 1, LOOKBACK_MS)]))]
fn capacity_reservation_short_observation_is_rejected() -> bool {
    interval_matches(true, 1_000_000, 1_000_000 + LOOKBACK_MS - 1, LOOKBACK_MS)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{0 <= quantity && quantity <= LOOKBACK_SCALED_HOURS}) -> bool[quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS]))]
fn target_group_any_admissible_hours_respect_seven_day_bound(quantity: i128) -> bool {
    target_group_quantity_within(quantity)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_quantity_within(LOOKBACK_SCALED_HOURS)]))]
fn target_group_exact_maximum_is_admitted() -> bool {
    target_group_quantity_within(LOOKBACK_SCALED_HOURS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_quantity_within(LOOKBACK_SCALED_HOURS + 1)]))]
fn target_group_one_over_maximum_is_rejected() -> bool {
    target_group_quantity_within(LOOKBACK_SCALED_HOURS + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_quantity_within(-1)]))]
fn target_group_negative_quantity_is_rejected() -> bool {
    target_group_quantity_within(-1)
}

#[cfg_attr(flux, flux::sig(fn(available: u16) -> bool[capacity_maximum(available) == available as int * LOOKBACK_SCALED_HOURS]))]
fn capacity_maximum_tracks_available_instances(available: u16) -> bool {
    capacity_maximum(available) == i128::from(available) * LOOKBACK_SCALED_HOURS
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, available: u16{available > 0}) -> bool{v: v == (0 <= quantity && quantity <= available as int * LOOKBACK_SCALED_HOURS)}))]
fn capacity_any_admissible_hours_are_bounded_by_available_instances(
    quantity: i128,
    available: u16,
) -> bool {
    capacity_quantity_within(quantity, available)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_quantity_within(LOOKBACK_SCALED_HOURS, 1)]))]
fn capacity_one_available_exact_maximum_is_admitted() -> bool {
    capacity_quantity_within(LOOKBACK_SCALED_HOURS, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_quantity_within(LOOKBACK_SCALED_HOURS + 1, 1)]))]
fn capacity_one_available_one_over_maximum_is_rejected() -> bool {
    capacity_quantity_within(LOOKBACK_SCALED_HOURS + 1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_quantity_within(2 * LOOKBACK_SCALED_HOURS, 2)]))]
fn capacity_two_available_exact_maximum_is_admitted() -> bool {
    capacity_quantity_within(2 * LOOKBACK_SCALED_HOURS, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_quantity_within(2 * LOOKBACK_SCALED_HOURS + 1, 2)]))]
fn capacity_two_available_one_over_maximum_is_rejected() -> bool {
    capacity_quantity_within(2 * LOOKBACK_SCALED_HOURS + 1, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_quantity_within(-1, 1)]))]
fn capacity_negative_quantity_is_rejected() -> bool {
    capacity_quantity_within(-1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_threshold_reached(TARGET_GROUP_THRESHOLD)]))]
fn target_group_exact_threshold_is_included() -> bool {
    target_group_threshold_reached(TARGET_GROUP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_threshold_reached(TARGET_GROUP_THRESHOLD - 1)]))]
fn target_group_one_below_threshold_is_excluded() -> bool {
    target_group_threshold_reached(TARGET_GROUP_THRESHOLD - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!target_group_threshold_reached(-1)]))]
fn target_group_negative_quantity_is_rejected() -> bool {
    target_group_threshold_reached(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[target_group_threshold_reached(TARGET_GROUP_THRESHOLD + 1)]))]
fn target_group_one_over_threshold_is_included() -> bool {
    target_group_threshold_reached(TARGET_GROUP_THRESHOLD + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_threshold_reached(CAPACITY_RESERVATION_THRESHOLD)]))]
fn capacity_exact_threshold_is_included() -> bool {
    capacity_reservation_threshold_reached(CAPACITY_RESERVATION_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_threshold_reached(CAPACITY_RESERVATION_THRESHOLD - 1)]))]
fn capacity_one_below_threshold_is_excluded() -> bool {
    capacity_reservation_threshold_reached(CAPACITY_RESERVATION_THRESHOLD - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_threshold_reached(-1)]))]
fn capacity_negative_quantity_is_rejected() -> bool {
    capacity_reservation_threshold_reached(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[capacity_reservation_threshold_reached(CAPACITY_RESERVATION_THRESHOLD + 1)]))]
fn capacity_one_over_threshold_is_included() -> bool {
    capacity_reservation_threshold_reached(CAPACITY_RESERVATION_THRESHOLD + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!capacity_reservation_threshold_reached(0)]))]
fn zero_quantity_is_not_a_capacity_candidate() -> bool {
    capacity_reservation_threshold_reached(0)
}

//! Refinements exercise the exact pure kernels called by production WS301.

#[path = "../../crates/assessment/src/waste/ws301/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::size_gib(536870911) == 0]))]
fn bytes_just_below_one_gib_round_down() -> bool {
    flux_core::size_gib(536_870_911) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::size_gib(1073741824) == 1]))]
fn exact_one_gib_is_one_gib_month_unit() -> bool {
    flux_core::size_gib(1_073_741_824) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::size_gib(1073741825) == 1]))]
fn byte_above_one_gib_does_not_round_up() -> bool {
    flux_core::size_gib(1_073_741_825) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::monthly_delta(536870911, 230000000) == Some(0)]))]
fn sub_gib_bytes_produce_no_whole_gib_savings() -> bool {
    flux_core::monthly_delta(536_870_911, 230_000_000) == Some(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::monthly_delta(5368709120, 230000000) == Some(1150000000)]))]
fn five_gib_at_scaled_usd_0023_monthly_rate_is_exact() -> bool {
    flux_core::monthly_delta(5_368_709_120, 230_000_000) == Some(1_150_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::monthly_delta(170141183460469231731687303715884105727, 170141183460469231731687303715884105727) == None]))]
fn overflowing_monthly_savings_are_not_a_fabricated_amount() -> bool {
    match flux_core::monthly_delta(i128::MAX, i128::MAX) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::threshold_met(100, 100)]))]
fn savings_at_exact_positive_threshold_are_admitted() -> bool {
    flux_core::threshold_met(100, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::threshold_met(99, 100)]))]
fn savings_one_scaled_unit_below_threshold_are_rejected() -> bool {
    !flux_core::threshold_met(99, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::threshold_met(0, 0)]))]
fn zero_savings_never_becomes_a_billing_finding() -> bool {
    !flux_core::threshold_met(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::threshold_met(-1, -1)]))]
fn negative_delta_never_becomes_a_billing_finding() -> bool {
    !flux_core::threshold_met(-1, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, 30, 30, true, 230000000) == 0]))]
fn abandoned_parts_at_exact_lookback_with_valid_rate_reach_pricing() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, true, 230_000_000) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, 31, 30, true, 230000000) == 0]))]
fn age_above_lookback_remains_eligible() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 31, 30, true, 230_000_000) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, 30, 30, false, -1) == 5]))]
fn invalid_rate_precedes_missing_rate_and_age_checks() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, false, -1) == 5
}
#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, 29, 30, true, 230000000) == 7]))]
fn one_day_below_lookback_is_not_eligible() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 29, 30, true, 230_000_000) == 7
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(0, 2, true, 30, 30, true, 230000000) == 2]))]
fn zero_incomplete_bytes_are_not_eligible() -> bool {
    flux_core::abandoned_gate(0, 2, true, 30, 30, true, 230_000_000) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(-1, 2, true, 30, 30, true, 230000000) == 1]))]
fn negative_incomplete_bytes_are_not_credible() -> bool {
    flux_core::abandoned_gate(-1, 2, true, 30, 30, true, 230_000_000) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 0, true, 30, 30, true, 230000000) == 3]))]
fn missing_storage_class_is_unassessed() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 0, true, 30, 30, true, 230_000_000) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 1, true, 30, 30, true, 230000000) == 4]))]
fn non_standard_storage_is_not_eligible() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 1, true, 30, 30, true, 230_000_000) == 4
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, false, 0, 30, true, 230000000) == 6]))]
fn missing_part_age_is_unassessed() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, false, 0, 30, true, 230_000_000) == 6
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, -1, 30, true, 230000000) == 1]))]
fn negative_part_age_is_not_credible() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, -1, 30, true, 230_000_000) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, 30, 30, true, -1) == 5]))]
fn negative_monthly_rate_is_unassessed() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, true, -1) == 5
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::abandoned_gate(1073741824, 2, true, 30, 30, false, 0) == 8]))]
fn missing_monthly_rate_is_unassessed() -> bool {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, false, 0) == 8
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::policy_gap_outcome(1) == 0]))]
fn observed_abort_rule_excludes_policy_gap() -> bool {
    flux_core::policy_gap_outcome(1) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[flux_core::policy_gap_outcome(2) == 2]))]
fn absent_abort_rule_is_the_unpriced_policy_gap() -> bool {
    flux_core::policy_gap_outcome(2) == 2
}

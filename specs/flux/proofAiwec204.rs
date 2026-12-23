#[path = "../../crates/assessment/src/waste/wec204/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn reserved_missing_term_is_unknown() -> u8 {
    flux_core::reserved_capacity_signal_gate(
        true, 10, 30, 1, false, 0, true, true, true, 0, true, false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn reserved_missing_coverage_is_unknown() -> u8 {
    flux_core::reserved_capacity_signal_gate(
        true, 10, 30, 1, true, 365, false, false, true, 0, true, false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 4}))]
fn reserved_full_positive_gate_is_finding() -> u8 {
    flux_core::reserved_capacity_signal_gate(
        true, 30, 30, 1, true, 365, true, true, true, 0, true, false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 3}))]
fn reserved_one_day_above_horizon_is_no_finding() -> u8 {
    flux_core::reserved_capacity_signal_gate(
        true, 31, 30, 1, true, 365, true, true, true, 0, true, false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn host_missing_assignment_history_is_unknown() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, false, 0, false, 0, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 4}))]
fn host_zero_running_over_thirty_days_is_finding() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 0, true, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 9}))]
fn host_running_instance_is_near_miss() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 1, true, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 1}))]
fn host_utilization_above_one_hundred_is_invalid() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 0, true, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 2}))]
fn host_mismatched_window_is_rejected() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 0, true, 13, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 3}))]
fn host_active_hours_are_ineligible() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 1, true, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 4}))]
fn host_exact_idle_threshold_is_unpriced() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 0, true, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 3}))]
fn host_one_percent_above_threshold_is_ineligible() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(true, true, true, true, true, 0, true, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == false}))]
fn zero_savings_amount_is_not_recommendable() -> bool {
    flux_core::positive_savings_amount(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == false}))]
fn negative_savings_amount_is_not_recommendable() -> bool {
    flux_core::positive_savings_amount(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
fn one_savings_unit_is_recommendable() -> bool {
    flux_core::positive_savings_amount(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
fn maximum_savings_amount_is_recommendable() -> bool {
    flux_core::positive_savings_amount(i128::MAX)
}

fn main() {}

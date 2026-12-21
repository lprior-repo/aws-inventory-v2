//! Flux witnesses call the exact production EC2 decision kernels.

#[path = "../../crates/assessment/src/waste/wec204/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> u8[0]))]
fn reserved_missing_end_is_not_a_match() -> u8 {
    flux_core::reserved_capacity_signal_gate(None, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
fn reserved_negative_end_is_invalid() -> u8 {
    flux_core::reserved_capacity_signal_gate(Some(-1), 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[4]))]
fn reserved_exact_horizon_is_unpriced() -> u8 {
    flux_core::reserved_capacity_signal_gate(Some(30), 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[3]))]
fn reserved_one_day_above_horizon_is_ineligible() -> u8 {
    flux_core::reserved_capacity_signal_gate(Some(31), 30)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[0]))]
fn host_missing_utilization_is_not_a_match() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(0), None, Some(14), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
fn host_negative_hours_are_invalid() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(-1), Some(0), Some(14), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
fn host_utilization_above_one_hundred_is_invalid() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(0), Some(101), Some(14), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[2]))]
fn host_mismatched_window_is_rejected() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(0), Some(0), Some(13), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[3]))]
fn host_active_hours_are_ineligible() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(1), Some(0), Some(14), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[4]))]
fn host_exact_idle_threshold_is_unpriced() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(0), Some(5), Some(14), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[3]))]
fn host_one_percent_above_threshold_is_ineligible() -> u8 {
    flux_core::idle_dedicated_host_signal_gate(Some(0), Some(6), Some(14), 14, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_savings_amount_is_not_recommendable() -> bool {
    flux_core::positive_savings_amount(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_savings_amount_is_not_recommendable() -> bool {
    flux_core::positive_savings_amount(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_savings_unit_is_recommendable() -> bool {
    flux_core::positive_savings_amount(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn maximum_savings_amount_is_recommendable() -> bool {
    flux_core::positive_savings_amount(i128::MAX)
}

fn main() {}

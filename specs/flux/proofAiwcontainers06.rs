#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wcontainers06/flux_core.rs"]
mod wcontainers06_flux_core;

#[cfg_attr(flux, flux::sig(fn(provisioned: i128{provisioned >= 0}, observed: i128{observed >= 0}) -> Option<i128{v: v == provisioned - observed}>))]
pub fn memory_difference_exact(provisioned: i128, observed: i128) -> Option<i128> {
    wcontainers06_flux_core::reclaimable_memory_mib(provisioned, observed)
}

#[cfg_attr(flux, flux::sig(fn(desired: i128{desired >= 0}, minimum: i128{minimum >= 0}) -> Option<i128{v: v == desired - minimum}>))]
pub fn desired_difference_exact(desired: i128, minimum: i128) -> Option<i128> {
    wcontainers06_flux_core::excess_tasks(desired, minimum)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[0]))]
pub fn memory_missing_rate_is_distinguished() -> u8 {
    wcontainers06_flux_core::rate_status(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[0]))]
pub fn desired_missing_rate_is_distinguished() -> u8 {
    wcontainers06_flux_core::rate_status(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[2]))]
pub fn memory_zero_rate_is_valid() -> u8 {
    wcontainers06_flux_core::rate_status(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[2]))]
pub fn desired_zero_rate_is_valid() -> u8 {
    wcontainers06_flux_core::rate_status(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn memory_negative_rate_is_distinguished() -> u8 {
    wcontainers06_flux_core::rate_status(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn desired_negative_rate_is_distinguished() -> u8 {
    wcontainers06_flux_core::rate_status(true, false)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity < 0}) -> bool[false]))]
pub fn memory_negative_quantity_is_rejected(quantity: i128) -> bool {
    wcontainers06_flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity < 0}) -> bool[false]))]
pub fn desired_negative_quantity_is_rejected(quantity: i128) -> bool {
    wcontainers06_flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity >= 0}) -> bool[true]))]
pub fn memory_nonnegative_quantity_is_valid(quantity: i128) -> bool {
    wcontainers06_flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity >= 0}) -> bool[true]))]
pub fn desired_nonnegative_quantity_is_valid(quantity: i128) -> bool {
    wcontainers06_flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128{rate < 0}) -> u8[1]))]
pub fn memory_negative_rate_is_rejected(rate: i128) -> u8 {
    wcontainers06_flux_core::rate_status(true, rate >= 0)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128{rate < 0}) -> u8[1]))]
pub fn desired_negative_rate_is_rejected(rate: i128) -> u8 {
    wcontainers06_flux_core::rate_status(true, rate >= 0)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)}))]
pub fn memory_threshold_admits(cost: i128, threshold: i128) -> bool {
    micros::meets_threshold(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)}))]
pub fn desired_threshold_admits(cost: i128, threshold: i128) -> bool {
    micros::meets_threshold(cost, threshold)
}
#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0}, threshold: i128{threshold == cost}) -> i128[cost]))]
pub fn memory_savings_at_exact_threshold(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold >= 0 && threshold + 1 == cost}) -> i128[cost]))]
pub fn memory_savings_one_above_threshold(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold == cost + 1}) -> i128[0]))]
pub fn memory_savings_one_below_threshold(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0}, threshold: i128{threshold == cost}) -> i128[cost]))]
pub fn desired_savings_at_exact_threshold(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold >= 0 && threshold + 1 == cost}) -> i128[cost]))]
pub fn desired_savings_one_above_threshold(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold == cost + 1}) -> i128[0]))]
pub fn desired_savings_one_below_threshold(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold < 0}) -> bool[false]))]
pub fn memory_negative_threshold_is_rejected(threshold: i128) -> bool {
    wcontainers06_flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold >= 0}) -> bool[true]))]
pub fn memory_nonnegative_threshold_is_valid(threshold: i128) -> bool {
    wcontainers06_flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold < 0}) -> bool[false]))]
pub fn desired_negative_threshold_is_rejected(threshold: i128) -> bool {
    wcontainers06_flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold >= 0}) -> bool[true]))]
pub fn desired_nonnegative_threshold_is_valid(threshold: i128) -> bool {
    wcontainers06_flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost == 0}, threshold: i128) -> i128[0]))]
pub fn zero_memory_cost_is_not_a_claim(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost == 0}, threshold: i128) -> i128[0]))]
pub fn zero_desired_cost_is_not_a_claim(cost: i128, threshold: i128) -> i128 {
    wcontainers06_flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn memory_overflow_is_unpriced() -> bool {
    match wcontainers06_flux_core::monthly_cost(i128::MAX, 2) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn desired_overflow_is_unpriced() -> bool {
    match wcontainers06_flux_core::monthly_cost(i128::MAX, 2) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn memory_monthly_product_is_exact() -> bool {
    match wcontainers06_flux_core::monthly_cost(25, 2) {
        Some(cost) => cost == 50,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn desired_monthly_product_is_exact() -> bool {
    match wcontainers06_flux_core::monthly_cost(25, 2) {
        Some(cost) => cost == 50,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn observation_interval_is_checked() -> bool {
    wcontainers06_flux_core::observation_interval_covers(0, 2_592_000_000, 30)
}

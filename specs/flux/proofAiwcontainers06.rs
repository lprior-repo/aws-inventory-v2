#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wcontainers06/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(provisioned: i128{provisioned >= 0}, observed: i128{observed >= 0}) -> Option<i128[provisioned - observed]>[true]))]
pub fn memory_difference_exact(provisioned: i128, observed: i128) -> Option<i128> {
    flux_core::reclaimable_memory_mib(provisioned, observed)
}

#[cfg_attr(flux, flux::sig(fn(desired: i128{desired >= 0}, observed_peak: i128{observed_peak >= 0}) -> Option<i128[desired - observed_peak]>[true]))]
pub fn desired_difference_exact(desired: i128, observed_peak: i128) -> Option<i128> {
    flux_core::excess_tasks(desired, observed_peak)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[0]))]
pub fn memory_missing_rate_is_distinguished() -> u8 {
    flux_core::rate_status(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[0]))]
pub fn desired_missing_rate_is_distinguished() -> u8 {
    flux_core::rate_status(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[2]))]
pub fn memory_zero_rate_is_valid() -> u8 {
    flux_core::rate_status(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[2]))]
pub fn desired_zero_rate_is_valid() -> u8 {
    flux_core::rate_status(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn memory_negative_rate_is_distinguished() -> u8 {
    flux_core::rate_status(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn desired_negative_rate_is_distinguished() -> u8 {
    flux_core::rate_status(true, false)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity < 0}) -> bool[false]))]
pub fn memory_negative_quantity_is_rejected(quantity: i128) -> bool {
    flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity < 0}) -> bool[false]))]
pub fn desired_negative_quantity_is_rejected(quantity: i128) -> bool {
    flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity >= 0}) -> bool[true]))]
pub fn memory_nonnegative_quantity_is_valid(quantity: i128) -> bool {
    flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity >= 0}) -> bool[true]))]
pub fn desired_nonnegative_quantity_is_valid(quantity: i128) -> bool {
    flux_core::quantity_is_valid(quantity)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128{rate < 0}) -> u8[1]))]
pub fn memory_negative_rate_is_rejected(rate: i128) -> u8 {
    flux_core::rate_status(true, rate >= 0)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128{rate < 0}) -> u8[1]))]
pub fn desired_negative_rate_is_rejected(rate: i128) -> u8 {
    flux_core::rate_status(true, rate >= 0)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)}))]
pub fn memory_threshold_admits(cost: i128, threshold: i128) -> bool {
    flux_core::meets_savings_threshold(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)}))]
pub fn desired_threshold_admits(cost: i128, threshold: i128) -> bool {
    flux_core::meets_savings_threshold(cost, threshold)
}
#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0}, threshold: i128{threshold == cost}) -> i128[cost]))]
pub fn memory_savings_at_exact_threshold(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold >= 0 && threshold + 1 == cost}) -> i128[cost]))]
pub fn memory_savings_one_above_threshold(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold == cost + 1}) -> i128[0]))]
pub fn memory_savings_one_below_threshold(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0}, threshold: i128{threshold == cost}) -> i128[cost]))]
pub fn desired_savings_at_exact_threshold(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold >= 0 && threshold + 1 == cost}) -> i128[cost]))]
pub fn desired_savings_one_above_threshold(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0 && cost < i128::MAX}, threshold: i128{threshold == cost + 1}) -> i128[0]))]
pub fn desired_savings_one_below_threshold(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold < 0}) -> bool[false]))]
pub fn memory_negative_threshold_is_rejected(threshold: i128) -> bool {
    flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold >= 0}) -> bool[true]))]
pub fn memory_nonnegative_threshold_is_valid(threshold: i128) -> bool {
    flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold < 0}) -> bool[false]))]
pub fn desired_negative_threshold_is_rejected(threshold: i128) -> bool {
    flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{threshold >= 0}) -> bool[true]))]
pub fn desired_nonnegative_threshold_is_valid(threshold: i128) -> bool {
    flux_core::threshold_is_valid(threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost == 0}, threshold: i128) -> i128[0]))]
pub fn zero_memory_cost_is_not_a_claim(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost == 0}, threshold: i128) -> i128[0]))]
pub fn zero_desired_cost_is_not_a_claim(cost: i128, threshold: i128) -> i128 {
    flux_core::savings_at_gate(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
pub fn memory_overflow_is_unpriced() -> Option<i128> {
    flux_core::monthly_cost(i128::MAX, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
pub fn desired_overflow_is_unpriced() -> Option<i128> {
    flux_core::monthly_cost(i128::MAX, 2)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity >= 0}, rate: i128{rate >= 0}) -> Option<i128{v: v == quantity * rate}>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX]))]
pub fn memory_monthly_product_is_exact(quantity: i128, rate: i128) -> Option<i128> {
    flux_core::monthly_cost(quantity, rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128{quantity >= 0}, rate: i128{rate >= 0}) -> Option<i128{v: v == quantity * rate}>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX]))]
pub fn desired_monthly_product_is_exact(quantity: i128, rate: i128) -> Option<i128> {
    flux_core::monthly_cost(quantity, rate)
}

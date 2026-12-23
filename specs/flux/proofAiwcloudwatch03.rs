//! Flux checks call the same pure CloudWatch decision core used in production.

#[path = "../../crates/assessment/src/waste/wcloudwatch03/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[21]>[true]))]
fn metric_product_is_exact() -> Option<i128> {
    flux_core::checked_mul_i128(3, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[i128::MAX]>[true]))]
fn metric_product_max_is_exact() -> Option<i128> {
    flux_core::checked_mul_i128(i128::MAX, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[55]>[true]))]
fn alarm_product_is_exact() -> Option<i128> {
    flux_core::checked_mul_i128(5, 11)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[i128::MIN]>[true]))]
fn alarm_product_min_is_exact() -> Option<i128> {
    flux_core::checked_mul_i128(i128::MIN, 1)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn metric_product_overflow_is_not_priced() -> Option<i128> {
    flux_core::checked_mul_i128(i128::MAX, 2)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn alarm_product_overflow_is_not_priced() -> Option<i128> {
    flux_core::checked_mul_i128(i128::MIN, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn metric_zero_quantity_is_admissible() -> bool {
    flux_core::count_valid(0, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn metric_negative_quantity_is_inadmissible() -> bool {
    flux_core::count_valid(-1, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn metric_quantity_at_cap_is_admissible() -> bool {
    flux_core::count_valid(100_000, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn metric_quantity_above_cap_is_inadmissible() -> bool {
    flux_core::count_valid(100_001, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn alarm_zero_quantity_is_admissible() -> bool {
    flux_core::count_valid(0, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn alarm_negative_quantity_is_inadmissible() -> bool {
    flux_core::count_valid(-1, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn alarm_quantity_at_cap_is_admissible() -> bool {
    flux_core::count_valid(100_000, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn alarm_quantity_above_cap_is_inadmissible() -> bool {
    flux_core::count_valid(100_001, 100_000)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[0, 10_000]))]
fn metric_threshold_exact_is_priced() -> flux_core::Classification {
    flux_core::threshold_classification(10_000, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[1, 9_999]))]
fn metric_threshold_one_below_is_not_priced() -> flux_core::Classification {
    flux_core::threshold_classification(9_999, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[1, 0]))]
fn metric_zero_cost_is_not_priced_at_zero_threshold() -> flux_core::Classification {
    flux_core::threshold_classification(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[1, -1]))]
fn metric_negative_cost_is_not_priced() -> flux_core::Classification {
    flux_core::threshold_classification(-1, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[0, 10_000]))]
fn alarm_threshold_exact_is_priced() -> flux_core::Classification {
    flux_core::threshold_classification(10_000, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[1, 9_999]))]
fn alarm_threshold_one_below_is_not_priced() -> flux_core::Classification {
    flux_core::threshold_classification(9_999, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[1, 0]))]
fn alarm_zero_cost_is_not_priced_at_zero_threshold() -> flux_core::Classification {
    flux_core::threshold_classification(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> flux_core::Classification[1, -1]))]
fn alarm_negative_cost_is_not_priced() -> flux_core::Classification {
    flux_core::threshold_classification(-1, 10_000)
}

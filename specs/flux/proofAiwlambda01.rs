//! Flux checks call exact Lambda decision kernels used by each check ID in
//! production, including the billable unit conversion for published quotes.

#![allow(unused)]

#[path = "../../crates/assessment/src/waste/wlambda01/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn idle_requires_present_zero_observation() -> bool {
    decision::idle_observation_is_idle(Some(0))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_idle_observation_is_not_idle() -> bool {
    decision::idle_observation_is_idle(Some(-1))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_idle_observation_is_not_zero() -> bool {
    decision::idle_observation_is_idle(None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_provisioned_idle_observation_is_not_idle() -> bool {
    decision::idle_observation_is_idle(Some(-1))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nonzero_idle_observation_is_rejected() -> bool {
    decision::idle_observation_is_idle(Some(1))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn peak_one_below_provisioned_is_excess() -> bool {
    decision::excess_capacity_is_reducible(Some(9), Some(10))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn peak_equal_to_provisioned_is_not_excess() -> bool {
    decision::excess_capacity_is_reducible(Some(10), Some(10))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn peak_above_provisioned_is_not_excess() -> bool {
    decision::excess_capacity_is_reducible(Some(11), Some(10))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_excess_measurement_is_inadmissible() -> bool {
    decision::excess_capacity_is_reducible(Some(-1), Some(10))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_provisioned_level_is_inadmissible() -> bool {
    decision::excess_capacity_is_reducible(Some(9), Some(-10))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn maximum_peak_below_maximum_provisioned_is_excess() -> bool {
    decision::excess_capacity_is_reducible(Some(i128::MAX - 1), Some(i128::MAX))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_peak_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(None, Some(10))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_provisioned_level_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(Some(9), None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn both_excess_observations_missing_are_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(None, None)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[730_000]>[true]))]
fn exact_idle_monthly_quantity() -> Option<i128> {
    decision::checked_level_product(1_000, 730)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[657_000]>[true]))]
fn exact_excess_monthly_quantity() -> Option<i128> {
    decision::checked_excess_product(1_000, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[21_900_000]>[true]))]
fn exact_monthly_rate_delta() -> Option<i128> {
    decision::checked_rate_delta(7_300, 3_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn threshold_includes_exact_boundary() -> bool {
    decision::delta_meets_threshold(1_000_000, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn threshold_rejects_one_below() -> bool {
    decision::delta_meets_threshold(999_999, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn idle_savings_at_exact_monthly_policy_threshold_qualify() -> bool {
    decision::delta_meets_threshold(1_000_000, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_savings_one_below_monthly_policy_threshold_do_not_qualify() -> bool {
    decision::delta_meets_threshold(999_999, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn excess_savings_at_exact_monthly_policy_threshold_qualify() -> bool {
    decision::delta_meets_threshold(1_000_000, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn excess_savings_one_below_monthly_policy_threshold_do_not_qualify() -> bool {
    decision::delta_meets_threshold(999_999, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn idle_provisioned_published_quote_composes_monthly_savings() -> bool {
    if !decision::idle_observation_is_idle(Some(0)) {
        return false;
    }
    match decision::checked_level_product(10, 730) {
        Some(monthly_capacity_hours) => {
            match decision::rate_micros_per_concurrency_hour(25_000_000, 128) {
                Some(hourly_rate) => {
                    match decision::checked_rate_delta(monthly_capacity_hours, hourly_rate) {
                        Some(monthly_savings) => {
                            monthly_savings == 8_212_500_000
                                && decision::delta_meets_threshold(monthly_savings, 1_000_000)
                        }
                        None => false,
                    }
                }
                None => false,
            }
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_provisioned_published_quote_one_below_composed_threshold_does_not_qualify() -> bool {
    if !decision::idle_observation_is_idle(Some(0)) {
        return false;
    }
    match decision::checked_level_product(10, 730) {
        Some(monthly_capacity_hours) => {
            match decision::rate_micros_per_concurrency_hour(25_000_000, 128) {
                Some(hourly_rate) => {
                    match decision::checked_rate_delta(monthly_capacity_hours, hourly_rate) {
                        Some(monthly_savings) => {
                            monthly_savings == 8_212_500_000
                                && decision::delta_meets_threshold(monthly_savings, 8_212_500_001)
                        }
                        None => false,
                    }
                }
                None => false,
            }
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn excess_provisioned_published_quote_composes_monthly_savings() -> bool {
    if decision::idle_observation_is_idle(Some(120))
        || !decision::excess_capacity_is_reducible(Some(3), Some(10))
    {
        return false;
    }
    match decision::checked_excess_product(10, 3) {
        Some(monthly_excess_hours) => {
            match decision::rate_micros_per_concurrency_hour(25_000_000, 128) {
                Some(hourly_rate) => {
                    match decision::checked_rate_delta(monthly_excess_hours, hourly_rate) {
                        Some(monthly_savings) => {
                            monthly_savings == 5_748_750_000
                                && decision::delta_meets_threshold(monthly_savings, 1_000_000)
                        }
                        None => false,
                    }
                }
                None => false,
            }
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn excess_provisioned_published_quote_one_below_composed_threshold_does_not_qualify() -> bool {
    if decision::idle_observation_is_idle(Some(120))
        || !decision::excess_capacity_is_reducible(Some(3), Some(10))
    {
        return false;
    }
    match decision::checked_excess_product(10, 3) {
        Some(monthly_excess_hours) => {
            match decision::rate_micros_per_concurrency_hour(25_000_000, 128) {
                Some(hourly_rate) => {
                    match decision::checked_rate_delta(monthly_excess_hours, hourly_rate) {
                        Some(monthly_savings) => {
                            monthly_savings == 5_748_750_000
                                && decision::delta_meets_threshold(monthly_savings, 5_748_750_001)
                        }
                        None => false,
                    }
                }
                None => false,
            }
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn threshold_rejects_zero_even_for_zero_threshold() -> bool {
    decision::delta_meets_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn threshold_rejects_negative_delta_for_zero_threshold() -> bool {
    decision::delta_meets_threshold(-1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v == 1_800 && v >= 0}>[true]))]
fn exact_binary_mib_quote_converts_to_micros_per_hour() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(5_120_000, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v == 28_800 && v >= 0}>[true]))]
fn sixteen_mib_quote_conversion_scales_memory() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(5_120_000, 16)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v == 7_200 && v >= 0}>[true]))]
fn exact_decimal_quote_converts_without_rounding() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(20_480_000, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn fractional_micro_quote_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn quote_one_unit_above_exact_conversion_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(20_480_001, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn zero_memory_quote_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(5_120_000, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn negative_memory_quote_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(5_120_000, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v == 3_600}>[true]))]
fn exact_quote_above_previous_boundary_is_priced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(10_240_000, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn negative_quote_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(-5_120_000, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn quote_hourly_product_overflow_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(i128::MAX, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn second_hourly_product_overflow_is_unpriced() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(i128::MAX / 2, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128{v: v >= 0}>[false]))]
fn minimum_quote_is_unpriced_after_negative_checked_scale() -> Option<i128> {
    decision::rate_micros_per_concurrency_hour(i128::MAX, i128::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn idle_monthly_capacity_overflow_is_rejected() -> Option<i128> {
    decision::checked_level_product(i128::MAX, 730)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn excess_difference_overflow_is_rejected() -> Option<i128> {
    decision::checked_excess_product(i128::MAX, i128::MIN)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn excess_monthly_scaling_overflow_is_rejected() -> Option<i128> {
    decision::checked_excess_product(1, -i128::MAX / 730)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn monthly_rate_delta_overflow_is_rejected() -> Option<i128> {
    decision::checked_rate_delta(i128::MAX, 2)
}

#![allow(unused)]

#[path = "../../crates/assessment/src/waste/wlambda01/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn idle_requires_present_zero_observation() -> bool {
    decision::idle_observation_is_idle(0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_idle_observation_is_not_idle() -> bool {
    decision::idle_observation_is_idle(-1, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_idle_observation_is_not_zero() -> bool {
    decision::idle_observation_is_idle(0, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_provisioned_idle_observation_is_not_idle() -> bool {
    decision::idle_observation_is_idle(-1, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nonzero_idle_observation_is_rejected() -> bool {
    decision::idle_observation_is_idle(1, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn peak_one_below_provisioned_is_excess() -> bool {
    decision::excess_capacity_is_reducible(9, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn peak_equal_to_provisioned_is_not_excess() -> bool {
    decision::excess_capacity_is_reducible(10, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn peak_above_provisioned_is_not_excess() -> bool {
    decision::excess_capacity_is_reducible(11, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_excess_measurement_is_inadmissible() -> bool {
    decision::excess_capacity_is_reducible(-1, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_provisioned_level_is_inadmissible() -> bool {
    decision::excess_capacity_is_reducible(9, -10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn maximum_peak_below_maximum_provisioned_is_excess() -> bool {
    decision::excess_capacity_is_reducible(i128::MAX - 1, i128::MAX, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn missing_peak_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(0, 10, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn missing_provisioned_level_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(9, 0, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn both_excess_observations_missing_are_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(0, 0, false, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result}))]
fn exact_idle_monthly_quantity() -> bool {
    let result = decision::checked_level_product(1_000, 730);
    result == Some(730_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result}))]
fn exact_excess_monthly_quantity() -> bool {
    let result = decision::checked_excess_product(1_000, 100);
    result == Some(657_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result}))]
fn exact_monthly_rate_delta() -> bool {
    let result = decision::checked_rate_delta(7_300, 3_000);
    result == Some(21_900_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn threshold_includes_exact_boundary() -> bool {
    decision::delta_meets_threshold(1_000_000, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn threshold_rejects_one_below() -> bool {
    decision::delta_meets_threshold(999_999, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn idle_savings_at_exact_monthly_policy_threshold_qualify() -> bool {
    decision::delta_meets_threshold(1_000_000, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_savings_one_below_monthly_policy_threshold_do_not_qualify() -> bool {
    decision::delta_meets_threshold(999_999, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn excess_savings_at_exact_monthly_policy_threshold_qualify() -> bool {
    decision::delta_meets_threshold(1_000_000, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn excess_savings_one_below_monthly_policy_threshold_do_not_qualify() -> bool {
    decision::delta_meets_threshold(999_999, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result}))]
fn idle_provisioned_published_quote_composes_monthly_savings() -> bool {
    if !decision::idle_observation_is_idle(0, true) {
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

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn idle_provisioned_published_quote_one_below_composed_threshold_does_not_qualify() -> bool {
    if !decision::idle_observation_is_idle(0, true) {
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

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result}))]
fn excess_provisioned_published_quote_composes_monthly_savings() -> bool {
    if decision::idle_observation_is_idle(120, true)
        || !decision::excess_capacity_is_reducible(3, 10, true, true)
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

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn excess_provisioned_published_quote_one_below_composed_threshold_does_not_qualify() -> bool {
    if decision::idle_observation_is_idle(120, true)
        || !decision::excess_capacity_is_reducible(3, 10, true, true)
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

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_binary_mib_quote_converts_to_micros_per_hour() -> bool {
    decision::rate_micros_per_concurrency_hour(5_120_000, 1) == Some(1_800)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn sixteen_mib_quote_conversion_scales_memory() -> bool {
    decision::rate_micros_per_concurrency_hour(5_120_000, 16) == Some(28_800)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_decimal_quote_converts_without_rounding() -> bool {
    decision::rate_micros_per_concurrency_hour(20_480_000, 1) == Some(7_200)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn fractional_micro_quote_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(1, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn quote_one_unit_above_exact_conversion_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(20_480_001, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn zero_memory_quote_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(5_120_000, 0).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn negative_memory_quote_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(5_120_000, -1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_quote_above_previous_boundary_is_priced() -> bool {
    decision::rate_micros_per_concurrency_hour(10_240_000, 1) == Some(3_600)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn negative_quote_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(-5_120_000, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn quote_hourly_product_overflow_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(i128::MAX, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn second_hourly_product_overflow_is_unpriced() -> bool {
    decision::rate_micros_per_concurrency_hour(i128::MAX / 2, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn minimum_quote_is_unpriced_after_negative_checked_scale() -> bool {
    decision::rate_micros_per_concurrency_hour(i128::MAX, i128::MAX).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn idle_monthly_capacity_overflow_is_rejected() -> bool {
    decision::checked_level_product(i128::MAX, 730).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn excess_difference_overflow_is_rejected() -> bool {
    decision::checked_excess_product(i128::MAX, i128::MIN).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn excess_monthly_scaling_overflow_is_rejected() -> bool {
    decision::checked_excess_product(1, -i128::MAX / 730).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn monthly_rate_delta_overflow_is_rejected() -> bool {
    decision::checked_rate_delta(i128::MAX, 2).is_none()
}

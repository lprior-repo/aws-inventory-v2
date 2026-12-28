#![allow(unused)]

#[path = "../../crates/assessment/src/waste/wlambda01/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn idle_requires_present_zero_observation() -> bool {
    decision::idle_observation_is_idle(0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_invocation_is_not_idle() -> bool {
    decision::idle_observation_is_idle(1, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_idle_observation_is_not_zero() -> bool {
    decision::idle_observation_is_idle(0, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn ten_provisioned_nine_peak_is_near_miss() -> bool {
    decision::excess_capacity_is_reducible(9, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn ten_provisioned_eight_peak_is_minimum_excess() -> bool {
    decision::excess_capacity_is_reducible(8, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_peak_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(8, 10, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn peak_above_provisioned_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(11, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_peak_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(-1, 10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_provisioned_level_is_not_reducible() -> bool {
    decision::excess_capacity_is_reducible(8, -10, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn zero_provisioned_is_idle_when_zero_invocations() -> bool {
    decision::idle_observation_is_idle(0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_metered_gb_second_rate_is_preserved() -> bool {
    match decision::checked_rate_delta(3_240_000, 25_000_000) {
        Some(savings) => savings == 81_000_000_000_000,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn truncated_micros_boundaries() -> bool {
    decision::truncated_micros(81_000_000_000_000) == 8_100_000_000
        && decision::truncated_micros(9_999) == 0
        && decision::truncated_micros(10_000) == 1
        && decision::truncated_micros(-9_999) == 0
        && decision::truncated_micros(-10_000) == -1
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn zero_metered_savings_is_not_positive() -> bool {
    match decision::checked_rate_delta(0, 25_000_000) {
        Some(savings) => savings == 0,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn negative_metered_quantity_is_not_positive() -> bool {
    match decision::checked_rate_delta(-1, 25_000_000) {
        Some(savings) => savings < 0,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_gb_second_quote_is_preserved() -> bool {
    match decision::rate_scaled_per_gb_second(25_000_000) {
        Some(rate) => rate == 25_000_000,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn fractional_micro_gb_second_quote_is_priced() -> bool {
    match decision::rate_scaled_per_gb_second(1) {
        Some(rate) => rate == 1,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn negative_gb_second_quote_is_unpriced() -> bool {
    match decision::rate_scaled_per_gb_second(-1) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn checked_rate_delta_overflow_is_rejected() -> bool {
    decision::checked_rate_delta(i128::MAX, 2).is_none()
}

//! Flux obligations for the two production EBS waste policies.

#[path = "../../crates/assessment/src/waste/webs04/flux_core.rs"]
mod flux_core;

// underused io2 IOPS: exact target, adjacent threshold, and evidence gates.
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_exact_target_is_6250() -> bool {
    match flux_core::target(5000, 0) {
        Some(target) => target == 6250,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_exact_threshold_has_no_removable_capacity() -> bool {
    !flux_core::io2_has_removable_quantity(6250, 6250)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_one_above_threshold_has_one_removable_iops() -> bool {
    flux_core::io2_has_removable_quantity(6251, 6250)
        && match flux_core::checked_difference(6251, 6250) {
            Some(quantity) => quantity == 1,
            None => false,
        }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_missing_provisioned_iops_does_not_request_price() -> bool {
    flux_core::io2_price_gate(None, Some(5000), true, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_missing_utilization_does_not_request_price() -> bool {
    flux_core::io2_price_gate(Some(6251), None, true, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_incomplete_window_does_not_request_price() -> bool {
    flux_core::io2_price_gate(Some(6251), Some(5000), false, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_negative_utilization_does_not_request_price() -> bool {
    flux_core::io2_price_gate(Some(6251), Some(-1), true, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_overflowing_target_does_not_request_price() -> bool {
    flux_core::io2_price_gate(Some(i128::MAX), Some(i128::MAX), true, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_indexed_rate_is_exactly_one_usd_micro() -> bool {
    match flux_core::scaled_usd_micros(10_000) {
        Some(rate) => rate == 1,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_inexact_indexed_rate_is_rejected() -> bool {
    match flux_core::scaled_usd_micros(9_999) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_monthly_savings_use_exact_checked_product() -> bool {
    match flux_core::checked_product(4750, 1) {
        Some(savings) => savings == 4750,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_overflow_has_no_savings_amount() -> bool {
    match flux_core::checked_product(i128::MAX, 2) {
        Some(_) => false,
        None => true,
    }
}

// unmounted provisioned capacity: exact horizon, adjacent rejection, and evidence gates.
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmounted_exact_seven_day_horizon_qualifies() -> bool {
    flux_core::unmounted_capacity_qualifies(100, 7)
        && flux_core::unmounted_price_gate(Some(100), Some(7))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmounted_one_day_below_horizon_does_not_qualify() -> bool {
    flux_core::unmounted_capacity_qualifies(100, 6)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmounted_zero_capacity_does_not_qualify() -> bool {
    flux_core::unmounted_capacity_qualifies(0, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmounted_missing_interval_does_not_request_price() -> bool {
    flux_core::unmounted_price_gate(Some(100), None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmounted_missing_capacity_does_not_request_price() -> bool {
    flux_core::unmounted_price_gate(None, Some(7))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmounted_negative_interval_does_not_request_price() -> bool {
    flux_core::unmounted_price_gate(Some(100), Some(-1))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmounted_monthly_savings_use_exact_checked_product() -> bool {
    match flux_core::checked_product(100, 8) {
        Some(savings) => savings == 800,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmounted_indexed_rate_is_exactly_eight_usd_micros() -> bool {
    match flux_core::scaled_usd_micros(80_000) {
        Some(rate) => rate == 8,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmounted_overflow_has_no_savings_amount() -> bool {
    match flux_core::checked_product(i128::MAX, 2) {
        Some(_) => false,
        None => true,
    }
}

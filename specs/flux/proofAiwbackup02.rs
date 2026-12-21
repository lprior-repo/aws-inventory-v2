//! Flux contracts exercise the exact pure arithmetic kernels called by the
//! deployed backup classifier; the two backup IDs use different input rates
//! and thresholds but share the same byte-month pricing arithmetic.
#[path = "../../crates/assessment/src/waste/wbackup02/flux_core.rs"]
mod flux_core;

/// Expired point and cross-region-copy prices are computed with checked
/// integer byte-month multiplication, never wrapping arithmetic.
#[cfg_attr(flux, flux::sig(fn(bytes: i128{bytes >= 0}, rate: i128{rate >= 0}) -> bool[bytes == 0 || rate <= i128::MAX / bytes]))]
fn checked_byte_month_product_is_exact_when_representable(bytes: i128, rate: i128) -> bool {
    match flux_core::checked_product(bytes, rate) {
        Some(product) => product == bytes * rate,
        None => false,
    }
}

/// Universal signed-domain rule used by both classifier pricing paths.
#[cfg_attr(
    flux,
    flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold])
)]
fn threshold_decision(delta: i128, threshold: i128) -> bool {
    flux_core::price_at_or_above_threshold(delta, threshold)
}

/// Expired recovery points use their primary-region byte-month rate and the
/// deployed default 100-micro monthly floor.
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn expired_exact_monthly_floor_is_priced() -> bool {
    threshold_decision(100, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn expired_one_below_monthly_floor_is_not_priced() -> bool {
    threshold_decision(99, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn expired_one_above_monthly_floor_is_priced() -> bool {
    threshold_decision(101, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn expired_zero_cost_is_never_priced() -> bool {
    threshold_decision(0, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn expired_negative_cost_is_never_priced() -> bool {
    threshold_decision(-1, 100)
}

/// Redundant copies use the copy-region byte-month rate and their own deployed
/// default 100-micro monthly floor.
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redundant_exact_monthly_floor_is_priced() -> bool {
    threshold_decision(100, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn redundant_one_below_monthly_floor_is_not_priced() -> bool {
    threshold_decision(99, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redundant_one_above_monthly_floor_is_priced() -> bool {
    threshold_decision(101, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn redundant_zero_cost_is_never_priced() -> bool {
    threshold_decision(0, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn redundant_negative_cost_is_never_priced() -> bool {
    threshold_decision(-1, 100)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
fn expired_primary_rate_is_admissible(rate: i128) -> bool {
    flux_core::nonnegative_rate(rate)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
fn redundant_copy_rate_is_admissible(rate: i128) -> bool {
    flux_core::nonnegative_rate(rate)
}

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn truncated_micros_spec(raw: int) -> int {
        if raw >= 0int {
            raw / 10_000int
        } else {
            0int - ((0int - (raw + 1int)) / 10_000int)
                - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
        }
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled_rate: i128{scaled_rate >= 0}, basis_multiplier: i128{basis_multiplier >= 0 && (basis_multiplier == 0 || scaled_rate <= i128::MAX / basis_multiplier)}) -> Option<i128[scaled_rate * basis_multiplier]>[scaled_rate * basis_multiplier <= i128::MAX]))]
pub fn per_instance_rate_scaled(scaled_rate: i128, basis_multiplier: i128) -> Option<i128> {
    super::core::checked_product(scaled_rate, basis_multiplier)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 10_000 } else { 0 - ((0 - (raw + 1)) / 10_000) - if ((0 - (raw + 1)) % 10_000 == 9_999) { 1 } else { 0 } }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
#[allow(clippy::arithmetic_side_effects)]
pub(crate) fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 10_000;
        let round_up = if magnitude_minus_one % 10_000 == 9_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 10_000
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(hours: i128{hours >= 0}) -> Option<i128{v: v == hours * 10_000_000_000}>[hours * 10_000_000_000 <= i128::MAX]))]
fn scaled_hours(hours: i128) -> Option<i128> {
    hours.checked_mul(10_000_000_000)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(lookback_hours: i128{lookback_hours >= 0 && lookback_hours <= i128::MAX / 10_000_000_000}, basis_multiplier: i128{basis_multiplier >= 0 && (lookback_hours == 0 || basis_multiplier <= i128::MAX / (lookback_hours * 10_000_000_000))}) -> Option<i128[lookback_hours * 10_000_000_000 * basis_multiplier]>))]
pub fn quote_usage_hours_scaled(lookback_hours: i128, basis_multiplier: i128) -> Option<i128> {
    let scaled_window = scaled_hours(lookback_hours)?;
    super::core::checked_product(scaled_window, basis_multiplier)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate_scaled: i128{rate_scaled >= 0}, usage_hours_scaled: i128{usage_hours_scaled >= 0 && (usage_hours_scaled == 0 || rate_scaled <= i128::MAX / usage_hours_scaled)}, amount_scaled: i128{amount_scaled >= 0}) -> bool{v: v == (rate_scaled * usage_hours_scaled % 10_000_000_000 == 0 && rate_scaled * usage_hours_scaled / 10_000_000_000 == amount_scaled)}))]
pub fn quote_amount_matches(
    rate_scaled: i128,
    usage_hours_scaled: i128,
    amount_scaled: i128,
) -> bool {
    match super::core::checked_product(rate_scaled, usage_hours_scaled) {
        Some(value) => value % 10_000_000_000 == 0 && value / 10_000_000_000 == amount_scaled,
        None => false,
    }
}

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Encoded production pair: Bedrock check/kind are (1, 1), notebook
/// check/kind are (2, 2), and every other kind is 0. A priced outcome is
/// admissible only with bound identity, no retention guard, a positive known
/// committed USD-micro amount, explicit zero usage, a positive lookback, and
/// the inclusive threshold.
#[cfg_attr(flux, flux::sig(fn(
    check: u8,
    kind: u8,
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool[
    ((check == 1 && kind == 1) || (check == 2 && kind == 2))
        && identity_present && !retention_guard && spend_known && spend > 0
        && usage_known && usage == 0 && hours_known && hours > 0 && spend >= threshold
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (((check == 1 && kind == 1) || (check == 2 && kind == 2))
        && identity_present && !retention_guard && spend_known && spend > 0
        && usage_known && usage == 0 && hours_known && hours > 0 && spend >= threshold),
))]
pub(crate) fn eligible_for_savings(
    check: u8,
    kind: u8,
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool {
    (check == 1 && kind == 1 || check == 2 && kind == 2)
        && identity_present
        && !retention_guard
        && spend_known
        && spend > 0
        && usage_known
        && usage == 0
        && hours_known
        && hours > 0
        && spend >= threshold
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() as int == left as int * right as int,
    result.is_some() == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left * right}[
    i128::MIN <= left * right && left * right <= i128::MAX
]))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

/// Convert the billing amount's 10^-10 USD units into USD micros exactly.
#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> i128[v == scaled_amount / 10000]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == scaled_amount as int / 10000,
))]
pub(crate) fn monthly_spend_usd_micros(scaled_amount: i128) -> i128 {
    scaled_amount / 10_000
}

/// Compute a rate in USD micros per usage unit only when it is exactly
/// representable and the numerator multiplication does not overflow.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    scaled_amount: i128,
    scaled_usage: i128,
) -> Option<i128{v: v > 0 && v * scaled_usage == scaled_amount * 1000000}[
    scaled_amount > 0 && scaled_usage > 0
        && scaled_amount <= i128::MAX / 1000000
        && i128::MIN <= scaled_amount * 1000000
        && scaled_amount * 1000000 <= i128::MAX
        && (scaled_amount * 1000000) % scaled_usage == 0
        && (scaled_amount * 1000000) / scaled_usage > 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() as int * scaled_usage as int
        == scaled_amount as int * 1000000,
    result.is_some() ==> result.unwrap() > 0,
))]
pub(crate) fn usage_rate_usd_micros(scaled_amount: i128, scaled_usage: i128) -> Option<i128> {
    if scaled_amount <= 0 || scaled_usage <= 0 || scaled_amount > i128::MAX / 1_000_000 {
        return None;
    }
    let numerator = checked_product(scaled_amount, 1_000_000)?;
    if numerator % scaled_usage != 0 {
        return None;
    }
    let rate = numerator / scaled_usage;
    if rate <= 0 {
        return None;
    }
    Some(rate)
}

#[cfg_attr(flux, flux::sig(fn(check: u8, kind: u8) -> bool[(check == 1 && kind == 1) || (check == 2 && kind == 2)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((check == 1 && kind == 1) || (check == 2 && kind == 2)),
))]
pub(crate) fn kind_eligible(check: u8, kind: u8) -> bool {
    (check == 1 && kind == 1) || (check == 2 && kind == 2)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (delta > 0 && delta >= threshold),
))]
pub(crate) fn threshold_eligible(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

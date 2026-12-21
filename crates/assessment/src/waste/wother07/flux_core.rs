#[cfg(inventory_verus)]
use vstd::prelude::verus_spec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 14i128,))]
#[cfg_attr(flux, flux::sig(fn() -> i128[14]))]
pub(crate) const fn memorydb_required_lookback_days() -> i128 {
    14
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 7i128,))]
#[cfg_attr(flux, flux::sig(fn() -> i128[7]))]
pub(crate) const fn route53_required_lookback_days() -> i128 {
    7
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 100i128,))]
#[cfg_attr(flux, flux::sig(fn() -> i128[100]))]
pub(crate) const fn memorydb_savings_threshold_cents() -> i128 {
    100
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 50i128,))]
#[cfg_attr(flux, flux::sig(fn() -> i128[50]))]
pub(crate) const fn route53_savings_threshold_cents() -> i128 {
    50
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 0i128,))]
#[cfg_attr(flux, flux::sig(fn() -> i128[0]))]
pub(crate) const fn memorydb_max_idle_signal() -> i128 {
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 0i128,))]
#[cfg_attr(flux, flux::sig(fn() -> i128[0]))]
pub(crate) const fn route53_max_idle_signal() -> i128 {
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days < 0),))]
#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool[days < 0]))]
pub(crate) const fn observation_window_is_invalid(days: i128) -> bool {
    days < 0
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (required_days <= 0),))]
#[cfg_attr(flux, flux::sig(fn(required_days: i128) -> bool[required_days <= 0]))]
pub(crate) const fn observation_requirement_is_invalid(required_days: i128) -> bool {
    required_days <= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days >= required_days),))]
#[cfg_attr(flux, flux::sig(fn(days: i128{days >= 0}, required_days: i128{required_days > 0}) -> bool[days >= required_days]))]
pub(crate) const fn observation_window_is_sufficient(days: i128, required_days: i128) -> bool {
    !observation_window_is_short(days, required_days)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days < required_days),))]
#[cfg_attr(flux, flux::sig(fn(days: i128{days >= 0}, required_days: i128{required_days > 0}) -> bool[days < required_days]))]
pub(crate) const fn observation_window_is_short(days: i128, required_days: i128) -> bool {
    days < required_days
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (signal < 0),))]
#[cfg_attr(flux, flux::sig(fn(signal: i128) -> bool[signal < 0]))]
pub(crate) const fn signal_is_negative(signal: i128) -> bool {
    signal < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (signal > max_signal),))]
#[cfg_attr(flux, flux::sig(fn(signal: i128, max_signal: i128{max_signal >= 0}) -> bool[signal > max_signal]))]
pub(crate) const fn signal_exceeds_max(signal: i128, max_signal: i128) -> bool {
    signal > max_signal
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cost > 0 && cost >= threshold),))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
pub(crate) const fn cost_meets_price_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
macro_rules! flux_core_items {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! flux_core_items {
    ($($item:item)*) => { $($item)* };
}

flux_core_items! {
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(capacity_present: bool, capacity: i128, needed_present: bool, needed: i128, price_present: bool, monthly_cost_per_unit: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn proxy_candidate_savings(
    capacity_present: bool,
    capacity: i128,
    needed_present: bool,
    needed: i128,
    price_present: bool,
    monthly_cost_per_unit: i128,
) -> Option<i128> {
        if !capacity_present || !needed_present || !price_present {
        return None;
    }
    if !proxy_evidence_quantities_valid(capacity, needed)
        || !admissible_monthly_cost(true, monthly_cost_per_unit)
    {
        return None;
    }
    capacity
        .checked_sub(needed)
        .and_then(|excess| excess.checked_mul(monthly_cost_per_unit))
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> bool{v: v == (scaled >= 0 && scaled % 10000 == 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn exact_usd_micros_scale(scaled: i128) -> bool {
    scaled >= 0 && scaled % 10_000 == 0
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn scaled_usd_to_micros(scaled: i128) -> Option<i128> {
    if !exact_usd_micros_scale(scaled) {
        return None;
    }
    Some(scaled / 10_000)
}

#[cfg_attr(flux, flux::sig(fn(present: bool, hours: i128) -> bool{v: v == (present && hours >= 720)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (present && hours >= 720)))]
pub(crate) fn sufficient_lookback(present: bool, hours: i128) -> bool {
    present && hours >= 720
}

#[cfg_attr(flux, flux::sig(fn(present: bool, cost: i128) -> bool{v: v == (present && cost >= 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (present && cost >= 0)))]
pub(crate) fn admissible_monthly_cost(present: bool, cost: i128) -> bool {
    present && cost >= 0
}

#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool{v: v == (value >= 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value >= 0)))]
pub(crate) fn nonnegative_quantity(value: i128) -> bool {
    value >= 0
}

#[cfg_attr(flux, flux::sig(fn(capacity: i128, needed: i128) -> bool[needed <= capacity]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (needed <= capacity)))]
pub(crate) fn proxy_capacity_covers_need(capacity: i128, needed: i128) -> bool {
    needed <= capacity
}

#[cfg_attr(flux, flux::sig(fn(capacity: i128, needed: i128) -> bool{v: v == (capacity >= 0 && needed >= 0 && needed <= capacity)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (capacity >= 0 && needed >= 0 && needed <= capacity)))]
pub(crate) fn proxy_evidence_quantities_valid(capacity: i128, needed: i128) -> bool {
    nonnegative_quantity(capacity)
        && nonnegative_quantity(needed)
        && proxy_capacity_covers_need(capacity, needed)
}

#[cfg_attr(flux, flux::sig(fn(connections: i128) -> bool{v: v == (connections == 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (connections == 0)))]
pub(crate) fn no_observed_activity(connections: i128) -> bool {
    connections == 0
}

#[cfg_attr(flux, flux::sig(fn(is_aurora: bool, connection_present: bool, connections: i128, lookback_present: bool, lookback_hours: i128) -> bool{v: v == (is_aurora && connection_present && connections == 0 && lookback_present && lookback_hours >= 720)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (is_aurora && connection_present && connections == 0 && lookback_present && lookback_hours >= 720)))]
pub(crate) fn idle_aurora_candidate(
    is_aurora: bool,
    connection_present: bool,
    connections: i128,
    lookback_present: bool,
    lookback_hours: i128,
) -> bool {
    is_aurora && connection_present && connections == 0 && lookback_present && lookback_hours >= 720
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool{v: v == (delta > 0 && delta >= threshold)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (delta > 0 && delta >= threshold)))]
pub(crate) fn meets_monthly_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
}

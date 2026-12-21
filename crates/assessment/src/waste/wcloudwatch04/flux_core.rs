#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! cloudwatch_core {
    ($($item:item)*) => { $($item)* };
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) fn age_input_is_admissible(observed: bool, days: i128, lookback: i128) -> (result: bool)
        ensures result == (observed && days >= 0 && lookback > 0)
    {
        observed && days >= 0 && lookback > 0
    }

    pub(crate) fn record_quantity_is_admissible(records_known: bool, records: i128) -> (result: bool)
        ensures result == (records_known && records >= 0)
    {
        records_known && records >= 0
    }

    pub(crate) fn admissible_observation_days(days: i128) -> (result: bool)
        ensures result == (days >= 0)
    {
        days >= 0
    }

    pub(crate) fn admissible_lookback(lookback: i128) -> (result: bool)
        ensures result == (lookback > 0)
    {
        lookback > 0
    }

    pub(crate) fn policy_threshold_is_admissible(threshold: i128) -> (result: bool)
        ensures result == (threshold > 0)
    {
        threshold > 0
    }

    pub(crate) fn offer_amount_is_admissible(scaled_amount: i128) -> (result: bool)
        ensures result == (scaled_amount >= 0 && scaled_amount % 10 == 0)
    {
        scaled_amount >= 0 && scaled_amount % 10 == 0
    }

    pub(crate) fn monthly_rate_from_offer_amount(scaled_amount: i128) -> (result: i128)
        ensures scaled_amount >= 0 ==> result == scaled_amount / 10
    {
        scaled_amount / 10
    }

    pub(crate) fn dashboard_is_dormant(days: i128, lookback: i128) -> (result: bool)
        ensures result == (days > lookback)
    {
        days > lookback
    }

    pub(crate) fn stream_is_dormant(days: i128, lookback: i128) -> (result: bool)
        ensures result == (days > lookback)
    {
        days > lookback
    }

    pub(crate) fn monthly_record_units(records: i128) -> (result: i128)
        ensures result as int == records as int / 1000 + if records as int % 1000 > 0 { 1int } else { 0int }
    {
        if records % 1000 > 0 { records / 1000 + 1 } else { records / 1000 }
    }

    pub(crate) fn stream_threshold_met(cost: i128, threshold: i128) -> (result: bool)
        ensures result == (cost > 0 && cost >= threshold)
    {
        cost > 0 && cost >= threshold
    }
}

#[cfg(not(inventory_verus))]
cloudwatch_core! {

#[cfg_attr(flux, flux::sig(fn(observed: bool, days: i128, lookback: i128) -> bool[observed && days >= 0 && lookback > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn age_input_is_admissible(observed: bool, days: i128, lookback: i128) -> bool {
    observed && days >= 0 && lookback > 0
}

#[cfg_attr(flux, flux::sig(fn(records_known: bool, records: i128) -> bool[records_known && records >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn record_quantity_is_admissible(records_known: bool, records: i128) -> bool {
    records_known && records >= 0
}

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool[days >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days >= 0)))]
pub(crate) fn admissible_observation_days(days: i128) -> bool {
    days >= 0
}

#[cfg_attr(flux, flux::sig(fn(lookback: i128) -> bool[lookback > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (lookback > 0)))]
pub(crate) fn admissible_lookback(lookback: i128) -> bool {
    lookback > 0
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> bool[threshold > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (threshold > 0)))]
pub(crate) fn policy_threshold_is_admissible(threshold: i128) -> bool {
    threshold > 0
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> bool[scaled_amount >= 0 && scaled_amount % 10 == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scaled_amount >= 0 && scaled_amount % 10 == 0)))]
pub(crate) fn offer_amount_is_admissible(scaled_amount: i128) -> bool {
    scaled_amount >= 0 && scaled_amount % 10 == 0
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128{scaled_amount >= 0 && scaled_amount % 10 == 0}) -> i128[scaled_amount / 10]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scaled_amount / 10))]
pub(crate) fn monthly_rate_from_offer_amount(scaled_amount: i128) -> i128 {
    scaled_amount / 10
}
#[cfg_attr(flux, flux::sig(fn(days: i128, lookback: i128) -> bool[days > lookback]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days > lookback)))]
pub(crate) fn dashboard_is_dormant(days: i128, lookback: i128) -> bool {
    days > lookback
}

#[cfg_attr(flux, flux::sig(fn(days: i128, lookback: i128) -> bool[days > lookback]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days > lookback)))]
pub(crate) fn stream_is_dormant(days: i128, lookback: i128) -> bool {
    days > lookback
}

#[cfg_attr(flux, flux::sig(fn(records: i128{records >= 0}) -> i128[records / 1000 + if records % 1000 > 0 { 1 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == records / 1000 + if records % 1000 > 0 { 1 } else { 0 }))]
pub(crate) fn monthly_record_units(records: i128) -> i128 {
    if records % 1000 > 0 {
        records / 1000 + 1
    } else {
        records / 1000
    }
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cost > 0 && cost >= threshold)))]
pub(crate) fn stream_threshold_met(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}
}

//! Small pure arithmetic and boundary kernels shared by production and Flux proofs.

#[cfg_attr(flux, flux::sig(fn(observed: bool, days: i128, lookback: i128) -> bool[observed && days >= 0 && lookback > 0]))]
pub(crate) fn age_input_is_admissible(observed: bool, days: i128, lookback: i128) -> bool {
    observed && days >= 0 && lookback > 0
}

#[cfg_attr(flux, flux::sig(fn(observed: bool, days: i128, lookback: i128) -> bool[!observed || days < 0 || lookback <= 0]))]
pub(crate) fn age_input_requires_not_assessed(observed: bool, days: i128, lookback: i128) -> bool {
    !age_input_is_admissible(observed, days, lookback)
}

#[cfg_attr(flux, flux::sig(fn(records_known: bool, records: i128) -> bool[records_known && records >= 0]))]
pub(crate) fn record_quantity_is_admissible(records_known: bool, records: i128) -> bool {
    records_known && records >= 0
}

#[cfg_attr(flux, flux::sig(fn(records_known: bool, records: i128) -> bool[!records_known || records < 0]))]
pub(crate) fn record_quantity_requires_not_assessed(records_known: bool, records: i128) -> bool {
    !record_quantity_is_admissible(records_known, records)
}
#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool[days >= 0]))]
pub(crate) fn admissible_observation_days(days: i128) -> bool {
    days >= 0
}

#[cfg_attr(flux, flux::sig(fn(lookback: i128) -> bool[lookback > 0]))]
pub(crate) fn admissible_lookback(lookback: i128) -> bool {
    lookback > 0
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> bool[threshold > 0]))]
pub(crate) fn admissible_threshold(threshold: i128) -> bool {
    threshold > 0
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> bool[threshold > 0]))]
pub(crate) fn policy_threshold_is_admissible(threshold: i128) -> bool {
    threshold > 0
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> bool[scaled_amount >= 0 && scaled_amount % 10 == 0]))]
pub(crate) fn offer_amount_is_admissible(scaled_amount: i128) -> bool {
    scaled_amount >= 0 && scaled_amount % 10 == 0
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128{scaled_amount >= 0 && scaled_amount % 10 == 0}) -> i128[scaled_amount / 10]))]
pub(crate) fn monthly_rate_from_offer_amount(scaled_amount: i128) -> i128 {
    scaled_amount / 10
}
#[cfg_attr(flux, flux::sig(fn(days: i128, lookback: i128) -> bool[days > lookback]))]
pub(crate) fn dashboard_is_dormant(days: i128, lookback: i128) -> bool {
    days > lookback
}

#[cfg_attr(flux, flux::sig(fn(days: i128, lookback: i128) -> bool[days > lookback]))]
pub(crate) fn stream_is_dormant(days: i128, lookback: i128) -> bool {
    days > lookback
}

#[cfg_attr(flux, flux::sig(fn(records: i128{records >= 0}) -> i128[records / 1000 + if records % 1000 > 0 { 1 } else { 0 }]))]
pub(crate) fn monthly_record_units(records: i128) -> i128 {
    records / 1000 + i128::from(records % 1000 > 0)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
pub(crate) fn stream_threshold_met(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

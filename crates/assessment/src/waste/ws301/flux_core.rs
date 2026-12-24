#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

pub const BYTES_PER_GIB: i128 = 1_073_741_824;

#[cfg_attr(flux, flux::sig(fn(bytes: i128{bytes >= 0}) -> i128{v: v == bytes / 1073741824 && v >= 0 && bytes - v * 1073741824 < 1073741824}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bytes >= 0,
    ensures result as int == bytes as int / 1073741824,
))]
pub fn size_gib(bytes: i128) -> i128 {
    bytes / 1_073_741_824
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(gib: i128{gib >= 0}, rate: i128{rate >= 0}) -> Option<i128[gib * rate]>[rate == 0 || gib <= i128::MAX / rate])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    gib >= 0,
    rate >= 0,
    ensures result.is_some() == (i128::MIN as int <= gib as int * rate as int
        && gib as int * rate as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == gib as int * rate as int,
))]
fn checked_monthly_product(gib: i128, rate: i128) -> Option<i128> {
    gib.checked_mul(rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(bytes: i128{bytes >= 0}, rate: i128{rate >= 0}) -> Option<i128[(bytes / 1073741824) * rate]>[rate == 0 || bytes / 1073741824 <= i128::MAX / rate])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bytes >= 0,
    rate >= 0,
    ensures result.is_some() == (i128::MIN as int <= (bytes as int / 1073741824) * rate as int
        && (bytes as int / 1073741824) * rate as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == (bytes as int / 1073741824) * rate as int,
))]
pub fn monthly_delta(bytes: i128, rate: i128) -> Option<i128> {
    let gib = size_gib(bytes);
    checked_monthly_product(gib, rate)
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn abandoned_gate_spec(
    bytes: i128,
    storage: i128,
    age_present: bool,
    age: i128,
    lookback: i128,
    rate_present: bool,
    rate: i128,
) -> u8 {
    if bytes < 0 || (age_present && age < 0) { 1 }
    else if bytes == 0 { 2 }
    else if storage == 0 { 3 }
    else if storage == 1 { 4 }
    else if rate < 0 { 5 }
    else if !age_present { 6 }
    else if age < lookback { 7 }
    else if !rate_present { 8 }
    else { 0 }
}
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
pub fn threshold_met(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

#[cfg_attr(flux, flux::sig(fn(bytes: i128, storage: i128{0 <= storage && storage <= 2}, age_present: bool, age: i128, lookback: i128, rate_present: bool, rate: i128) -> u8{v: ((bytes < 0 || (age_present && age < 0)) && v == 1) || (bytes >= 0 && !(age_present && age < 0) && bytes == 0 && v == 2) || (bytes > 0 && !(age_present && age < 0) && storage == 0 && v == 3) || (bytes > 0 && !(age_present && age < 0) && storage == 1 && v == 4) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate < 0 && v == 5) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && !age_present && v == 6) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && age_present && age < lookback && v == 7) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && age_present && age >= lookback && !rate_present && v == 8) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && age_present && age >= lookback && rate_present && v == 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == abandoned_gate_spec(bytes, storage, age_present, age, lookback, rate_present, rate),
))]
pub fn abandoned_gate(
    bytes: i128,
    storage: i128,
    age_present: bool,
    age: i128,
    lookback: i128,
    rate_present: bool,
    rate: i128,
) -> u8 {
    if bytes < 0 || (age_present && age < 0) {
        1
    } else if bytes == 0 {
        2
    } else if storage == 0 {
        3
    } else if storage == 1 {
        4
    } else if rate < 0 {
        5
    } else if !age_present {
        6
    } else if age < lookback {
        7
    } else if !rate_present {
        8
    } else {
        0
    }
}

// Observation codes: 0 lifecycle unknown, 1 abort rule present, 2 absent with upload-age
// evidence missing, 3 absent with no incomplete upload, 4 absent with the oldest incomplete
// upload at most 7 days old, 5 absent with an incomplete upload older than 7 days, 6 invalid
// quantity. Outputs: 0 not eligible, 1 missing policy evidence, 2 policy gap, 3 missing age
// evidence, 4 invalid quantity.
#[cfg_attr(flux, flux::sig(fn(observation: i128{0 <= observation && observation <= 6}) -> u8{v: (observation == 0 && v == 1) || (observation == 1 && v == 0) || (observation == 2 && v == 3) || (observation == 3 && v == 0) || (observation == 4 && v == 0) || (observation == 5 && v == 2) || (observation == 6 && v == 4)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if observation == 0 { 1u8 } else if observation == 1 { 0u8 } else if observation == 2 { 3u8 } else if observation == 3 { 0u8 } else if observation == 4 { 0u8 } else if observation == 5 { 2u8 } else { 4u8 }))]
pub fn policy_gap_outcome(observation: i128) -> u8 {
    match observation {
        0 => 1,
        1 => 0,
        2 => 3,
        3 => 0,
        4 => 0,
        5 => 2,
        _ => 4,
    }
}

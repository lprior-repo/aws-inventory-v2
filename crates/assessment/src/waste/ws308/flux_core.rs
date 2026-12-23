#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

/// Epoch-day subtraction is exact because both inputs are u64 and the caller
/// establishes created <= deleted before invoking this helper.
#[cfg(flux)]
#[cfg_attr(
    flux,
    flux::sig(fn(created: u64, deleted: u64{deleted >= created}) -> u64{v: v == deleted - created})
)]
pub fn age_days(created: u64, deleted: u64) -> u64 {
    deleted - created
}

#[cfg(not(flux))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == deleted.saturating_sub(created))
)]
pub fn age_days(created: u64, deleted: u64) -> u64 {
    deleted.saturating_sub(created)
}

#[cfg_attr(
    flux,
    flux::sig(fn(age: u64, minimum: u64) -> bool{v: v == (age < minimum)})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == (age < minimum))
)]
pub fn before_minimum_age(age: u64, minimum: u64) -> bool {
    age < minimum
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(charge_minor: i128) -> Option<u64{v: v == charge_minor * 10000}>[
    0 <= charge_minor && charge_minor <= 1844674407370955
]))]
pub fn charge_usd_micros(charge_minor: i128) -> Option<u64> {
    if charge_minor < 0 || charge_minor > 1_844_674_407_370_955 {
        return None;
    }
    let micros = (charge_minor as u64) * 10_000;
    Some(micros)
}

#[cfg(not(flux))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => requires charge_minor >= 0, ensures
        result.is_some() == (charge_minor as int <= 1844674407370955),
        result.is_some() ==> result->Some_0 as int == charge_minor as int * 10000,
    )
)]
pub fn charge_usd_micros(charge_minor: i128) -> Option<u64> {
    if !(0..=1_844_674_407_370_955).contains(&charge_minor) {
        return None;
    }
    let charge_minor = u64::try_from(charge_minor).ok()?;
    let micros = charge_minor.checked_mul(10_000)?;
    Some(micros)
}

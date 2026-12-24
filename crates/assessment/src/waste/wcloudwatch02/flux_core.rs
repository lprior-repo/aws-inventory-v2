#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const DEBUG_RETENTION_THRESHOLD_DAYS: i128 = 30;
#[cfg_attr(inventory_verus, verus_verify)]
pub const DUPLICATE_MIN_DESTINATIONS: usize = 2;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (age_days >= 0),))]
#[cfg_attr(flux, flux::sig(fn(age_days: i128) -> bool[age_days >= 0]))]
pub fn debug_age_is_admissible(age_days: i128) -> bool {
    age_days >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (age_days > DEBUG_RETENTION_THRESHOLD_DAYS),))]
#[cfg_attr(flux, flux::sig(fn(age_days: i128) -> bool[age_days > DEBUG_RETENTION_THRESHOLD_DAYS]))]
pub fn debug_age_exceeds_threshold(age_days: i128) -> bool {
    age_days > DEBUG_RETENTION_THRESHOLD_DAYS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (period_day >= 0),))]
#[cfg_attr(flux, flux::sig(fn(period_day: i128) -> bool[period_day >= 0]))]
pub fn duplicate_period_is_admissible(period_day: i128) -> bool {
    period_day >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count >= DUPLICATE_MIN_DESTINATIONS),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count >= DUPLICATE_MIN_DESTINATIONS]))]
pub fn duplicate_destination_threshold_met(count: usize) -> bool {
    count >= DUPLICATE_MIN_DESTINATIONS
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(quantity: i128, rate: i128) -> bool {
        i128::MIN as int <= quantity as int * rate as int
            && quantity as int * rate as int <= i128::MAX as int
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> Option<i128[quantity * rate]>[
    i128::MIN <= quantity * rate && quantity * rate <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_mul_fits(quantity, rate),
    result.is_some() ==> result->Some_0 as int == quantity as int * rate as int,
))]
pub fn checked_monthly_savings(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

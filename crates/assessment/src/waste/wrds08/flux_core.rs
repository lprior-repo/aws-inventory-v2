#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value >= minimum)))]
#[cfg_attr(flux, flux::sig(fn(value: i128, minimum: i128) -> bool[value >= minimum]))]
pub(crate) fn threshold_met(value: i128, minimum: i128) -> bool {
    value >= minimum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (started_at <= ended_at && complete)))]
#[cfg_attr(flux, flux::sig(fn(started_at: i64, ended_at: i64, complete: bool) -> bool[started_at <= ended_at && complete]))]
pub(crate) fn observation_interval_valid(started_at: i64, ended_at: i64, complete: bool) -> bool {
    started_at <= ended_at && complete
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128, rate: i128) -> Option<i128{v: v == quantity * rate}>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= quantity as int * rate as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == quantity as int * rate as int,
))]
pub(crate) fn checked_product(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scaled_usd > 0 && scaled_usd % 10000 == 0)))]
#[cfg_attr(flux, flux::sig(fn(scaled_usd: i128) -> bool[scaled_usd > 0 && scaled_usd % 10000 == 0]))]
pub(crate) fn scaled_usd_is_exact(scaled_usd: i128) -> bool {
    scaled_usd > 0 && scaled_usd % 10000 == 0
}

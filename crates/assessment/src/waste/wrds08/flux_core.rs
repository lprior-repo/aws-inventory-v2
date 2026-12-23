#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (started_at <= ended_at && complete)))]
#[cfg_attr(flux, flux::sig(fn(started_at: i64, ended_at: i64, complete: bool) -> bool[started_at <= ended_at && complete]))]
pub(crate) fn observation_interval_valid(started_at: i64, ended_at: i64, complete: bool) -> bool {
    started_at <= ended_at && complete
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128, rate: i128) -> Option<i128{v: v == ((quantity * rate) / 1_000_000_000) * 1_073_741_824 + (((quantity * rate) % 1_000_000_000) * 1_073_741_824 + 999_999_999) / 1_000_000_000}>[quantity > 0 && rate > 0 && quantity * rate <= i128::MAX && ((quantity * rate) / 1_000_000_000) * 1_073_741_824 + (((quantity * rate) % 1_000_000_000) * 1_073_741_824 + 999_999_999) / 1_000_000_000 <= i128::MAX])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (quantity > 0 && rate > 0
        && quantity as int * rate as int <= i128::MAX as int
        && (quantity as int * rate as int * 1_073_741_824 + 999_999_999) / 1_000_000_000 <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == (quantity as int * rate as int * 1_073_741_824 + 999_999_999) / 1_000_000_000,
))]
pub(crate) fn checked_gib_month_cost(quantity: i128, rate: i128) -> Option<i128> {
    if quantity <= 0 || rate <= 0 {
        return None;
    }
    let product = quantity.checked_mul(rate)?;
    let whole = (product / 1_000_000_000).checked_mul(1_073_741_824)?;
    let remainder = (product % 1_000_000_000).checked_mul(1_073_741_824)?;
    let fractional = remainder
        .checked_add(999_999_999)?
        .checked_div(1_000_000_000)?;
    whole.checked_add(fractional)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scaled_usd > 0 && scaled_usd % 10000 == 0)))]
#[cfg_attr(flux, flux::sig(fn(scaled_usd: i128) -> bool[scaled_usd > 0 && scaled_usd % 10000 == 0]))]
pub(crate) fn scaled_usd_is_exact(scaled_usd: i128) -> bool {
    scaled_usd > 0 && scaled_usd % 10000 == 0
}

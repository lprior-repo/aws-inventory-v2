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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scaled_usd > 0 && scaled_usd % 10000 == 0)))]
#[cfg_attr(flux, flux::sig(fn(scaled_usd: i128) -> bool[scaled_usd > 0 && scaled_usd % 10000 == 0]))]
pub(crate) fn scaled_usd_is_exact(scaled_usd: i128) -> bool {
    scaled_usd > 0 && scaled_usd % 10000 == 0
}

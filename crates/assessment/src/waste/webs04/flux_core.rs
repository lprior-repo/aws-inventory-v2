#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128, p95: i128) -> bool[provisioned >= 4_000 && p95 <= 1_000])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == (provisioned >= 4_000 && p95 <= 1_000))
)]
pub(crate) fn io2_qualifies(provisioned: i128, p95: i128) -> bool {
    provisioned >= 4_000 && p95 <= 1_000
}

#[cfg_attr(flux, flux::sig(fn(gib: i128, days: i128) -> bool[gib > 0 && days >= 30]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (gib > 0 && days >= 30)))]
pub(crate) fn unmounted_qualifies(gib: i128, days: i128) -> bool {
    gib > 0 && days >= 30
}

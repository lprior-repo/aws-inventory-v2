#[cfg(inventory_verus)]
use vstd::prelude::verus_spec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (expiry <= cutoff),))]
#[cfg_attr(
    flux,
    flux::sig(fn(expiry: i128[@expiry], cutoff: i128[@cutoff]) -> bool[expiry <= cutoff])
)]
pub(crate) const fn expiry_passed(expiry: i128, cutoff: i128) -> bool {
    expiry <= cutoff
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !protected,))]
#[cfg_attr(flux, flux::sig(fn(protected: bool[@is_protected]) -> bool[!is_protected]))]
pub(crate) const fn cleanup_is_allowed(protected: bool) -> bool {
    !protected
}

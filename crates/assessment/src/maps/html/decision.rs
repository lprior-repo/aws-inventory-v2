#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(requested: usize, maximum: usize) -> usize[if requested < maximum { requested } else { maximum }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(bounded => ensures bounded == if requested < maximum { requested } else { maximum })
)]
pub(crate) const fn bounded_limit(requested: usize, maximum: usize) -> usize {
    if requested < maximum {
        requested
    } else {
        maximum
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(value: usize, limit: usize) -> bool[value <= limit])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (value <= limit))
)]
pub(crate) const fn within_limit(value: usize, limit: usize) -> bool {
    value <= limit
}

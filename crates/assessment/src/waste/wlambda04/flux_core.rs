#[cfg(inventory_verus)]
use super::{verus_spec, verus_verify};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(cost: i128) -> bool[cost > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cost > 0),
))]
pub(super) fn savings_positive(cost: i128) -> bool {
    cost > 0
}

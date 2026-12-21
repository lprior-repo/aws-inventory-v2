#[cfg(inventory_verus)]
use super::{verus_spec, verus_verify};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cost > 0 && cost >= threshold),
))]
pub(super) fn threshold_met(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

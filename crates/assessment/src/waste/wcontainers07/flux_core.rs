#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == (instances == 0 && services == 0 && days >= 30),)
)]
#[cfg_attr(
    flux,
    flux::sig(fn(instances: i128, services: i128, days: i128) -> bool[instances == 0 && services == 0 && days >= 30])
)]
pub fn provider_is_unused(instances: i128, services: i128, days: i128) -> bool {
    instances == 0 && services == 0 && days >= 30
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == (bytes > 0 && !referenced),)
)]
#[cfg_attr(
    flux,
    flux::sig(fn(bytes: i128, referenced: bool) -> bool[bytes > 0 && !referenced])
)]
pub fn ecr_layer_unreferenced(bytes: i128, referenced: bool) -> bool {
    bytes > 0 && !referenced
}

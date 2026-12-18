#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(spent: u64, next: u64, limit: u64) -> bool[
    spent <= limit && next <= limit && spent + next <= limit
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (spent as int + next as int <= limit as int),
))]
pub fn cost_admitted(spent: u64, next: u64, limit: u64) -> bool {
    match spent.checked_add(next) {
        Some(total) => total <= limit,
        None => false,
    }
}

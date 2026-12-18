#[path = "kinds.rs"]
mod kinds;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(store => ensures
    store == kinds::is_data_store_kind_spec(kind),
))]
pub(crate) fn is_data_store_kind(kind: &str) -> bool {
    kinds::is_data_store_kind(kind)
}


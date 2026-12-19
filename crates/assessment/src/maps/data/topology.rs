#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(coverage_complete: bool, uncertain: bool) -> bool[coverage_complete && !uncertain]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(isolated => ensures
    isolated == (coverage_complete && !uncertain),
))]
pub(crate) fn isolated_topology_admitted(coverage_complete: bool, uncertain: bool) -> bool {
    coverage_complete && !uncertain
}


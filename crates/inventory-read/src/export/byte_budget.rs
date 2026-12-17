#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(flux)]
extern crate flux_core;

#[inline]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(used: usize, incoming: usize, limit: usize) -> bool[
        flux_core::num::clamp(used + incoming, 0, usize::MAX) <= limit
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures
    fits == (limit == usize::MAX || used as int + incoming as int <= limit as int),
))]
pub(crate) fn chunk_fits(used: usize, incoming: usize, limit: usize) -> bool {
    used.saturating_add(incoming) <= limit
}

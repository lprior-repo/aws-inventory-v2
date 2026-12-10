//! Shared, overflow-free boundary for the persisted coordinator deadline.
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Equality is expired. This only checks time, not the coordinator fence.
#[cfg_attr(flux, flux::sig(fn(deadline: i64, now: i64) -> bool[deadline > now]))]
#[cfg_attr(inventory_verus, verus_spec(answer => ensures
    answer == (deadline as int - now as int > 0),
))]
pub(crate) fn lease_is_live(deadline: i64, now: i64) -> bool {
    deadline > now
}

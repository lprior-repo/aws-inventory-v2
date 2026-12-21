// Loaded by `core.rs`'s `pub mod decision`, which does not inherit the
// parent's verus macro imports; the gated glob re-exports them here while the
// production (non-inventory_verus) build sees an empty expansion.
#[cfg(inventory_verus)]
use super::*;

#[cfg_attr(
    flux,
    flux::sig(fn(count: i128, threshold: i128, at_least: bool) -> bool[(at_least && count >= threshold) || (!at_least && count == threshold)])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(count, threshold, at_least)))]
pub fn threshold_met(count: i128, threshold: i128, at_least: bool) -> bool {
    if at_least {
        count >= threshold
    } else {
        count == threshold
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_met_spec(count: int, threshold: int, at_least: bool) -> bool {
        if at_least {
            count >= threshold
        } else {
            count == threshold
        }
    }
}

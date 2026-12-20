#[path = "crates/assessment/src/finance/owner_allocation/decision.rs"]
mod owner_allocation_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn resolved_owner_maps_to_assigned_code(owner: &str, team: &str) -> (code: u8)
        requires owner@.len() > 0, team@.len() > 0,
        ensures code == 0,
    {
        owner_allocation_decision::disposition_code(owner, team, false, false, false)
    }

    fn unowned_maps_to_unallocated_code() -> (code: u8)
        ensures code == 1,
    {
        owner_allocation_decision::disposition_code("", "", true, false, false)
    }
}

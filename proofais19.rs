#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-misses2119/crates/core/src/inventory/miss_authority.rs"]
mod production_decision;


#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn accepted_completion_advances_one_miss() -> (next: production_decision::MissState)
        ensures next == production_decision::MissState::First,
    {
        production_decision::next_state(
            production_decision::MissState::Clear,
            production_decision::SweepRelation::Initial,
            production_decision::ResourceObservation::Missing,
        )
    }

    fn failed_or_selected_completion_preserves_pending_miss(state: production_decision::MissState)
        requires state == production_decision::MissState::First,
        ensures production_decision::completed_evidence_state_spec(state, None)
            == production_decision::MissState::First,
    {
        let next = production_decision::completed_evidence_state(state, None);
        assert(next == production_decision::MissState::First);
    }

    fn distinct_comparable_miss_reaches_threshold() -> (next: production_decision::MissState)
        ensures next == production_decision::MissState::Retired,
    {
        let first = production_decision::next_state(
            production_decision::MissState::Clear,
            production_decision::SweepRelation::Initial,
            production_decision::ResourceObservation::Missing,
        );
        production_decision::next_state(
            first,
            production_decision::SweepRelation::Comparable,
            production_decision::ResourceObservation::Missing,
        )
    }

    fn sighting_resets_threshold() -> (next: production_decision::MissState)
        ensures next == production_decision::MissState::First,
    {
        let seen = production_decision::next_state(
            production_decision::MissState::First,
            production_decision::SweepRelation::Comparable,
            production_decision::ResourceObservation::Present,
        );
        production_decision::next_state(
            seen,
            production_decision::SweepRelation::Comparable,
            production_decision::ResourceObservation::Missing,
        )
    }

    fn duplicate_completion_is_rejected(sequence: u64)
        requires sequence > 0,
        ensures !production_decision::completion_is_new_spec(true, sequence, sequence),
    {
        let accepted = production_decision::completion_is_new(true, sequence, sequence);
        assert(!accepted);
    }

    fn stale_completion_is_rejected(last: u64, sequence: u64)
        requires last > 0, sequence > 0, sequence < last,
        ensures !production_decision::completion_is_new_spec(true, last, sequence),
    {
        let accepted = production_decision::completion_is_new(true, last, sequence);
        assert(!accepted);
    }
}

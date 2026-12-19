#![forbid(unsafe_code)]

#[path = "crates/assessment/src/evidence/e01/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
mod proofs {
    use super::production_decision::{AbsenceGate, absence_is_permitted};
    use vstd::prelude::*;

    verus! {
        proof fn complete_deployed_fresh_empty_tags_permit_absence()
            ensures absence_is_permitted(AbsenceGate {
                eligible: true,
                deployed: true,
                identity_matches: true,
                source_matches: true,
                scope_complete: true,
                field_complete: true,
                fresh: true,
                empty: true,
                sweep_matches: true,
                bound: true,
            })
        {}

        proof fn absence_requires_every_production_authority_bit(
            eligible: bool,
            deployed: bool,
            identity_matches: bool,
            source_matches: bool,
            scope_complete: bool,
            field_complete: bool,
            fresh: bool,
            empty: bool,
            sweep_matches: bool,
            bound: bool,
        )
            ensures absence_is_permitted(AbsenceGate {
                eligible,
                deployed,
                identity_matches,
                source_matches,
                scope_complete,
                field_complete,
                fresh,
                empty,
                sweep_matches,
                bound,
            }) == (eligible && deployed && identity_matches && source_matches
                && scope_complete && field_complete && fresh && empty
                && sweep_matches && bound)
        {}

        fn main() {
            complete_deployed_fresh_empty_tags_permit_absence();
            absence_requires_every_production_authority_bit(
                true, true, true, true, true, true, true, true, true, true,
            );
        }
    }
}

#[cfg(flux)]
#[flux::sig(fn(gate: production_decision::AbsenceGate[@eligible, @deployed, @identity, @source, @scope, @field, @fresh, @empty, @sweep, @bound]) -> bool[eligible && deployed && identity && source && scope && field && fresh && empty && sweep && bound])]
fn production_absence_decision(gate: production_decision::AbsenceGate) -> bool {
    production_decision::absence_is_permitted(gate)
}

#[cfg(not(inventory_verus))]
fn main() {}

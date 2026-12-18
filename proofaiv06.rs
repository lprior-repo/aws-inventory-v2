#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/maps/application/decision.rs"]
mod production_application_decision;

use production_application_decision::{known_outside_group, membership_edge_admitted};
#[cfg(inventory_verus)]
use production_application_decision::{known_outside_group_spec, membership_edge_admitted_spec};
#[cfg(inventory_verus)]
use vstd::prelude::*;


#[cfg(inventory_verus)]
verus! {
    proof fn grouped_resources_keep_each_resource_identity()
        ensures
            membership_edge_admitted_spec(true, true),
            !membership_edge_admitted_spec(true, false),
            !membership_edge_admitted_spec(false, true),
            !membership_edge_admitted_spec(false, false),
    {
        assert(membership_edge_admitted_spec(true, true));
        assert(!membership_edge_admitted_spec(true, false));
        assert(!membership_edge_admitted_spec(false, true));
        assert(!membership_edge_admitted_spec(false, false));
    }

    proof fn incomplete_or_missing_evidence_cannot_prove_nonmembership()
        ensures
            !known_outside_group_spec(false, true, false, false),
            !known_outside_group_spec(true, false, false, false),
            !known_outside_group_spec(true, true, true, false),
            !known_outside_group_spec(true, true, false, true),
    {
        assert(!known_outside_group_spec(false, true, false, false));
        assert(!known_outside_group_spec(true, false, false, false));
        assert(!known_outside_group_spec(true, true, true, false));
        assert(!known_outside_group_spec(true, true, false, true));
    }

    proof fn observed_unassigned_resource_requires_complete_clean_evidence()
        ensures known_outside_group_spec(true, true, false, false)
    {
        assert(known_outside_group_spec(true, true, false, false));
    }
}

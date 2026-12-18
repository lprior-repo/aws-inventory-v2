#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/ownership/u03/decision.rs"]
mod production_u03_decision;

#[cfg_attr(flux, flux::sig(fn(complete: bool, target_is_new: bool, needs_application: bool, application_match: bool) -> u8[if !complete { 2 } else if !target_is_new { 1 } else if needs_application && !application_match { 2 } else { 0 }]))]
fn flux_walk_transition_contract(
    complete: bool,
    target_is_new: bool,
    needs_application: bool,
    application_match: bool,
) -> u8 {
    production_u03_decision::walk_transition_code(
        complete, target_is_new, needs_application, application_match,
    )
}

#[cfg_attr(flux, flux::sig(fn(shared: bool, opt_in: bool) -> u8[if shared && !opt_in { 0 } else if shared { 1 } else { 2 }]))]
fn flux_shared_assignment_contract(shared: bool, opt_in: bool) -> u8 {
    production_u03_decision::shared_assignment_code(shared, opt_in)
}

#[cfg_attr(flux, flux::sig(fn(edge_complete: bool, fact_present: bool, fact_complete: bool) -> u8[if !fact_present { 0 } else if !edge_complete || !fact_complete { 1 } else { 2 }]))]
fn flux_service_owner_contract(
    edge_complete: bool,
    fact_present: bool,
    fact_complete: bool,
) -> u8 {
    production_u03_decision::service_owner_decision_code(
        edge_complete, fact_present, fact_complete,
    )
}

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
verus! {
    fn incomplete_edge_never_follows_or_assigns() {
        assert(production_u03_decision::walk_transition_code(false, true, false, false)
            == 2u8);
        assert(production_u03_decision::walk_transition_code(false, true, true, true)
            == 2u8);
        assert(!production_u03_decision::assignment_evidence_allowed(false, false, true));
        assert(!production_u03_decision::assignment_evidence_allowed(false, true, true));
    }

    fn cycle_is_not_followed() {
        assert(production_u03_decision::walk_transition_code(true, false, false, false)
            == 1u8);
    }

    fn proven_application_and_complete_service_owner_can_follow() {
        assert(production_u03_decision::walk_transition_code(true, true, true, true)
            == 0u8);
        assert(production_u03_decision::walk_transition_code(true, true, false, false)
            == 0u8);
        assert(!production_u03_decision::assignment_evidence_allowed(true, true, false));
        assert(production_u03_decision::assignment_evidence_allowed(true, false, false));
        assert(production_u03_decision::assignment_evidence_allowed(true, true, true));
    }

    fn service_owner_requires_matching_complete_fact() {
        assert(production_u03_decision::service_owner_decision_code(false, false, false)
            == 0u8);
        assert(production_u03_decision::service_owner_decision_code(true, true, false)
            == 1u8);
        assert(production_u03_decision::service_owner_decision_code(false, true, true)
            == 1u8);
        assert(production_u03_decision::service_owner_decision_code(true, true, true)
            == 2u8);
    }

    fn main() {
    }
}

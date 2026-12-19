#[path = "../../crates/assessment/src/ownership/u03/decision.rs"]
mod production_u03_decision;

use vstd::prelude::*;

verus! {
    fn proof_walk_transition_complete_follows() -> (out: u8)
        ensures out == 0,
    {
        production_u03_decision::walk_transition_code(true, true, false, true)
    }

    fn proof_walk_transition_incomplete_is_unknown() -> (out: u8)
        ensures out == 2,
    {
        production_u03_decision::walk_transition_code(false, false, true, false)
    }

    fn proof_walk_transition_repeat_target_is_cycle() -> (out: u8)
        ensures out == 1,
    {
        production_u03_decision::walk_transition_code(true, false, false, false)
    }

    fn proof_walk_transition_unproven_application_is_unknown() -> (out: u8)
        ensures out == 2,
    {
        production_u03_decision::walk_transition_code(true, true, true, false)
    }

    fn proof_walk_transition_proven_application_follows() -> (out: u8)
        ensures out == 0,
    {
        production_u03_decision::walk_transition_code(true, true, true, true)
    }

    fn proof_shared_without_opt_in_is_not_assigned() -> (out: u8)
        ensures out == 0,
    {
        production_u03_decision::shared_assignment_code(true, false)
    }

    fn proof_shared_with_opt_in_is_permitted() -> (out: u8)
        ensures out == 1,
    {
        production_u03_decision::shared_assignment_code(true, true)
    }

    fn proof_dedicated_is_never_gated_by_opt_in() -> (out: u8)
        ensures out == 2,
    {
        production_u03_decision::shared_assignment_code(false, false)
    }

    fn proof_service_owner_missing_fact_is_rejected() -> (out: u8)
        ensures out == 0,
    {
        production_u03_decision::service_owner_decision_code(false, false, false)
    }

    fn proof_service_owner_incomplete_evidence_is_unknown() -> (out: u8)
        ensures out == 1,
    {
        production_u03_decision::service_owner_decision_code(true, true, false)
    }

    fn proof_service_owner_complete_evidence_accepted() -> (out: u8)
        ensures out == 2,
    {
        production_u03_decision::service_owner_decision_code(true, true, true)
    }

    fn proof_equal_precedence_distinct_owners_conflict() -> (out: u8)
        ensures out == 2,
    {
        production_u03_decision::candidate_relation_code(1, 1, false)
    }

    fn proof_equal_precedence_same_owner_corroborates() -> (out: u8)
        ensures out == 1,
    {
        production_u03_decision::candidate_relation_code(1, 1, true)
    }

    fn proof_lower_precedence_candidate_stays_visible() -> (out: u8)
        ensures out == 0,
    {
        production_u03_decision::candidate_relation_code(1, 3, false)
    }

    fn proof_shared_assignment_requires_opt_in_gate() -> (allowed: bool)
        ensures allowed == false,
    {
        production_u03_decision::assignment_allowed(true, false)
    }

    fn proof_incomplete_evidence_never_assigns() -> (allowed: bool)
        ensures allowed == false,
    {
        production_u03_decision::assignment_evidence_allowed(false, true, true)
    }

    fn proof_complete_permitted_evidence_assigns() -> (allowed: bool)
        ensures allowed,
    {
        production_u03_decision::assignment_evidence_allowed(true, true, true)
    }

    fn main() {}
}

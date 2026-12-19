#[path = "../../crates/assessment/src/ownership/u03/decision.rs"]
mod production_u03_decision;
#[path = "../../crates/assessment/src/ownership/u02/decision.rs"]
mod production_u02_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn proof_walk_decision_adverse_recovery() {
        assert(production_u03_decision::walk_transition_code(true, true, false, false)
            == 0u8);
        assert(production_u03_decision::walk_transition_code(false, true, false, false)
            == 2u8);
        assert(production_u03_decision::walk_transition_code(true, false, false, false)
            == 1u8);
        assert(production_u03_decision::walk_transition_code(true, true, true, false)
            == 2u8);
        assert(production_u03_decision::walk_transition_code(true, true, true, true)
            == 0u8);
        assert(production_u03_decision::walk_transition_code(true, true, false, false)
            == 0u8);
        assert(!production_u03_decision::assignment_evidence_allowed(false, false, true));
        assert(!production_u03_decision::assignment_evidence_allowed(false, true, true));
        assert(production_u03_decision::assignment_evidence_allowed(true, false, false));
        assert(!production_u03_decision::assignment_evidence_allowed(true, true, false));
        assert(production_u03_decision::assignment_evidence_allowed(true, true, true));
    }

    fn proof_candidate_precedence_and_shared_gate() {
        assert_eq!(production_u02_decision::minimum_priority(1, 3), 1);
        assert!(production_u02_decision::priority_is_lower_precedence(3, 1));
        assert!(!production_u02_decision::owners_conflict("team-blue", "team-blue"));
        assert!(production_u02_decision::owners_conflict("team-blue", "team-green"));
        assert(production_u03_decision::candidate_relation_code(1, 1, true)
            == 1u8);
        assert(production_u03_decision::candidate_relation_code(1, 1, false)
            == 2u8);
        assert(production_u03_decision::candidate_relation_code(1, 3, false)
            == 0u8);
        assert(!production_u03_decision::assignment_allowed(true, false));
        assert(production_u03_decision::assignment_allowed(true, true));
        assert(production_u03_decision::assignment_allowed(false, false));
        assert(production_u03_decision::shared_assignment_code(true, false) == 0);
        assert(production_u03_decision::shared_assignment_code(true, true) == 1);
        assert(production_u03_decision::shared_assignment_code(false, false) == 2);
        assert(production_u03_decision::service_owner_decision_code(false, false, false)
            == 0u8);
        assert(production_u03_decision::service_owner_decision_code(true, true, false)
            == 1u8);
        assert(production_u03_decision::service_owner_decision_code(false, true, true)
            == 1u8);
        assert(production_u03_decision::service_owner_decision_code(true, true, true)
            == 2u8);
    }
}

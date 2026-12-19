#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const TRANSITION_FOLLOW: u8 = 0;
pub const TRANSITION_CYCLE: u8 = 1;
pub const TRANSITION_UNKNOWN: u8 = 2;
pub const OWNER_FACT_MISSING: u8 = 0;
pub const OWNER_FACT_INCOMPLETE: u8 = 1;
pub const OWNER_FACT_COMPLETE: u8 = 2;
pub const CANDIDATE_CONFLICTS: u8 = 2;

#[cfg_attr(flux, flux::sig(fn(complete: bool, new_target: bool, needs_application: bool, application_match: bool) -> u8{v: v <= 2}))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !complete { 2u8 }
        else if !new_target { 1u8 }
        else if needs_application && !application_match { 2u8 }
        else { 0u8 },
))]
pub(super) fn walk_transition_code(
    complete: bool,
    new_target: bool,
    needs_application: bool,
    application_match: bool,
) -> u8 {
    if !complete {
        2u8
    } else if !new_target {
        1u8
    } else if needs_application && !application_match {
        2u8
    } else {
        0u8
    }
}

#[cfg_attr(flux, flux::sig(fn(selected: u8, candidate: u8, same_owner: bool) -> u8{v: v <= 2}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if candidate > selected { 0u8 }
        else if same_owner { 1u8 }
        else { 2u8 },
))]
pub(super) fn candidate_relation_code(selected: u8, candidate: u8, same_owner: bool) -> u8 {
    if candidate > selected {
        0u8
    } else if same_owner {
        1u8
    } else {
        2u8
    }
}

#[cfg_attr(flux, flux::sig(fn(shared: bool, opt_in: bool) -> bool[!shared || opt_in]))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == (!shared || opt_in),
))]
pub(super) fn assignment_allowed(shared: bool, opt_in: bool) -> bool {
    !shared || opt_in
}

#[cfg_attr(flux, flux::sig(fn(complete: bool, assignment: bool, permitted: bool) -> bool))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == (complete && (!assignment || permitted)),
))]
pub(super) fn assignment_evidence_allowed(
    complete: bool,
    assignment: bool,
    permitted: bool,
) -> bool {
    complete && assignment_allowed(assignment, permitted)
}

#[cfg_attr(flux, flux::sig(fn(edge_complete: bool, fact_present: bool, fact_complete: bool) -> u8{v: v <= 2}))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !fact_present { 0u8 }
        else if !edge_complete || !fact_complete { 1u8 }
        else { 2u8 },
))]
pub(super) fn service_owner_decision_code(
    edge_complete: bool,
    fact_present: bool,
    fact_complete: bool,
) -> u8 {
    if !fact_present {
        0u8
    } else if !assignment_evidence_allowed(edge_complete && fact_complete, true, true) {
        1u8
    } else {
        2u8
    }
}

#[cfg_attr(flux, flux::sig(fn(shared: bool, opt_in: bool) -> u8[if shared && !opt_in { 0u8 } else if shared { 1u8 } else { 2u8 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (if shared && !opt_in { 0u8 } else if shared { 1u8 } else { 2u8 }),
))]
pub(super) fn shared_assignment_code(shared: bool, opt_in: bool) -> u8 {
    if shared && !opt_in {
        0u8
    } else if shared {
        1u8
    } else {
        2u8
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn walk_transition_covers_adverse_cycle_and_recovery_guards() {
        let complete: bool = kani::any();
        let new_target: bool = kani::any();
        let application: bool = kani::any();
        let application_proven: bool = kani::any();
        let transition =
            walk_transition_code(complete, new_target, application, application_proven);
        assert_eq!(
            transition,
            if !complete {
                TRANSITION_UNKNOWN
            } else if !new_target {
                TRANSITION_CYCLE
            } else if application && !application_proven {
                TRANSITION_UNKNOWN
            } else {
                TRANSITION_FOLLOW
            },
        );
        kani::cover!(
            transition == TRANSITION_UNKNOWN,
            "incomplete or unproven edge rejected"
        );
        kani::cover!(transition == TRANSITION_CYCLE, "cycle edge rejected");
        kani::cover!(
            transition == TRANSITION_FOLLOW,
            "complete valid edge follows"
        );
    }

    #[kani::proof]
    fn incomplete_or_unpermitted_evidence_never_assigns() {
        let complete: bool = kani::any();
        let assignment: bool = kani::any();
        let permitted: bool = kani::any();
        let allowed = assignment_evidence_allowed(complete, assignment, permitted);
        assert_eq!(allowed, complete && (!assignment || permitted));
        kani::cover!(allowed, "valid complete evidence assignment");
        kani::cover!(!allowed, "adverse assignment rejected");
    }

    #[kani::proof]
    fn service_owner_decision_requires_both_complete_sources() {
        let edge_complete: bool = kani::any();
        let fact_present: bool = kani::any();
        let fact_complete: bool = kani::any();
        let result = service_owner_decision_code(edge_complete, fact_present, fact_complete);
        assert_eq!(
            result,
            if !fact_present {
                OWNER_FACT_MISSING
            } else if !edge_complete || !fact_complete {
                OWNER_FACT_INCOMPLETE
            } else {
                OWNER_FACT_COMPLETE
            }
        );
        kani::cover!(result == OWNER_FACT_MISSING, "missing owner fact rejected");
        kani::cover!(
            result == OWNER_FACT_INCOMPLETE,
            "partial owner fact rejected"
        );
        kani::cover!(
            result == OWNER_FACT_COMPLETE,
            "complete owner fact accepted"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignment_evidence_requires_completeness_and_permitted_source() {
        assert!(!assignment_evidence_allowed(false, true, true));
        assert!(assignment_evidence_allowed(true, false, false));
        assert!(!assignment_evidence_allowed(true, true, false));
        assert!(assignment_evidence_allowed(true, true, true));
        assert!(!assignment_allowed(true, false));
        assert!(assignment_allowed(true, true));
        assert!(assignment_allowed(false, false));
    }
}

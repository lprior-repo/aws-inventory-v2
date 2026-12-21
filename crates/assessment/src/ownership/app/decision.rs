#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn membership_matches_spec(
        evidence_present: bool,
        same_application: bool,
        same_service: bool,
        same_environment: bool,
    ) -> bool {
        evidence_present && same_application && same_service && same_environment
    }
}

#[cfg_attr(flux, flux::sig(fn(evidence_present: bool, same_application: bool, same_service: bool, same_environment: bool) -> bool[evidence_present && same_application && same_service && same_environment]))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (evidence_present && same_application && same_service && same_environment),
))]
pub fn membership_matches(
    evidence_present: bool,
    same_application: bool,
    same_service: bool,
    same_environment: bool,
) -> bool {
    evidence_present && same_application && same_service && same_environment
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn mapping_authorized_spec(valid: bool, same_mapping: bool, verified: bool) -> bool {
        valid && same_mapping && verified
    }
}

#[cfg_attr(flux, flux::sig(fn(valid: bool, same_mapping: bool, verified: bool) -> bool[valid && same_mapping && verified]))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(mapping_authorized_spec))]
#[cfg_attr(inventory_verus, verus_spec(authorized => ensures
    authorized == (valid && same_mapping && verified),
))]
pub fn mapping_authorized(valid: bool, same_mapping: bool, verified: bool) -> bool {
    valid && same_mapping && verified
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn stack_authorized_spec(
        application_relation: bool,
        valid: bool,
        related_resource: bool,
        source_ref_present: bool,
    ) -> bool {
        application_relation && valid && related_resource && source_ref_present
    }
}

#[cfg_attr(flux, flux::sig(fn(application_relation: bool, valid: bool, related_resource: bool, source_ref_present: bool) -> bool[application_relation && valid && related_resource && source_ref_present]))]
#[cfg_attr(inventory_verus, verus_spec(authorized => ensures
    authorized == (application_relation && valid && related_resource && source_ref_present),
))]
pub fn stack_authorized(
    application_relation: bool,
    valid: bool,
    related_resource: bool,
    source_ref_present: bool,
) -> bool {
    application_relation && valid && related_resource && source_ref_present
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn rank_precedes_spec(left: u8, right: u8) -> bool {
        left < right
    }
}

#[cfg_attr(flux, flux::sig(fn(left: u8, right: u8) -> bool[left < right]))]
#[cfg_attr(inventory_verus, verus_spec(precedes => ensures precedes == (left < right)))]
pub fn rank_precedes(left: u8, right: u8) -> bool {
    left < right
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn incomplete_evidence_precedes_spec(
        mapping_complete: bool,
        mapping_rank: u8,
        stack_complete: bool,
        stack_rank: u8,
        catalog_complete: bool,
        catalog_rank: u8,
        selected_rank: u8,
    ) -> bool {
        (!mapping_complete && (mapping_rank == selected_rank || rank_precedes_spec(mapping_rank, selected_rank)))
            || (!stack_complete && (stack_rank == selected_rank || rank_precedes_spec(stack_rank, selected_rank)))
            || (!catalog_complete && (catalog_rank == selected_rank || rank_precedes_spec(catalog_rank, selected_rank)))
    }
}

#[cfg_attr(flux, flux::sig(fn(mapping_complete: bool, mapping_rank: u8, stack_complete: bool, stack_rank: u8, catalog_complete: bool, catalog_rank: u8, selected_rank: u8) -> bool[(!mapping_complete && (mapping_rank == selected_rank || mapping_rank < selected_rank)) || (!stack_complete && (stack_rank == selected_rank || stack_rank < selected_rank)) || (!catalog_complete && (catalog_rank == selected_rank || catalog_rank < selected_rank))]))]
#[cfg_attr(inventory_verus, verus_spec(precedes => ensures
    precedes == incomplete_evidence_precedes_spec(
        mapping_complete,
        mapping_rank,
        stack_complete,
        stack_rank,
        catalog_complete,
        catalog_rank,
        selected_rank,
    ),
))]
pub fn incomplete_evidence_precedes(
    mapping_complete: bool,
    mapping_rank: u8,
    stack_complete: bool,
    stack_rank: u8,
    catalog_complete: bool,
    catalog_rank: u8,
    selected_rank: u8,
) -> bool {
    (!mapping_complete
        && (mapping_rank == selected_rank || rank_precedes(mapping_rank, selected_rank)))
        || (!stack_complete
            && (stack_rank == selected_rank || rank_precedes(stack_rank, selected_rank)))
        || (!catalog_complete
            && (catalog_rank == selected_rank || rank_precedes(catalog_rank, selected_rank)))
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn group_contains_both_spec(
        left_member: bool,
        right_member: bool,
        conflict_free: bool,
    ) -> bool {
        left_member && right_member && conflict_free
    }
}

#[cfg_attr(flux, flux::sig(fn(left_member: bool, right_member: bool, conflict_free: bool) -> bool[left_member && right_member && conflict_free]))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == (left_member && right_member && conflict_free),))]
pub fn group_contains_both(left_member: bool, right_member: bool, conflict_free: bool) -> bool {
    left_member && right_member && conflict_free
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipEvidenceDecision {
    #[cfg_attr(flux, flux::variant(MembershipEvidenceDecision[0]))]
    Selected,
    #[cfg_attr(flux, flux::variant(MembershipEvidenceDecision[1]))]
    Unknown,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn membership_evidence_decision_spec(
        mapping_complete: bool,
        mapping_rank: u8,
        stack_complete: bool,
        stack_rank: u8,
        catalog_complete: bool,
        catalog_rank: u8,
        selected_rank: u8,
    ) -> MembershipEvidenceDecision {
        if incomplete_evidence_precedes_spec(
            mapping_complete,
            mapping_rank,
            stack_complete,
            stack_rank,
            catalog_complete,
            catalog_rank,
            selected_rank,
        ) {
            MembershipEvidenceDecision::Unknown
        } else {
            MembershipEvidenceDecision::Selected
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(mapping_complete: bool, mapping_rank: u8, stack_complete: bool, stack_rank: u8, catalog_complete: bool, catalog_rank: u8, selected_rank: u8) -> MembershipEvidenceDecision[if !mapping_complete && (mapping_rank == selected_rank || mapping_rank < selected_rank) || !stack_complete && (stack_rank == selected_rank || stack_rank < selected_rank) || !catalog_complete && (catalog_rank == selected_rank || catalog_rank < selected_rank) { 1 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    decision == membership_evidence_decision_spec(
        mapping_complete,
        mapping_rank,
        stack_complete,
        stack_rank,
        catalog_complete,
        catalog_rank,
        selected_rank,
    ),
))]
pub fn membership_evidence_decision(
    mapping_complete: bool,
    mapping_rank: u8,
    stack_complete: bool,
    stack_rank: u8,
    catalog_complete: bool,
    catalog_rank: u8,
    selected_rank: u8,
) -> MembershipEvidenceDecision {
    if incomplete_evidence_precedes(
        mapping_complete,
        mapping_rank,
        stack_complete,
        stack_rank,
        catalog_complete,
        catalog_rank,
        selected_rank,
    ) {
        MembershipEvidenceDecision::Unknown
    } else {
        MembershipEvidenceDecision::Selected
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipDecision {
    #[cfg_attr(flux, flux::variant(MembershipDecision[0]))]
    Grouped,
    #[cfg_attr(flux, flux::variant(MembershipDecision[1]))]
    Conflicting,
    #[cfg_attr(flux, flux::variant(MembershipDecision[2]))]
    Unmatched,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn membership_decision_spec(
        has_catalog: bool,
        has_mapping: bool,
        has_stack: bool,
        conflict: bool,
    ) -> MembershipDecision {
        if conflict {
            MembershipDecision::Conflicting
        } else if has_catalog || has_mapping || has_stack {
            MembershipDecision::Grouped
        } else {
            MembershipDecision::Unmatched
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(has_catalog: bool, has_mapping: bool, has_stack: bool, conflict: bool) -> MembershipDecision[if conflict { 1 } else if has_catalog || has_mapping || has_stack { 0 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    decision == (if conflict { MembershipDecision::Conflicting }
        else if has_catalog || has_mapping || has_stack { MembershipDecision::Grouped }
        else { MembershipDecision::Unmatched }),
))]
pub fn membership_decision(
    has_catalog: bool,
    has_mapping: bool,
    has_stack: bool,
    conflict: bool,
) -> MembershipDecision {
    if conflict {
        MembershipDecision::Conflicting
    } else if has_catalog || has_mapping || has_stack {
        MembershipDecision::Grouped
    } else {
        MembershipDecision::Unmatched
    }
}

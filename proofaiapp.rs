#![cfg(any(inventory_verus, flux))]
#![feature(proc_macro_hygiene)]

#[path = "crates/assessment/src/ownership/app/decision.rs"]
mod production_application_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
use production_application_decision::{MembershipDecision, MembershipEvidenceDecision};

#[cfg(all(inventory_verus, not(flux)))]
verus! {
    pub fn membership_matches(
        evidence_present: bool,
        same_application: bool,
        same_service: bool,
        same_environment: bool,
    ) -> (matches: bool)
        ensures matches == production_application_decision::membership_matches_spec(
            evidence_present,
            same_application,
            same_service,
            same_environment,
        ),
    {
        production_application_decision::membership_matches(
            evidence_present,
            same_application,
            same_service,
            same_environment,
        )
    }

    pub fn mapping_authorized(valid: bool, same_mapping: bool, verified: bool) -> (authorized: bool)
        ensures authorized == production_application_decision::mapping_authorized_spec(
            valid,
            same_mapping,
            verified,
        ),
    {
        production_application_decision::mapping_authorized(valid, same_mapping, verified)
    }

    pub fn stack_authorized(
        application_relation: bool,
        valid: bool,
        related_resource: bool,
        source_ref_present: bool,
    ) -> (authorized: bool)
        ensures authorized == production_application_decision::stack_authorized_spec(
            application_relation,
            valid,
            related_resource,
            source_ref_present,
        ),
    {
        production_application_decision::stack_authorized(
            application_relation,
            valid,
            related_resource,
            source_ref_present,
        )
    }

    pub fn rank_precedes(left: u8, right: u8) -> (precedes: bool)
        ensures precedes == production_application_decision::rank_precedes_spec(left, right),
    {
        production_application_decision::rank_precedes(left, right)
    }

    pub fn group_contains_both(
        left_member: bool,
        right_member: bool,
        conflict_free: bool,
    ) -> (matches: bool)
        ensures matches == production_application_decision::group_contains_both_spec(
            left_member,
            right_member,
            conflict_free,
        ),
    {
        production_application_decision::group_contains_both(
            left_member,
            right_member,
            conflict_free,
        )
    }

    pub fn membership_evidence_decision(
        mapping_complete: bool,
        mapping_rank: u8,
        stack_complete: bool,
        stack_rank: u8,
        catalog_complete: bool,
        catalog_rank: u8,
        selected_rank: u8,
    ) -> (decision: MembershipEvidenceDecision)
        ensures decision == production_application_decision::membership_evidence_decision_spec(
            mapping_complete,
            mapping_rank,
            stack_complete,
            stack_rank,
            catalog_complete,
            catalog_rank,
            selected_rank,
        ),
    {
        production_application_decision::membership_evidence_decision(
            mapping_complete,
            mapping_rank,
            stack_complete,
            stack_rank,
            catalog_complete,
            catalog_rank,
            selected_rank,
        )
    }

    proof fn incomplete_evidence_decision_requires_complete_higher_precedence_sources()
        ensures
            production_application_decision::membership_evidence_decision_spec(
                false, 3, true, 4, true, 5, 5,
            ) == MembershipEvidenceDecision::Unknown,
            production_application_decision::membership_evidence_decision_spec(
                true, 3, false, 4, true, 5, 5,
            ) == MembershipEvidenceDecision::Unknown,
            production_application_decision::membership_evidence_decision_spec(
                true, 3, true, 4, false, 5, 5,
            ) == MembershipEvidenceDecision::Unknown,
            production_application_decision::membership_evidence_decision_spec(
                true, 3, true, 4, true, 5, 5,
            ) == MembershipEvidenceDecision::Selected,
            production_application_decision::membership_evidence_decision_spec(
                false, 3, true, 4, true, 5, 3,
            ) == MembershipEvidenceDecision::Unknown,
            production_application_decision::membership_evidence_decision_spec(
                false, 3, true, 4, true, 5, 2,
            ) == MembershipEvidenceDecision::Selected,
    {
    }

    pub fn membership_decision(
        has_catalog: bool,
        has_mapping: bool,
        has_stack: bool,
        conflict: bool,
    ) -> (decision: MembershipDecision)
        ensures decision == production_application_decision::membership_decision_spec(
            has_catalog,
            has_mapping,
            has_stack,
            conflict,
        ),
    {
        production_application_decision::membership_decision(
            has_catalog,
            has_mapping,
            has_stack,
            conflict,
        )
    }

    proof fn catalog_grouping_uses_exact_declared_membership()
        ensures
            production_application_decision::membership_matches_spec(true, true, true, true),
            !production_application_decision::membership_matches_spec(false, true, true, true),
            !production_application_decision::membership_matches_spec(true, false, true, true),
            !production_application_decision::membership_matches_spec(true, true, false, true),
            !production_application_decision::membership_matches_spec(true, true, true, false),
    {
    }

    proof fn approved_mapping_requires_verified_authority()
        ensures
            production_application_decision::mapping_authorized_spec(true, true, true),
            !production_application_decision::mapping_authorized_spec(true, true, false),
            !production_application_decision::mapping_authorized_spec(false, true, true),
    {
    }

    proof fn typed_stack_relation_requires_kind_member_and_source()
        ensures
            production_application_decision::stack_authorized_spec(true, true, true, true),
            !production_application_decision::stack_authorized_spec(false, true, true, true),
            !production_application_decision::stack_authorized_spec(true, false, true, true),
            !production_application_decision::stack_authorized_spec(true, true, false, true),
            !production_application_decision::stack_authorized_spec(true, true, true, false),
    {
    }

    proof fn consumer_requires_both_provenance_backed_members()
        ensures
            production_application_decision::group_contains_both_spec(true, true, true),
            !production_application_decision::group_contains_both_spec(false, true, true),
            !production_application_decision::group_contains_both_spec(true, false, true),
            !production_application_decision::group_contains_both_spec(true, true, false),
    {
    }

    proof fn policy_precedence_is_numerically_ordered()
        ensures
            production_application_decision::rank_precedes_spec(3, 4),
            production_application_decision::rank_precedes_spec(4, 5),
            !production_application_decision::rank_precedes_spec(5, 4),
    {
    }

    pub fn incomplete_evidence_precedes(
        mapping_complete: bool,
        mapping_rank: u8,
        stack_complete: bool,
        stack_rank: u8,
        catalog_complete: bool,
        catalog_rank: u8,
        selected_rank: u8,
    ) -> (precedes: bool)
        ensures precedes == production_application_decision::incomplete_evidence_precedes_spec(
            mapping_complete,
            mapping_rank,
            stack_complete,
            stack_rank,
            catalog_complete,
            catalog_rank,
            selected_rank,
        ),
    {
        production_application_decision::incomplete_evidence_precedes(
            mapping_complete,
            mapping_rank,
            stack_complete,
            stack_rank,
            catalog_complete,
            catalog_rank,
            selected_rank,
        )
    }

    proof fn incomplete_higher_rank_blocks_selected_lower_evidence()
        ensures
            production_application_decision::incomplete_evidence_precedes_spec(false, 3, true, 4, true, 5, 5),
            production_application_decision::incomplete_evidence_precedes_spec(true, 3, true, 4, false, 5, 5),
            production_application_decision::incomplete_evidence_precedes_spec(true, 3, false, 4, true, 5, 5),
            !production_application_decision::incomplete_evidence_precedes_spec(true, 3, true, 4, true, 5, 5),
            !production_application_decision::incomplete_evidence_precedes_spec(true, 6, true, 7, true, 8, 5),
    {
    }

    proof fn similarly_named_unmapped_resources_stay_unmatched()
        ensures
            production_application_decision::membership_decision_spec(false, false, false, false)
                == MembershipDecision::Unmatched,
            production_application_decision::membership_decision_spec(true, false, false, false)
                == MembershipDecision::Grouped,
            production_application_decision::membership_decision_spec(false, false, false, true)
                == MembershipDecision::Conflicting,
    {
    }
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(evidence: bool, application_matches: bool, service_matches: bool, environment_matches: bool) -> bool[evidence && application_matches && service_matches && environment_matches]))]
fn verify_application_membership(
    evidence: bool,
    application_matches: bool,
    service_matches: bool,
    environment_matches: bool,
) -> bool {
    production_application_decision::membership_matches(
        evidence,
        application_matches,
        service_matches,
        environment_matches,
    )
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(valid: bool, same_mapping: bool, verified: bool) -> bool[valid && same_mapping && verified]))]
fn verify_application_mapping(valid: bool, same_mapping: bool, verified: bool) -> bool {
    production_application_decision::mapping_authorized(valid, same_mapping, verified)
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(application_relation: bool, valid: bool, related_resource: bool, source_ref_present: bool) -> bool[application_relation && valid && related_resource && source_ref_present]))]
fn verify_application_stack(
    application_relation: bool,
    valid: bool,
    related_resource: bool,
    source_ref_present: bool,
) -> bool {
    production_application_decision::stack_authorized(
        application_relation,
        valid,
        related_resource,
        source_ref_present,
    )
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(left: u8, right: u8) -> bool[left < right]))]
fn verify_policy_precedence(left: u8, right: u8) -> bool {
    production_application_decision::rank_precedes(left, right)
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(mapping_complete: bool, mapping_rank: u8, stack_complete: bool, stack_rank: u8, catalog_complete: bool, catalog_rank: u8, selected_rank: u8) -> bool[(!mapping_complete && (mapping_rank == selected_rank || mapping_rank < selected_rank)) || (!stack_complete && (stack_rank == selected_rank || stack_rank < selected_rank)) || (!catalog_complete && (catalog_rank == selected_rank || catalog_rank < selected_rank))]))]
fn verify_incomplete_evidence_precedence(
    mapping_complete: bool,
    mapping_rank: u8,
    stack_complete: bool,
    stack_rank: u8,
    catalog_complete: bool,
    catalog_rank: u8,
    selected_rank: u8,
) -> bool {
    production_application_decision::incomplete_evidence_precedes(
        mapping_complete,
        mapping_rank,
        stack_complete,
        stack_rank,
        catalog_complete,
        catalog_rank,
        selected_rank,
    )
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(mapping_complete: bool, mapping_rank: u8, stack_complete: bool, stack_rank: u8, catalog_complete: bool, catalog_rank: u8, selected_rank: u8) -> production_application_decision::MembershipEvidenceDecision[if (!mapping_complete && (mapping_rank == selected_rank || mapping_rank < selected_rank)) || (!stack_complete && (stack_rank == selected_rank || stack_rank < selected_rank)) || (!catalog_complete && (catalog_rank == selected_rank || catalog_rank < selected_rank)) { 1 } else { 0 }]))]
fn verify_application_evidence_decision(
    mapping_complete: bool,
    mapping_rank: u8,
    stack_complete: bool,
    stack_rank: u8,
    catalog_complete: bool,
    catalog_rank: u8,
    selected_rank: u8,
) -> production_application_decision::MembershipEvidenceDecision {
    production_application_decision::membership_evidence_decision(
        mapping_complete,
        mapping_rank,
        stack_complete,
        stack_rank,
        catalog_complete,
        catalog_rank,
        selected_rank,
    )
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(left_member: bool, right_member: bool, conflict_free: bool) -> bool[left_member && right_member && conflict_free]))]
fn verify_application_consumer(
    left_member: bool,
    right_member: bool,
    conflict_free: bool,
) -> bool {
    production_application_decision::group_contains_both(
        left_member,
        right_member,
        conflict_free,
    )
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(has_catalog: bool, has_mapping: bool, has_stack: bool, conflict: bool) -> production_application_decision::MembershipDecision[if conflict { 1 } else if has_catalog || has_mapping || has_stack { 0 } else { 2 }]))]
fn verify_application_decision(
    has_catalog: bool,
    has_mapping: bool,
    has_stack: bool,
    conflict: bool,
) -> production_application_decision::MembershipDecision {
    production_application_decision::membership_decision(
        has_catalog,
        has_mapping,
        has_stack,
        conflict,
    )
}

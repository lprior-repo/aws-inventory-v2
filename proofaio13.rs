#![forbid(unsafe_code)]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/evidence/edge/types.rs"]
mod edge_types;
pub use edge_types::{NeighborhoodDecision, ReferenceState, ScopeState};

pub mod evidence {
    pub mod edge {
        pub use crate::{NeighborhoodDecision, ReferenceState, ScopeState};
    }
}

#[path = "crates/assessment/src/evidence/edge/decision.rs"]
mod edge_decision;

#[path = "crates/assessment/src/ops/retirement_impact/status.rs"]
mod status;
pub use status::RetirementImpactStatus;

#[path = "crates/assessment/src/ops/retirement_impact/decision.rs"]
mod decision;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind_matches && (!selector_present || id_matches)),
))]
#[cfg_attr(flux, flux::sig(fn(
    kind_matches: bool,
    selector_present: bool,
    id_matches: bool,
) -> bool[kind_matches && (!selector_present || id_matches)]))]
pub fn verify_retirement_impact_endpoint_match(
    kind_matches: bool,
    selector_present: bool,
    id_matches: bool,
) -> bool {
    decision::endpoint_matches_facts(kind_matches, selector_present, id_matches)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == if !mapped {
        RetirementImpactStatus::Unmapped
    } else if unresolved > 0 || (has_relationships && reference_state == ReferenceState::Unresolved) {
        RetirementImpactStatus::Unresolved
    } else if unverified > 0 || (has_relationships && reference_state == ReferenceState::UnverifiedClaim) {
        RetirementImpactStatus::Unverified
    } else if ambiguous > 0 || (has_relationships && reference_state == ReferenceState::Ambiguous) {
        RetirementImpactStatus::Ambiguous
    } else if impacts > 0 {
        RetirementImpactStatus::Impacted
    } else if snapshot_complete && relevant_scopes == 1 && one_scope_relevant
        && expected_members == actual_members && all_members_complete && scope_linked
        && authority_outcome_complete && members_unique && selected_prefix_count > 0
        && generation > 0 && authority_generation == generation
        && observed_sweep_count > 0 && latest_authoritative
        && !incompatible_observed_mapping && ambiguous == 0 && unresolved == 0
        && unverified == 0
        && (!has_relationships || reference_state == ReferenceState::Complete) {
        RetirementImpactStatus::NoImpactWithinVerifiedScope
    } else {
        RetirementImpactStatus::Incomplete
    },
    result.1 == (result.0 == RetirementImpactStatus::NoImpactWithinVerifiedScope
        && mapped && snapshot_complete && relevant_scopes == 1 && one_scope_relevant
        && expected_members == actual_members && all_members_complete && scope_linked
        && authority_outcome_complete && members_unique && selected_prefix_count > 0
        && generation > 0 && authority_generation == generation && observed_sweep_count > 0
        && latest_authoritative
        && (!has_relationships || reference_state == ReferenceState::Complete)
        && !incompatible_observed_mapping && impacts == 0 && ambiguous == 0
        && unresolved == 0 && unverified == 0),
))]
pub fn verify_retirement_impact_authority_and_absence(
    mapped: bool,
    snapshot_complete: bool,
    relevant_scopes: usize,
    one_scope_relevant: bool,
    expected_members: usize,
    actual_members: usize,
    all_members_complete: bool,
    scope_linked: bool,
    authority_outcome_complete: bool,
    members_unique: bool,
    selected_prefix_count: usize,
    generation: u64,
    authority_generation: u64,
    observed_sweep_count: usize,
    latest_authoritative: bool,
    reference_state: ReferenceState,
    has_relationships: bool,
    incompatible_observed_mapping: bool,
    impacts: usize,
    ambiguous: usize,
    unresolved: usize,
    unverified: usize,
) -> (RetirementImpactStatus, bool) {
    let authority_complete = edge_decision::scope_authority_admitted(
        authority_outcome_complete,
        members_unique,
        selected_prefix_count,
        generation,
        authority_generation,
        observed_sweep_count,
        latest_authoritative,
    );
    let scope_state = edge_decision::scope_state_decision(
        expected_members,
        actual_members,
        all_members_complete,
        scope_linked,
        authority_complete,
    );
    let reference_evidence =
        decision::scope_reference_evidence_for_state(has_relationships, reference_state);
    let scope_complete = decision::retirement_scope_complete(scope_state, reference_evidence);
    let complete_scopes = if one_scope_relevant && scope_complete {
        1usize
    } else {
        0usize
    };
    let scope_uncertainty_counts = decision::scope_reference_uncertainty_counts(reference_evidence);
    let ambiguous_count = ambiguous.saturating_add(scope_uncertainty_counts.0);
    let unresolved_count = unresolved.saturating_add(scope_uncertainty_counts.1);
    let unverified_count = unverified.saturating_add(scope_uncertainty_counts.2);
    #[cfg(inventory_verus)]
    proof! {
        assert(reference_evidence == if !has_relationships {
            decision::ScopeReferenceEvidence::NoRelationships
        } else {
            match reference_state {
                ReferenceState::Complete => decision::ScopeReferenceEvidence::Complete,
                ReferenceState::Ambiguous => decision::ScopeReferenceEvidence::Ambiguous,
                ReferenceState::Unresolved => decision::ScopeReferenceEvidence::Unresolved,
                ReferenceState::UnverifiedClaim => decision::ScopeReferenceEvidence::UnverifiedClaim,
            }
        });
        assert((scope_uncertainty_counts.0 > 0)
            == (reference_evidence == decision::ScopeReferenceEvidence::Ambiguous));
        assert((scope_uncertainty_counts.1 > 0)
            == (reference_evidence == decision::ScopeReferenceEvidence::Unresolved));
        assert((scope_uncertainty_counts.2 > 0)
            == (reference_evidence == decision::ScopeReferenceEvidence::UnverifiedClaim));
        assert(scope_uncertainty_counts.0 <= 1);
        assert(scope_uncertainty_counts.1 <= 1);
        assert(scope_uncertainty_counts.2 <= 1);
        assert(ambiguous_count == ambiguous.saturating_add(scope_uncertainty_counts.0));
        assert(unresolved_count == unresolved.saturating_add(scope_uncertainty_counts.1));
        assert(unverified_count == unverified.saturating_add(scope_uncertainty_counts.2));
        assert(authority_complete == (authority_outcome_complete && members_unique
            && selected_prefix_count > 0 && generation > 0 && authority_generation == generation
            && observed_sweep_count > 0 && latest_authoritative));
        assert(scope_state == if expected_members == actual_members && all_members_complete
            && scope_linked && authority_complete {
                ScopeState::Complete
            } else if expected_members == 0 && actual_members == 0 {
                ScopeState::Missing
            } else {
                ScopeState::Incomplete
            });
        assert(scope_complete == (expected_members == actual_members && all_members_complete
            && scope_linked && authority_outcome_complete && members_unique
            && selected_prefix_count > 0 && generation > 0
            && authority_generation == generation && observed_sweep_count > 0
            && latest_authoritative
            && (!has_relationships || reference_state == ReferenceState::Complete)));
        assert((complete_scopes > 0) == (one_scope_relevant && scope_complete));
        assert((relevant_scopes > 0 && relevant_scopes == complete_scopes)
            == (relevant_scopes == 1 && one_scope_relevant && scope_complete));
    };
    #[cfg(inventory_verus)]
    proof! {
        if has_relationships && reference_state == ReferenceState::Ambiguous {
            assert(scope_uncertainty_counts.0 == 1);
            assert(ambiguous_count == ambiguous.saturating_add(1));
        }
        if has_relationships && reference_state == ReferenceState::UnverifiedClaim {
            assert(scope_uncertainty_counts.2 == 1);
            assert(unverified_count == unverified.saturating_add(1));
            assert(ambiguous_count == ambiguous);
        }
    };
    let result = decision::retirement_impact_decision(
        &decision::RetirementImpactCoverage {
            mapped,
            snapshot_complete,
            relevant_scopes,
            complete_scopes,
            incompatible_observed_mapping,
        },
        &decision::RetirementImpactCounts {
            impacts,
            ambiguous: ambiguous_count,
            unresolved: unresolved_count,
            unverified: unverified_count,
        },
    );
    #[cfg(inventory_verus)]
    proof! {
        assert(result.0 != RetirementImpactStatus::Unmapped || !mapped);
        assert(result.0 != RetirementImpactStatus::Unresolved || (mapped && unresolved_count > 0));
        assert(result.0 != RetirementImpactStatus::Unverified || (mapped
            && unresolved_count == 0 && unverified_count > 0));
        assert(result.0 != RetirementImpactStatus::Ambiguous || (mapped
            && unresolved_count == 0 && unverified_count == 0 && ambiguous_count > 0));
        assert(result.0 != RetirementImpactStatus::Impacted || (mapped
            && unresolved_count == 0 && unverified_count == 0 && ambiguous_count == 0
            && impacts > 0));
        assert(result.0 != RetirementImpactStatus::NoImpactWithinVerifiedScope || (mapped
            && snapshot_complete && relevant_scopes > 0 && relevant_scopes == complete_scopes
            && !incompatible_observed_mapping && impacts == 0 && ambiguous_count == 0
            && unresolved_count == 0 && unverified_count == 0));
        assert(result.0 != RetirementImpactStatus::Incomplete || (mapped
            && impacts == 0 && ambiguous_count == 0 && unresolved_count == 0 && unverified_count == 0
            && !(snapshot_complete && relevant_scopes > 0 && relevant_scopes == complete_scopes
                && !incompatible_observed_mapping)));
        assert(result.1 == (result.0 == RetirementImpactStatus::NoImpactWithinVerifiedScope
            && snapshot_complete && relevant_scopes > 0 && relevant_scopes == complete_scopes
            && !incompatible_observed_mapping && impacts == 0 && ambiguous_count == 0
            && unresolved_count == 0 && unverified_count == 0));
    };
    result
}

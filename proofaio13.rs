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
    match result.0 {
        RetirementImpactStatus::Unmapped => !mapped,
        RetirementImpactStatus::Unresolved => mapped
            && (unresolved > 0 || (has_relationships && reference_state == ReferenceState::Unresolved)),
        RetirementImpactStatus::Unverified => mapped
            && unresolved == 0
            && !(has_relationships && reference_state == ReferenceState::Unresolved)
            && (unverified > 0 || (has_relationships && reference_state == ReferenceState::UnverifiedClaim)),
        RetirementImpactStatus::Ambiguous => mapped
            && unresolved == 0
            && !(has_relationships && reference_state == ReferenceState::Unresolved)
            && unverified == 0
            && !(has_relationships && reference_state == ReferenceState::UnverifiedClaim)
            && (ambiguous > 0 || (has_relationships && reference_state == ReferenceState::Ambiguous)),
        RetirementImpactStatus::Impacted => mapped && unresolved == 0 && unverified == 0
            && ambiguous == 0
            && !(has_relationships && reference_state != ReferenceState::Complete)
            && impacts > 0,
        RetirementImpactStatus::NoImpactWithinVerifiedScope => mapped && snapshot_complete
            && relevant_scopes == 1 && one_scope_relevant
            && expected_members == actual_members && all_members_complete && scope_linked
            && authority_outcome_complete && members_unique && selected_prefix_count > 0
            && generation > 0 && authority_generation == generation
            && observed_sweep_count > 0 && latest_authoritative
            && (!has_relationships || reference_state == ReferenceState::Complete)
            && !incompatible_observed_mapping && impacts == 0 && ambiguous == 0
            && unresolved == 0 && unverified == 0,
        RetirementImpactStatus::Incomplete => mapped && impacts == 0 && ambiguous == 0
            && unresolved == 0 && unverified == 0
            && !(has_relationships && reference_state != ReferenceState::Complete)
            && !(snapshot_complete && relevant_scopes == 1 && one_scope_relevant
                && expected_members == actual_members && all_members_complete && scope_linked
                && authority_outcome_complete && members_unique && selected_prefix_count > 0
                && generation > 0 && authority_generation == generation
                && observed_sweep_count > 0 && latest_authoritative
                && !incompatible_observed_mapping),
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
    let reference_evidence = decision::scope_reference_evidence(
        has_relationships,
        ambiguous > 0 || reference_state == ReferenceState::Ambiguous,
        unresolved > 0 || reference_state == ReferenceState::Unresolved,
        unverified > 0 || reference_state == ReferenceState::UnverifiedClaim,
    );
    let scope_complete = decision::retirement_scope_complete(scope_state, reference_evidence);
    let complete_scopes = if one_scope_relevant && scope_complete { 1 } else { 0 };
    let coverage_complete = decision::retirement_coverage_complete(
        snapshot_complete,
        relevant_scopes,
        complete_scopes,
        incompatible_observed_mapping,
    );
    let ambiguous_count = usize::from(
        ambiguous > 0 || (has_relationships && reference_state == ReferenceState::Ambiguous),
    );
    let unresolved_count = usize::from(
        unresolved > 0 || (has_relationships && reference_state == ReferenceState::Unresolved),
    );
    let unverified_count = usize::from(
        unverified > 0 || (has_relationships && reference_state == ReferenceState::UnverifiedClaim),
    );
    let status = decision::classify_impact(
        mapped,
        coverage_complete,
        impacts,
        ambiguous_count,
        unresolved_count,
        unverified_count,
    );
    let absence = decision::absence_asserted(
        status,
        impacts,
        ambiguous_count,
        unresolved_count,
        unverified_count,
    );
    (status, absence)
}

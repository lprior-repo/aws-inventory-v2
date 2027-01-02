use super::RetirementImpactStatus;
use crate::evidence::edge::{ReferenceState, ScopeState};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(kind_matches: bool, selector_present: bool, id_matches: bool) -> bool[
    kind_matches && (!selector_present || id_matches)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (kind_matches && (!selector_present || id_matches)),
))]
pub(super) fn endpoint_matches_facts(
    kind_matches: bool,
    selector_present: bool,
    id_matches: bool,
) -> bool {
    kind_matches && (!selector_present || id_matches)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScopeReferenceEvidence {
    NoRelationships,
    Complete,
    Ambiguous,
    Unresolved,
    UnverifiedClaim,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(evidence => ensures
    evidence == if !has_relationships {
        ScopeReferenceEvidence::NoRelationships
    } else {
        match reference_state {
            ReferenceState::Complete => ScopeReferenceEvidence::Complete,
            ReferenceState::Ambiguous => ScopeReferenceEvidence::Ambiguous,
            ReferenceState::Unresolved => ScopeReferenceEvidence::Unresolved,
            ReferenceState::UnverifiedClaim => ScopeReferenceEvidence::UnverifiedClaim,
        }
    },
))]
pub(super) fn scope_reference_evidence_for_state(
    has_relationships: bool,
    reference_state: ReferenceState,
) -> ScopeReferenceEvidence {
    if !has_relationships {
        ScopeReferenceEvidence::NoRelationships
    } else {
        match reference_state {
            ReferenceState::Complete => ScopeReferenceEvidence::Complete,
            ReferenceState::Ambiguous => ScopeReferenceEvidence::Ambiguous,
            ReferenceState::Unresolved => ScopeReferenceEvidence::Unresolved,
            ReferenceState::UnverifiedClaim => ScopeReferenceEvidence::UnverifiedClaim,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == match scope_state {
        ScopeState::Complete => match reference_evidence {
            ScopeReferenceEvidence::NoRelationships | ScopeReferenceEvidence::Complete => true,
            ScopeReferenceEvidence::Ambiguous
            | ScopeReferenceEvidence::Unresolved
            | ScopeReferenceEvidence::UnverifiedClaim => false,
        },
        ScopeState::Incomplete | ScopeState::Missing => false,
    },
))]
pub(super) fn retirement_scope_complete(
    scope_state: ScopeState,
    reference_evidence: ScopeReferenceEvidence,
) -> bool {
    match scope_state {
        ScopeState::Complete => match reference_evidence {
            ScopeReferenceEvidence::NoRelationships | ScopeReferenceEvidence::Complete => true,
            ScopeReferenceEvidence::Ambiguous
            | ScopeReferenceEvidence::Unresolved
            | ScopeReferenceEvidence::UnverifiedClaim => false,
        },
        ScopeState::Incomplete | ScopeState::Missing => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(counts => ensures
    counts == match reference_evidence {
        ScopeReferenceEvidence::NoRelationships | ScopeReferenceEvidence::Complete => (0, 0, 0),
        ScopeReferenceEvidence::Ambiguous => (1, 0, 0),
        ScopeReferenceEvidence::Unresolved => (0, 1, 0),
        ScopeReferenceEvidence::UnverifiedClaim => (0, 0, 1),
    },
))]
pub(super) fn scope_reference_uncertainty_counts(
    reference_evidence: ScopeReferenceEvidence,
) -> (usize, usize, usize) {
    match reference_evidence {
        ScopeReferenceEvidence::NoRelationships | ScopeReferenceEvidence::Complete => (0, 0, 0),
        ScopeReferenceEvidence::Ambiguous => (1, 0, 0),
        ScopeReferenceEvidence::Unresolved => (0, 1, 0),
        ScopeReferenceEvidence::UnverifiedClaim => (0, 0, 1),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == (snapshot_complete
        && relevant_scopes > 0
        && relevant_scopes == complete_scopes
        && !incompatible_observed_mapping),
))]
pub(super) fn retirement_coverage_complete(
    snapshot_complete: bool,
    relevant_scopes: usize,
    complete_scopes: usize,
    incompatible_observed_mapping: bool,
) -> bool {
    snapshot_complete
        && relevant_scopes > 0
        && relevant_scopes == complete_scopes
        && !incompatible_observed_mapping
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RetirementImpactCoverage {
    pub(super) mapped: bool,
    pub(super) snapshot_complete: bool,
    pub(super) relevant_scopes: usize,
    pub(super) complete_scopes: usize,
    pub(super) incompatible_observed_mapping: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(impacts: int, ambiguous: int, unresolved: int, unverified: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RetirementImpactCounts {
    #[cfg_attr(flux, flux::field(usize[impacts]))]
    pub(super) impacts: usize,
    #[cfg_attr(flux, flux::field(usize[ambiguous]))]
    pub(super) ambiguous: usize,
    #[cfg_attr(flux, flux::field(usize[unresolved]))]
    pub(super) unresolved: usize,
    #[cfg_attr(flux, flux::field(usize[unverified]))]
    pub(super) unverified: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result.0 {
        RetirementImpactStatus::Unmapped => !coverage.mapped,
        RetirementImpactStatus::Unresolved => coverage.mapped && counts.unresolved > 0,
        RetirementImpactStatus::Unverified => coverage.mapped && counts.unresolved == 0 && counts.unverified > 0,
        RetirementImpactStatus::Ambiguous => coverage.mapped && counts.unresolved == 0 && counts.unverified == 0 && counts.ambiguous > 0,
        RetirementImpactStatus::Impacted => coverage.mapped && counts.unresolved == 0 && counts.unverified == 0 && counts.ambiguous == 0 && counts.impacts > 0,
        RetirementImpactStatus::NoImpactWithinVerifiedScope => coverage.mapped
            && coverage.snapshot_complete && coverage.relevant_scopes > 0
            && coverage.relevant_scopes == coverage.complete_scopes
            && !coverage.incompatible_observed_mapping
            && counts.impacts == 0 && counts.ambiguous == 0 && counts.unresolved == 0 && counts.unverified == 0,
        RetirementImpactStatus::Incomplete => coverage.mapped
            && !(coverage.snapshot_complete && coverage.relevant_scopes > 0
                && coverage.relevant_scopes == coverage.complete_scopes
                && !coverage.incompatible_observed_mapping)
            && counts.impacts == 0 && counts.ambiguous == 0 && counts.unresolved == 0 && counts.unverified == 0,
    },
    result.1 == (result.0 == RetirementImpactStatus::NoImpactWithinVerifiedScope
        && coverage.snapshot_complete && coverage.relevant_scopes > 0
        && coverage.relevant_scopes == coverage.complete_scopes
        && !coverage.incompatible_observed_mapping
        && counts.impacts == 0 && counts.ambiguous == 0 && counts.unresolved == 0 && counts.unverified == 0),
))]
pub(super) fn retirement_impact_decision(
    coverage: &RetirementImpactCoverage,
    counts: &RetirementImpactCounts,
) -> (RetirementImpactStatus, bool) {
    let coverage_complete = retirement_coverage_complete(
        coverage.snapshot_complete,
        coverage.relevant_scopes,
        coverage.complete_scopes,
        coverage.incompatible_observed_mapping,
    );
    let status = classify_impact(coverage.mapped, coverage_complete, counts);
    let absence = absence_asserted(
        status,
        counts.impacts,
        counts.ambiguous,
        counts.unresolved,
        counts.unverified,
    );
    (status, absence)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == match selector {
        Some(resource_id) => endpoint_kind@ == required_kind@ && endpoint_id@ == resource_id@,
        None => endpoint_kind@ == required_kind@,
    },
))]
pub(super) fn endpoint_matches_text(
    endpoint_kind: &str,
    endpoint_id: &str,
    required_kind: &str,
    selector: Option<&str>,
) -> bool {
    endpoint_matches_facts(
        endpoint_kind == required_kind,
        selector.is_some(),
        match selector {
            Some(resource_id) => endpoint_id == resource_id,
            None => true,
        },
    )
}

#[cfg_attr(flux, flux::sig(fn(
    mapped: bool,
    complete: bool,
    counts: &RetirementImpactCounts[@impacts, @ambiguous, @unresolved, @unverified],
) -> RetirementImpactStatus[
    if !mapped { 5 }
    else if unresolved > 0 { 3 }
    else if unverified > 0 { 6 }
    else if ambiguous > 0 { 4 }
    else if impacts > 0 { 0 }
    else if complete { 1 }
    else { 2 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(status => ensures
    match status {
        RetirementImpactStatus::Unmapped => !mapped,
        RetirementImpactStatus::Unresolved => mapped && counts.unresolved > 0,
        RetirementImpactStatus::Unverified => mapped && counts.unresolved == 0 && counts.unverified > 0,
        RetirementImpactStatus::Ambiguous => mapped && counts.unresolved == 0 && counts.unverified == 0 && counts.ambiguous > 0,
        RetirementImpactStatus::Impacted => mapped && counts.unresolved == 0 && counts.unverified == 0 && counts.ambiguous == 0 && counts.impacts > 0,
        RetirementImpactStatus::NoImpactWithinVerifiedScope => mapped && complete && counts.impacts == 0 && counts.ambiguous == 0 && counts.unresolved == 0 && counts.unverified == 0,
        RetirementImpactStatus::Incomplete => mapped && !complete && counts.impacts == 0 && counts.ambiguous == 0 && counts.unresolved == 0 && counts.unverified == 0,
    },
))]
pub(super) fn classify_impact(
    mapped: bool,
    complete: bool,
    counts: &RetirementImpactCounts,
) -> RetirementImpactStatus {
    if !mapped {
        RetirementImpactStatus::Unmapped
    } else if counts.unresolved > 0 {
        RetirementImpactStatus::Unresolved
    } else if counts.unverified > 0 {
        RetirementImpactStatus::Unverified
    } else if counts.ambiguous > 0 {
        RetirementImpactStatus::Ambiguous
    } else if counts.impacts > 0 {
        RetirementImpactStatus::Impacted
    } else if complete {
        RetirementImpactStatus::NoImpactWithinVerifiedScope
    } else {
        RetirementImpactStatus::Incomplete
    }
}

#[cfg_attr(flux, flux::sig(fn(status: RetirementImpactStatus[@state], impacts: usize, ambiguous: usize, unresolved: usize, unverified: usize) -> bool[
    state == 1 && impacts == 0 && ambiguous == 0 && unresolved == 0 && unverified == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(absence => ensures
    absence == match status {
        RetirementImpactStatus::NoImpactWithinVerifiedScope =>
            impacts == 0 && ambiguous == 0 && unresolved == 0 && unverified == 0,
        _ => false,
    },
))]
pub(super) fn absence_asserted(
    status: RetirementImpactStatus,
    impacts: usize,
    ambiguous: usize,
    unresolved: usize,
    unverified: usize,
) -> bool {
    match status {
        RetirementImpactStatus::NoImpactWithinVerifiedScope => {
            impacts == 0 && ambiguous == 0 && unresolved == 0 && unverified == 0
        }
        RetirementImpactStatus::Impacted
        | RetirementImpactStatus::Incomplete
        | RetirementImpactStatus::Unresolved
        | RetirementImpactStatus::Unverified
        | RetirementImpactStatus::Ambiguous
        | RetirementImpactStatus::Unmapped => false,
    }
}

#[cfg(inventory_verus)]
use vstd::prelude::*;
use inventory_core::inventory::{TagCoverage, TagSource};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProvenancedObservation<T> {
    pub observation: T,
    pub source: TagSource,
    pub coverage: TagCoverage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceSelection {
    Listing,
    Dedicated,
    RejectListingSource,
    RejectDedicatedSource,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceDecision {
    Publish,
    Deny,
    Preserve,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TagReconciliation<T> {
    Published(T),
    Denied(T),
    Preserved(T),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (listing_source == TagSource::Inline
        && dedicated_source == TagSource::Dedicated
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms))
))]
pub(crate) fn dedicated_supersedes_in_sweep(
    listing_source: TagSource,
    dedicated_source: TagSource,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> bool {
    listing_source == TagSource::Inline
        && dedicated_source == TagSource::Dedicated
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (listing_source != TagSource::Inline) ==> result == EvidenceSelection::RejectListingSource,
    (listing_source == TagSource::Inline && dedicated_source == None) ==>
        result == EvidenceSelection::Listing,
    (listing_source == TagSource::Inline && dedicated_source == Some(TagSource::Inline)) ==>
        result == EvidenceSelection::RejectDedicatedSource,
    (listing_source == TagSource::Inline && dedicated_source == Some(TagSource::Dedicated)
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)) ==>
        result == EvidenceSelection::Dedicated,
    (listing_source == TagSource::Inline && dedicated_source == Some(TagSource::Dedicated)
        && !(same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)) ==>
        result == EvidenceSelection::Listing,
))]
pub(crate) fn select_evidence_in_sweep(
    listing_source: TagSource,
    dedicated_source: Option<TagSource>,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> EvidenceSelection {
    if listing_source != TagSource::Inline {
        return EvidenceSelection::RejectListingSource;
    }
    match dedicated_source {
        None => EvidenceSelection::Listing,
        Some(TagSource::Dedicated) => {
            if dedicated_supersedes_in_sweep(
                listing_source,
                TagSource::Dedicated,
                same_sweep,
                listing_observed_at_ms,
                dedicated_observed_at_ms,
            ) {
                EvidenceSelection::Dedicated
            } else {
                EvidenceSelection::Listing
            }
        }
        Some(_) => EvidenceSelection::RejectDedicatedSource,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (coverage == TagCoverage::Complete) ==> result == EvidenceDecision::Publish,
    (coverage == TagCoverage::Partial) ==> result == EvidenceDecision::Preserve,
    (coverage == TagCoverage::Failed) ==> result == EvidenceDecision::Deny,
    (coverage == TagCoverage::Unobserved) ==> result == EvidenceDecision::Deny,
))]
pub(crate) fn evidence_decision(coverage: TagCoverage) -> EvidenceDecision {
    match coverage {
        TagCoverage::Complete => EvidenceDecision::Publish,
        TagCoverage::Partial => EvidenceDecision::Preserve,
        TagCoverage::Failed | TagCoverage::Unobserved => EvidenceDecision::Deny,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match evidence_decision(selected.coverage) {
        EvidenceDecision::Publish =>
            result is Published && result->Published_0 == selected.observation,
        EvidenceDecision::Deny =>
            result is Denied && result->Denied_0 == selected.observation,
        EvidenceDecision::Preserve => match previous {
            Some(previous) =>
                if previous.source == TagSource::Inline
                    && previous.coverage == TagCoverage::Complete
                {
                    result is Preserved && result->Preserved_0 == previous.observation
                } else {
                    result is Denied && result->Denied_0 == selected.observation
                },
            None => result is Denied && result->Denied_0 == selected.observation,
        },
    }
))]
pub(crate) fn reconcile_observation<T>(
    selected: ProvenancedObservation<T>,
    previous: Option<ProvenancedObservation<T>>,
) -> TagReconciliation<T> {
    let decision = evidence_decision(selected.coverage);
    match decision {
        EvidenceDecision::Publish => TagReconciliation::Published(selected.observation),
        EvidenceDecision::Deny => TagReconciliation::Denied(selected.observation),
        EvidenceDecision::Preserve => match previous {
            Some(previous)
                if previous.source == TagSource::Inline
                    && previous.coverage == TagCoverage::Complete =>
            {
                TagReconciliation::Preserved(previous.observation)
            }
            _ => TagReconciliation::Denied(selected.observation),
        },
    }
}

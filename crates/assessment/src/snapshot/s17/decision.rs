#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagProvenance {
    Listing,
    Dedicated,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct ProvenancedObservation<T> {
    pub(crate) observation: T,
    pub(crate) provenance: TagProvenance,
    pub(crate) coverage: EvidenceCoverage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagReconciliation<T> {
    Published(T),
    Preserved(T),
    Denied(T),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Listing,
    Dedicated,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn provenance(source: Source) -> TagProvenance {
    match source {
        Source::Listing => TagProvenance::Listing,
        Source::Dedicated => TagProvenance::Dedicated,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceSelection {
    #[cfg_attr(flux, flux::variant(EvidenceSelection[0]))]
    Listing,
    #[cfg_attr(flux, flux::variant(EvidenceSelection[1]))]
    Dedicated,
    #[cfg_attr(flux, flux::variant(EvidenceSelection[2]))]
    RejectListingSource,
    #[cfg_attr(flux, flux::variant(EvidenceSelection[3]))]
    RejectDedicatedSource,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> EvidenceSelection[
    if !listing_inline { 2 }
    else if !dedicated_present { 0 }
    else if !dedicated_source { 3 }
    else if listing_inline && dedicated_present && dedicated_source
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms) { 1 }
    else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_spec(selection => ensures
    (selection == EvidenceSelection::Listing)
        == (listing_inline
            && (!dedicated_present
                || (dedicated_source
                    && !same_sweep
                    && dedicated_observed_at_ms <= listing_observed_at_ms))),
    (selection == EvidenceSelection::Dedicated)
        == (listing_inline
            && dedicated_present
            && dedicated_source
            && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)),
    (selection == EvidenceSelection::RejectListingSource) == !listing_inline,
    (selection == EvidenceSelection::RejectDedicatedSource)
        == (listing_inline && dedicated_present && !dedicated_source),
))]
pub(crate) fn select_evidence_in_sweep(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> EvidenceSelection {
    if !listing_inline {
        EvidenceSelection::RejectListingSource
    } else if !dedicated_present {
        EvidenceSelection::Listing
    } else if !dedicated_source {
        EvidenceSelection::RejectDedicatedSource
    } else if dedicated_supersedes_in_sweep(
        listing_inline,
        dedicated_present,
        dedicated_source,
        same_sweep,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    ) {
        EvidenceSelection::Dedicated
    } else {
        EvidenceSelection::Listing
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(supersedes => ensures
    supersedes == (
        listing_inline && dedicated_present && dedicated_source
            && (same_sweep
                || (dedicated_observed_at_ms as int) > (listing_observed_at_ms as int))
    ),
))]
#[cfg_attr(flux, flux::sig(fn(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> bool[
    listing_inline && dedicated_present && dedicated_source
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)
]))]
pub(crate) fn dedicated_supersedes_in_sweep(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> bool {
    listing_inline
        && dedicated_present
        && dedicated_source
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceDecision {
    Publish,
    Preserve,
    Deny,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == EvidenceDecision::Publish) == (coverage == EvidenceCoverage::Complete),
    (result == EvidenceDecision::Preserve) == (coverage == EvidenceCoverage::Partial),
    (result == EvidenceDecision::Deny)
        == (coverage == EvidenceCoverage::Failed || coverage == EvidenceCoverage::Unobserved),
))]
pub(crate) fn evidence_decision(coverage: EvidenceCoverage) -> EvidenceDecision {
    match coverage {
        EvidenceCoverage::Complete => EvidenceDecision::Publish,
        EvidenceCoverage::Partial => EvidenceDecision::Preserve,
        EvidenceCoverage::Failed | EvidenceCoverage::Unobserved => EvidenceDecision::Deny,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Published) == (coverage == EvidenceCoverage::Complete),
    (result is Preserved) == (
        coverage == EvidenceCoverage::Partial
            && match listing {
                Some(previous) => previous.provenance == TagProvenance::Listing
                    && previous.coverage == EvidenceCoverage::Complete,
                None => false,
            }
    ),
    (result is Denied) == (
        coverage == EvidenceCoverage::Failed
            || coverage == EvidenceCoverage::Unobserved
            || (coverage == EvidenceCoverage::Partial
                && match listing {
                    Some(previous) => previous.provenance != TagProvenance::Listing
                        || previous.coverage != EvidenceCoverage::Complete,
                    None => true,
                })
    ),
    (result is Published) ==> match result {
        TagReconciliation::Published(value) => value == selected.observation,
        _ => false,
    },
    (result is Preserved) ==> match result {
        TagReconciliation::Preserved(value) => match listing {
            Some(previous) => value == previous.observation
                && previous.provenance == TagProvenance::Listing
                && previous.coverage == EvidenceCoverage::Complete,
            None => false,
        },
        _ => false,
    },
    (result is Denied) ==> match result {
        TagReconciliation::Denied(value) => value == selected.observation,
        _ => false,
    },
    (coverage == EvidenceCoverage::Failed || coverage == EvidenceCoverage::Unobserved)
        ==> (result is Denied),
))]
pub(crate) fn reconcile_observation<T>(
    selected: ProvenancedObservation<T>,
    coverage: EvidenceCoverage,
    listing: Option<ProvenancedObservation<T>>,
) -> TagReconciliation<T> {
    match evidence_decision(coverage) {
        EvidenceDecision::Publish => TagReconciliation::Published(selected.observation),
        EvidenceDecision::Preserve => match listing {
            Some(ProvenancedObservation {
                observation,
                provenance: TagProvenance::Listing,
                coverage: EvidenceCoverage::Complete,
            }) => TagReconciliation::Preserved(observation),
            Some(_) | None => TagReconciliation::Denied(selected.observation),
        },
        EvidenceDecision::Deny => TagReconciliation::Denied(selected.observation),
    }
}

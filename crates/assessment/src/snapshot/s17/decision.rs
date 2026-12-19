#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{ProvenancedObservation, TagProvenance, TagReconciliation};
use inventory_core::inventory::TagCoverage;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceSelection {
    Listing,
    Dedicated,
    RejectListingSource,
    RejectDedicatedSource,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(selection => ensures
    (selection == EvidenceSelection::Listing)
        == (listing_inline
            && (!dedicated_present
                || (dedicated_source && dedicated_observed_at_ms < listing_observed_at_ms))),
    (selection == EvidenceSelection::Dedicated)
        == (listing_inline
            && dedicated_present
            && dedicated_source
            && dedicated_observed_at_ms >= listing_observed_at_ms),
    (selection == EvidenceSelection::RejectListingSource)
        == !listing_inline,
    (selection == EvidenceSelection::RejectDedicatedSource)
        == (listing_inline && dedicated_present && !dedicated_source),
))]
pub(crate) fn select_evidence(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> EvidenceSelection {
    if !listing_inline {
        EvidenceSelection::RejectListingSource
    } else if !dedicated_present {
        EvidenceSelection::Listing
    } else if !dedicated_source {
        EvidenceSelection::RejectDedicatedSource
    } else if dedicated_supersedes(
        listing_inline,
        dedicated_present,
        dedicated_source,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    ) {
        EvidenceSelection::Dedicated
    } else {
        EvidenceSelection::Listing
    }
}

#[cfg_attr(flux, flux::sig(fn(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> bool[
    listing_inline
        && dedicated_present
        && dedicated_source
        && dedicated_observed_at_ms >= listing_observed_at_ms
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(supersedes => ensures
    supersedes == (
        listing_inline
            && dedicated_present
            && dedicated_source
            && (dedicated_observed_at_ms as int) >= (listing_observed_at_ms as int)
    ),
))]
pub(crate) fn dedicated_supersedes(
    listing_inline: bool,
    dedicated_present: bool,
    dedicated_source: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> bool {
    listing_inline
        && dedicated_present
        && dedicated_source
        && dedicated_observed_at_ms >= listing_observed_at_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagEvidence {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvidenceDecision {
    Publish,
    Preserve,
    Deny,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == TagEvidence::Complete) == (coverage == TagCoverage::Complete),
    (result == TagEvidence::Partial) == (coverage == TagCoverage::Partial),
    (result == TagEvidence::Failed) == (coverage == TagCoverage::Failed),
    (result == TagEvidence::Unobserved) == (coverage == TagCoverage::Unobserved),
))]
pub(crate) fn tag_evidence(coverage: TagCoverage) -> TagEvidence {
    match coverage {
        TagCoverage::Complete => TagEvidence::Complete,
        TagCoverage::Partial => TagEvidence::Partial,
        TagCoverage::Failed => TagEvidence::Failed,
        TagCoverage::Unobserved => TagEvidence::Unobserved,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Published) == (coverage == TagCoverage::Complete),
    (result is Preserved) == (
        coverage == TagCoverage::Partial
            && match listing {
                Some(previous) => previous.provenance == TagProvenance::Listing
                    && previous.coverage == TagCoverage::Complete,
                None => false,
            }
    ),
    (result is Denied) == (
        coverage == TagCoverage::Failed
            || coverage == TagCoverage::Unobserved
            || (coverage == TagCoverage::Partial
                && match listing {
                Some(previous) => previous.provenance != TagProvenance::Listing
                    || previous.coverage != TagCoverage::Complete,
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
                && previous.coverage == TagCoverage::Complete,
            None => false,
        },
        _ => false,
    },
    (result is Denied) ==> match result {
        TagReconciliation::Denied(value) => value == selected.observation,
        _ => false,
    },
    (coverage == TagCoverage::Failed || coverage == TagCoverage::Unobserved)
        ==> (result is Denied),
))]
pub(crate) fn reconcile_observation<T>(
    selected: ProvenancedObservation<T>,
    coverage: TagCoverage,
    listing: Option<ProvenancedObservation<T>>,
) -> TagReconciliation<T> {
    match evidence_decision(tag_evidence(coverage)) {
        EvidenceDecision::Publish => TagReconciliation::Published(selected.observation),
        EvidenceDecision::Preserve => match listing {
            Some(ProvenancedObservation {
                observation,
                provenance: TagProvenance::Listing,
                coverage: TagCoverage::Complete,
            }) => TagReconciliation::Preserved(observation),
            Some(_) | None => TagReconciliation::Denied(selected.observation),
        },
        EvidenceDecision::Deny => TagReconciliation::Denied(selected.observation),
    }
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == EvidenceDecision::Publish) == (evidence == TagEvidence::Complete),
    (result == EvidenceDecision::Preserve) == (evidence == TagEvidence::Partial),
    (result == EvidenceDecision::Deny)
        == (evidence == TagEvidence::Failed || evidence == TagEvidence::Unobserved),
))]
pub(crate) fn evidence_decision(evidence: TagEvidence) -> EvidenceDecision {
    match evidence {
        TagEvidence::Complete => EvidenceDecision::Publish,
        TagEvidence::Partial => EvidenceDecision::Preserve,
        TagEvidence::Failed | TagEvidence::Unobserved => EvidenceDecision::Deny,
    }
}


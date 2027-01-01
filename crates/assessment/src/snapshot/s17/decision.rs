use super::kernel;
#[cfg(any(test, kani))]
pub(crate) use super::kernel::EvidenceDecision;
pub(crate) use super::kernel::{EvidenceSelection, TagReconciliation};
use inventory_core::inventory::{TagCoverage, TagSource};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProvenancedObservation<T> {
    pub observation: T,
    pub source: TagSource,
    pub coverage: TagCoverage,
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
    kernel::dedicated_supersedes_in_sweep(
        listing_source == TagSource::Inline,
        dedicated_source == TagSource::Dedicated,
        same_sweep,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    )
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
    let dedicated_is_dedicated = dedicated_source.map(|source| source == TagSource::Dedicated);
    kernel::select_evidence_in_sweep(
        listing_source == TagSource::Inline,
        dedicated_is_dedicated,
        same_sweep,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    )
}

#[cfg(any(test, kani))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (coverage == TagCoverage::Complete) ==> result == EvidenceDecision::Publish,
    (coverage == TagCoverage::Partial) ==> result == EvidenceDecision::Preserve,
    (coverage == TagCoverage::Failed) ==> result == EvidenceDecision::Deny,
    (coverage == TagCoverage::Unobserved) ==> result == EvidenceDecision::Deny,
))]
pub(crate) fn evidence_decision(coverage: TagCoverage) -> EvidenceDecision {
    kernel::evidence_decision(
        coverage == TagCoverage::Complete,
        coverage == TagCoverage::Partial,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match selected.coverage {
        TagCoverage::Complete => match result {
            TagReconciliation::Published(value) => value == selected.observation,
            _ => false,
        },
        TagCoverage::Partial => match previous {
            Some(previous) =>
                if previous.source == TagSource::Inline
                    && previous.coverage == TagCoverage::Complete
                {
                    match result {
                        TagReconciliation::Preserved(value) => value == previous.observation,
                        _ => false,
                    }
                } else {
                    match result {
                        TagReconciliation::Denied(value) => value == selected.observation,
                        _ => false,
                    }
                },
            None => match result {
                TagReconciliation::Denied(value) => value == selected.observation,
                _ => false,
            },
        },
        _ => match result {
            TagReconciliation::Denied(value) => value == selected.observation,
            _ => false,
        },
    }
))]
pub(crate) fn reconcile_observation<T>(
    selected: ProvenancedObservation<T>,
    previous: Option<ProvenancedObservation<T>>,
) -> TagReconciliation<T> {
    let selected_complete = selected.coverage == TagCoverage::Complete;
    let selected_partial = selected.coverage == TagCoverage::Partial;
    let (previous_observation, previous_inline, previous_complete) = match previous {
        Some(present_previous) => {
            let inline = present_previous.source == TagSource::Inline;
            let complete = present_previous.coverage == TagCoverage::Complete;
            (Some(present_previous.observation), inline, complete)
        }
        None => (None, false, false),
    };
    kernel::reconcile_observation(
        selected.observation,
        selected_complete,
        selected_partial,
        previous_observation,
        previous_inline,
        previous_complete,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_sources_and_coverage_drive_kernel_decisions() {
        assert_eq!(
            select_evidence_in_sweep(
                TagSource::Inline,
                Some(TagSource::Dedicated),
                true,
                500,
                500,
            ),
            EvidenceSelection::Dedicated
        );
        assert_eq!(
            select_evidence_in_sweep(
                TagSource::Inline,
                Some(TagSource::Dedicated),
                false,
                500,
                500,
            ),
            EvidenceSelection::Listing
        );
        assert_eq!(
            select_evidence_in_sweep(TagSource::Inline, Some(TagSource::Inline), true, 100, 900,),
            EvidenceSelection::RejectDedicatedSource
        );
        assert_eq!(
            evidence_decision(TagCoverage::Complete),
            EvidenceDecision::Publish
        );
        assert_eq!(
            evidence_decision(TagCoverage::Partial),
            EvidenceDecision::Preserve
        );
        assert_eq!(
            evidence_decision(TagCoverage::Failed),
            EvidenceDecision::Deny
        );
        assert_eq!(
            evidence_decision(TagCoverage::Unobserved),
            EvidenceDecision::Deny
        );
    }

    #[test]
    fn partial_adapter_requires_a_complete_inline_previous_observation() {
        let selected = ProvenancedObservation {
            observation: 1,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Partial,
        };
        let complete_inline = ProvenancedObservation {
            observation: 2,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        };
        assert_eq!(
            reconcile_observation(selected, Some(complete_inline)),
            TagReconciliation::Preserved(2)
        );

        let complete_dedicated = ProvenancedObservation {
            source: TagSource::Dedicated,
            ..complete_inline
        };
        assert_eq!(
            reconcile_observation(selected, Some(complete_dedicated)),
            TagReconciliation::Denied(1)
        );
        let partial_inline = ProvenancedObservation {
            coverage: TagCoverage::Partial,
            ..complete_inline
        };
        assert_eq!(
            reconcile_observation(selected, Some(partial_inline)),
            TagReconciliation::Denied(1)
        );
        assert_eq!(
            reconcile_observation(selected, None),
            TagReconciliation::Denied(1)
        );
    }
}

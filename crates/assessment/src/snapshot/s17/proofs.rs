use super::decision::{
    self, EvidenceDecision, EvidenceSelection, ProvenancedObservation, TagReconciliation,
};
use inventory_core::inventory::{TagCoverage, TagSource};

#[kani::proof]
#[kani::unwind(8)]
fn dedicated_precedence_is_limited_by_freshness_and_source() {
    let listing_observed_at_ms: i64 = kani::any();
    let dedicated_observed_at_ms: i64 = kani::any();
    let same_sweep: bool = kani::any();
    let selection = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Dedicated),
        same_sweep,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    );
    let fresh_dedicated = same_sweep || dedicated_observed_at_ms > listing_observed_at_ms;
    assert_eq!(selection == EvidenceSelection::Dedicated, fresh_dedicated);
    assert_eq!(selection == EvidenceSelection::Listing, !fresh_dedicated);
    kani::cover!(fresh_dedicated, "dedicated tags supersede listing");
    kani::cover!(
        !fresh_dedicated && dedicated_observed_at_ms == listing_observed_at_ms,
        "equal-time dedicated evidence loses across sweeps"
    );
}

#[kani::proof]
fn source_mismatches_are_explicit_rejections() {
    let dedicated = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Inline),
        true,
        100,
        900,
    );
    assert_eq!(dedicated, EvidenceSelection::RejectDedicatedSource);
    let listing = decision::select_evidence_in_sweep(
        TagSource::Dedicated,
        Some(TagSource::Dedicated),
        true,
        100,
        900,
    );
    assert_eq!(listing, EvidenceSelection::RejectListingSource);
}

#[kani::proof]
fn coverage_decision_table_is_exact() {
    assert_eq!(
        decision::evidence_decision(TagCoverage::Complete),
        EvidenceDecision::Publish
    );
    assert_eq!(
        decision::evidence_decision(TagCoverage::Partial),
        EvidenceDecision::Preserve
    );
    assert_eq!(
        decision::evidence_decision(TagCoverage::Failed),
        EvidenceDecision::Deny
    );
    assert_eq!(
        decision::evidence_decision(TagCoverage::Unobserved),
        EvidenceDecision::Deny
    );
}

#[kani::proof]
fn reconciliation_preserves_failure_and_recovers_with_complete_evidence() {
    let previous = ProvenancedObservation {
        observation: (),
        source: TagSource::Inline,
        coverage: TagCoverage::Complete,
    };
    let accepted = ProvenancedObservation {
        observation: (),
        source: TagSource::Dedicated,
        coverage: TagCoverage::Complete,
    };
    assert!(matches!(
        decision::reconcile_observation(accepted, Some(previous)),
        TagReconciliation::Published(())
    ));

    let failed = ProvenancedObservation {
        observation: (),
        source: TagSource::Dedicated,
        coverage: TagCoverage::Failed,
    };
    assert!(matches!(
        decision::reconcile_observation(failed, Some(previous)),
        TagReconciliation::Denied(())
    ));

    assert!(matches!(
        decision::reconcile_observation(accepted, Some(previous)),
        TagReconciliation::Published(())
    ));
}

#[kani::proof]
fn omitted_detail_is_not_an_empty_complete_publication() {
    let omitted = ProvenancedObservation {
        observation: (),
        source: TagSource::Dedicated,
        coverage: TagCoverage::Unobserved,
    };
    assert!(matches!(
        decision::reconcile_observation(omitted, None),
        TagReconciliation::Denied(())
    ));
}

#[kani::proof]
fn partial_requires_a_complete_inline_prior() {
    let selected = ProvenancedObservation {
        observation: (),
        source: TagSource::Inline,
        coverage: TagCoverage::Partial,
    };
    assert!(matches!(
        decision::reconcile_observation(selected, None),
        TagReconciliation::Denied(())
    ));
    let wrong_prior = ProvenancedObservation {
        observation: (),
        source: TagSource::Dedicated,
        coverage: TagCoverage::Complete,
    };
    assert!(matches!(
        decision::reconcile_observation(selected, Some(wrong_prior)),
        TagReconciliation::Denied(())
    ));
    let prior = ProvenancedObservation {
        observation: (),
        source: TagSource::Inline,
        coverage: TagCoverage::Complete,
    };
    assert!(matches!(
        decision::reconcile_observation(selected, Some(prior)),
        TagReconciliation::Preserved(())
    ));
}

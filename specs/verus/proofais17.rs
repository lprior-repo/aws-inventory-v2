#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/snapshot/s17/decision.rs"]
mod decision;

use decision::{EvidenceDecision, EvidenceSelection, ProvenancedObservation, TagReconciliation};
use inventory_core::inventory::{TagCoverage, TagObservation, TagSource};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
fn dedicated_same_sweep_supersedes_listing_regardless_of_freshness(
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Dedicated,
{
    let selection = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Dedicated),
        true,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    );
    assert(selection == EvidenceSelection::Dedicated);
    selection
}

fn dedicated_equal_time_supersedes_listing_within_same_sweep() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Dedicated,
{
    let selection = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Dedicated),
        true,
        500,
        500,
    );
    assert(selection == EvidenceSelection::Dedicated);
    selection
}

fn equal_time_across_sweeps_keeps_the_listing() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Listing,
{
    let selection = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Dedicated),
        false,
        500,
        500,
    );
    assert(selection == EvidenceSelection::Listing);
    selection
}

fn dedicated_strictly_fresher_supersedes_listing_across_sweeps() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Dedicated,
{
    let selection = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Dedicated),
        false,
        500,
        501,
    );
    assert(selection == EvidenceSelection::Dedicated);
    selection
}

fn stale_dedicated_loses_to_fresher_listing_across_sweeps() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Listing,
{
    let selection = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Dedicated),
        false,
        501,
        500,
    );
    assert(selection == EvidenceSelection::Listing);
    selection
}

fn source_mismatches_are_explicit_rejections() {
    let rejected = decision::select_evidence_in_sweep(
        TagSource::Inline,
        Some(TagSource::Inline),
        true,
        100,
        900,
    );
    assert(rejected == EvidenceSelection::RejectDedicatedSource);
    let listing_rejected = decision::select_evidence_in_sweep(
        TagSource::Dedicated,
        Some(TagSource::Dedicated),
        true,
        100,
        900,
    );
    assert(listing_rejected == EvidenceSelection::RejectListingSource);
}

fn coverage_decision_table_is_exact() {
    assert(decision::evidence_decision(TagCoverage::Complete) == EvidenceDecision::Publish);
    assert(decision::evidence_decision(TagCoverage::Partial) == EvidenceDecision::Preserve);
    assert(decision::evidence_decision(TagCoverage::Failed) == EvidenceDecision::Deny);
    assert(decision::evidence_decision(TagCoverage::Unobserved) == EvidenceDecision::Deny);
}

fn denial_preserves_failed_signal_after_publication(
    listing: &TagObservation,
    accepted: &TagObservation,
    failed: &TagObservation,
) {
    let published = decision::reconcile_observation(
        ProvenancedObservation {
            observation: accepted,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
        },
        Some(ProvenancedObservation {
            observation: listing,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        }),
    );
    match published {
        TagReconciliation::Published(value) => assert(value == accepted),
        _ => assert(false),
    }

    let denied = decision::reconcile_observation(
        ProvenancedObservation {
            observation: failed,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Failed,
        },
        Some(ProvenancedObservation {
            observation: listing,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        }),
    );
    match denied {
        TagReconciliation::Denied(value) => assert(value == failed),
        _ => assert(false),
    }
}

fn unobserved_detail_is_denied_not_an_empty_publication(
    listing: &TagObservation,
    omitted: &TagObservation,
) {
    let result = decision::reconcile_observation(
        ProvenancedObservation {
            observation: omitted,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Unobserved,
        },
        Some(ProvenancedObservation {
            observation: listing,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        }),
    );
    match result {
        TagReconciliation::Denied(value) => assert(value == omitted),
        _ => assert(false),
    }
}

fn complete_empty_publication_clears_prior_value(
    listing: &TagObservation,
    empty: &TagObservation,
) {
    let result = decision::reconcile_observation(
        ProvenancedObservation {
            observation: empty,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
        },
        Some(ProvenancedObservation {
            observation: listing,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        }),
    );
    match result {
        TagReconciliation::Published(value) => assert(value == empty),
        _ => assert(false),
    }
}

fn partial_requires_complete_inline_prior(
    selected: &TagObservation,
    prior: &TagObservation,
) {
    let without_prior = decision::reconcile_observation(
        ProvenancedObservation {
            observation: selected,
            source: TagSource::Inline,
            coverage: TagCoverage::Partial,
        },
        None,
    );
    match without_prior {
        TagReconciliation::Denied(value) => assert(value == selected),
        _ => assert(false),
    }

    let with_wrong_prior = decision::reconcile_observation(
        ProvenancedObservation {
            observation: selected,
            source: TagSource::Inline,
            coverage: TagCoverage::Partial,
        },
        Some(ProvenancedObservation {
            observation: prior,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
        }),
    );
    match with_wrong_prior {
        TagReconciliation::Denied(value) => assert(value == selected),
        _ => assert(false),
    }

    let preserved = decision::reconcile_observation(
        ProvenancedObservation {
            observation: selected,
            source: TagSource::Inline,
            coverage: TagCoverage::Partial,
        },
        Some(ProvenancedObservation {
            observation: prior,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        }),
    );
    match preserved {
        TagReconciliation::Preserved(value) => assert(value == prior),
        _ => assert(false),
    }
}

fn recovery_publishes_new_complete_observation(
    listing: &TagObservation,
    recovered: &TagObservation,
) {
    let result = decision::reconcile_observation(
        ProvenancedObservation {
            observation: recovered,
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
        },
        Some(ProvenancedObservation {
            observation: listing,
            source: TagSource::Inline,
            coverage: TagCoverage::Complete,
        }),
    );
    match result {
        TagReconciliation::Published(value) => assert(value == recovered),
        _ => assert(false),
    }
}

fn main() {}
}

#[cfg(not(inventory_verus))]
fn main() {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, Tag};

    let resource = ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("aws::ec2::instance").unwrap(),
        id: ResourceId::parse("i-0abc123").unwrap(),
    };
    let listing = TagObservation::new(resource.clone(), TagCoverage::Complete, vec![]).unwrap();
    let accepted = TagObservation::dedicated(
        resource.clone(),
        TagCoverage::Complete,
        vec![],
    )
    .unwrap();
    let failed = TagObservation::dedicated(
        resource.clone(),
        TagCoverage::Failed,
        vec![Tag::new("team", "retained").unwrap()],
    )
    .unwrap();
    let recovered = TagObservation::dedicated(
        resource.clone(),
        TagCoverage::Complete,
        vec![Tag::new("team", "recovered").unwrap()],
    )
    .unwrap();
    let omitted = TagObservation::dedicated(
        resource,
        TagCoverage::Unobserved,
        vec![],
    )
    .unwrap();
    let previous = || ProvenancedObservation {
        observation: &listing,
        source: TagSource::Inline,
        coverage: TagCoverage::Complete,
    };
    let publish = |observation: &TagObservation, coverage| {
        decision::reconcile_observation(
            ProvenancedObservation {
                observation,
                source: TagSource::Dedicated,
                coverage,
            },
            Some(previous()),
        )
    };
    assert!(matches!(publish(&accepted, TagCoverage::Complete), TagReconciliation::Published(value) if std::ptr::eq(value, &accepted)));
    assert!(matches!(publish(&failed, TagCoverage::Failed), TagReconciliation::Denied(value) if std::ptr::eq(value, &failed)));
    assert!(matches!(publish(&recovered, TagCoverage::Complete), TagReconciliation::Published(value) if std::ptr::eq(value, &recovered)));
    assert!(matches!(publish(&omitted, TagCoverage::Unobserved), TagReconciliation::Denied(value) if std::ptr::eq(value, &omitted)));
}

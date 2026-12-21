#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

// Proof boundary: pure S17 decisions over the primitive inputs supplied by the
// native inventory_core adapter. Parsing, storage, I/O, and the adapter's
// TagSource/TagCoverage mapping remain native consumer-test scope.

#[path = "../../crates/assessment/src/snapshot/s17/kernel.rs"]
mod kernel;

use kernel::{EvidenceDecision, EvidenceSelection, TagReconciliation};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn sweep_context_requires_matching_page_and_observed_sweeps() {
    let sweep_bytes = [115u8, 119u8, 101u8, 101u8, 112u8];
    let other_bytes = [111u8, 116u8, 104u8, 101u8, 114u8];
    let sweep: &[u8] = &sweep_bytes;
    let other: &[u8] = &other_bytes;
    proof {
        assert(sweep@[0] == 115u8);
        assert(other@[0] == 111u8);
        assert(sweep@ != other@);
    }
    let matching_page = kernel::sweep_context_matches(sweep, sweep, None);
    assert(matching_page);
    let matching_observed = kernel::sweep_context_matches(sweep, sweep, Some(sweep));
    assert(matching_observed);
    let mismatched_page = kernel::sweep_context_matches(sweep, other, None);
    assert(!mismatched_page);
    let mismatched_observed = kernel::sweep_context_matches(sweep, sweep, Some(other));
    assert(!mismatched_observed);
    let mismatched_both = kernel::sweep_context_matches(sweep, other, Some(other));
    assert(!mismatched_both);
}

fn absent_dedicated_keeps_the_listing() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Listing,
{
    let selection = kernel::select_evidence_in_sweep(true, None, true, 100, 0);
    assert(selection == EvidenceSelection::Listing);
    selection
}

fn dedicated_same_sweep_supersedes_listing_regardless_of_freshness(
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Dedicated,
{
    let selection = kernel::select_evidence_in_sweep(
        true,
        Some(true),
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
    let selection = kernel::select_evidence_in_sweep(true, Some(true), true, 500, 500);
    assert(selection == EvidenceSelection::Dedicated);
    selection
}

fn equal_time_across_sweeps_keeps_the_listing() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Listing,
{
    let selection = kernel::select_evidence_in_sweep(true, Some(true), false, 500, 500);
    assert(selection == EvidenceSelection::Listing);
    selection
}

fn dedicated_strictly_fresher_supersedes_listing_across_sweeps() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Dedicated,
{
    let selection = kernel::select_evidence_in_sweep(true, Some(true), false, 500, 501);
    assert(selection == EvidenceSelection::Dedicated);
    selection
}

fn stale_dedicated_loses_to_fresher_listing_across_sweeps() -> (selection: EvidenceSelection)
    ensures
        selection == EvidenceSelection::Listing,
{
    let selection = kernel::select_evidence_in_sweep(true, Some(true), false, 501, 500);
    assert(selection == EvidenceSelection::Listing);
    selection
}

fn source_mismatches_are_explicit_rejections() {
    let rejected = kernel::select_evidence_in_sweep(true, Some(false), true, 100, 900);
    assert(rejected == EvidenceSelection::RejectDedicatedSource);
    let listing_rejected = kernel::select_evidence_in_sweep(false, Some(true), true, 100, 900);
    assert(listing_rejected == EvidenceSelection::RejectListingSource);
}

fn coverage_decision_table_is_exact() {
    let complete = kernel::evidence_decision(true, false);
    assert(complete == EvidenceDecision::Publish);
    let partial = kernel::evidence_decision(false, true);
    assert(partial == EvidenceDecision::Preserve);
    let denied = kernel::evidence_decision(false, false);
    assert(denied == EvidenceDecision::Deny);
}

fn denial_preserves_failed_signal_after_publication() {
    let published = kernel::reconcile_observation(1, true, false, Some(0), true, true);
    match published {
        TagReconciliation::Published(value) => assert(value == 1),
        _ => assert(false),
    }

    let denied = kernel::reconcile_observation(2, false, false, Some(0), true, true);
    match denied {
        TagReconciliation::Denied(value) => assert(value == 2),
        _ => assert(false),
    }
}

fn unobserved_detail_is_denied_not_an_empty_publication() {
    let result = kernel::reconcile_observation(1, false, false, Some(0), true, true);
    match result {
        TagReconciliation::Denied(value) => assert(value == 1),
        _ => assert(false),
    }
}

fn complete_empty_publication_clears_prior_value() {
    let result = kernel::reconcile_observation(1, true, false, Some(0), true, true);
    match result {
        TagReconciliation::Published(value) => assert(value == 1),
        _ => assert(false),
    }
}

fn partial_requires_complete_inline_prior() {
    let without_prior = kernel::reconcile_observation(1, false, true, None, false, false);
    match without_prior {
        TagReconciliation::Denied(value) => assert(value == 1),
        _ => assert(false),
    }

    let with_wrong_prior = kernel::reconcile_observation(1, false, true, Some(2), false, true);
    match with_wrong_prior {
        TagReconciliation::Denied(value) => assert(value == 1),
        _ => assert(false),
    }

    let partial_inline = kernel::reconcile_observation(1, false, true, Some(2), true, false);
    match partial_inline {
        TagReconciliation::Denied(value) => assert(value == 1),
        _ => assert(false),
    }

    let preserved = kernel::reconcile_observation(1, false, true, Some(2), true, true);
    match preserved {
        TagReconciliation::Preserved(value) => assert(value == 2),
        _ => assert(false),
    }
}

fn recovery_publishes_new_complete_observation() {
    let result = kernel::reconcile_observation(2, true, false, Some(1), true, true);
    match result {
        TagReconciliation::Published(value) => assert(value == 2),
        _ => assert(false),
    }
}

fn main() {
}

} // verus!
#[cfg(not(inventory_verus))]
fn main() {
    let sweep: &[u8] = b"sweep";
    let other: &[u8] = b"other";
    assert!(kernel::sweep_context_matches(sweep, sweep, None));
    assert!(!kernel::sweep_context_matches(sweep, sweep, Some(other)));
    assert_eq!(
        kernel::select_evidence_in_sweep(true, Some(true), true, 500, 500),
        EvidenceSelection::Dedicated
    );
    assert_eq!(
        kernel::select_evidence_in_sweep(true, Some(true), false, 500, 500),
        EvidenceSelection::Listing
    );
    assert_eq!(
        kernel::evidence_decision(true, false),
        EvidenceDecision::Publish
    );
    assert_eq!(
        kernel::evidence_decision(false, true),
        EvidenceDecision::Preserve
    );
    assert_eq!(
        kernel::evidence_decision(false, false),
        EvidenceDecision::Deny
    );
    assert!(matches!(
        kernel::reconcile_observation(1, false, true, Some(2), true, true),
        TagReconciliation::Preserved(2)
    ));
    assert!(matches!(
        kernel::reconcile_observation(1, false, true, Some(2), false, true),
        TagReconciliation::Denied(1)
    ));
}

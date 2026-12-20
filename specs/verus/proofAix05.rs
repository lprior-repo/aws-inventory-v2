//! Production-linked proofs for the portable CLI/desktop publication decision.
//!
//! This harness includes the real decision module, not a copy. Runtime consumer
//! coverage lives in crates/assessment/tests/aix05.rs and the cross-consumer
//! integration test; the desktop render path is covered by cmdb-ui's App tests.
#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/experience/x05/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
use production_decision::*;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn failed_tag_read_is_visible_and_not_verified() {
    let failed = tag_evidence_visibility(Some(PortableTagCoverage::Failed));
    assert(failed == TagEvidenceVisibility::FailedVisible);
    let failed_visible = failed_tag_read_visible(failed);
    assert(failed_visible);
    let verified_visible = failed_tag_read_visible(TagEvidenceVisibility::Verified);
    assert(!verified_visible);
    let incomplete_visible = failed_tag_read_visible(TagEvidenceVisibility::Incomplete);
    assert(!incomplete_visible);
    let unobserved_visible = failed_tag_read_visible(TagEvidenceVisibility::Unobserved);
    assert(!unobserved_visible);
}

fn either_failed_observation_dominates_the_merge() {
    let complete = merge_tag_evidence(None, TagEvidenceVisibility::Verified);
    assert(complete == TagEvidenceVisibility::Verified);
    let later_failure = merge_tag_evidence(Some(complete), TagEvidenceVisibility::FailedVisible);
    assert(later_failure == TagEvidenceVisibility::FailedVisible);
    let earlier_failure = merge_tag_evidence(
        Some(TagEvidenceVisibility::FailedVisible),
        TagEvidenceVisibility::Verified,
    );
    assert(earlier_failure == TagEvidenceVisibility::FailedVisible);
}

fn consumer_count_parity_checks_every_denominator() {
    let counts = BoundaryCounts { deployed: 3, excluded: 2, unclassified: 1, unreadable: 1 };
    let parity = desktop_counts_match_cli(counts, counts);
    assert(parity);
    let changed = BoundaryCounts { deployed: 2, excluded: 2, unclassified: 1, unreadable: 1 };
    let mismatch = desktop_counts_match_cli(counts, changed);
    assert(!mismatch);
}

fn publication_rejects_failure_mismatch_and_invalid_input() {
    let counts = BoundaryCounts { deployed: 3, excluded: 2, unclassified: 1, unreadable: 1 };
    let accepted = portable_publication_decision(
        true,
        counts,
        counts,
        TagEvidenceVisibility::Verified,
    );
    assert(accepted == PortablePublication::Replace);
    let changed = BoundaryCounts { deployed: 2, excluded: 2, unclassified: 1, unreadable: 1 };
    let mismatched = portable_publication_decision(
        true,
        counts,
        changed,
        TagEvidenceVisibility::Verified,
    );
    assert(mismatched == PortablePublication::RejectCountMismatch);
    let invalid = portable_publication_decision(
        false,
        counts,
        counts,
        TagEvidenceVisibility::Verified,
    );
    assert(invalid == PortablePublication::RejectInvalidInput);
    let failed_tags = portable_publication_decision(
        true,
        counts,
        counts,
        TagEvidenceVisibility::FailedVisible,
    );
    assert(failed_tags == PortablePublication::RejectTagEvidence);
}

fn main() {
}

} // verus!
#[cfg(not(inventory_verus))]
fn main() {}

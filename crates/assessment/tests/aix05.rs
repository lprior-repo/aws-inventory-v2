#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::experience::x05::{
    BoundaryCounts, PortablePublication, PortableTagCoverage, TagEvidenceVisibility,
    failed_tag_read_visible, merge_tag_evidence, portable_publication_decision,
    tag_evidence_visibility,
};

#[test]
fn failed_tag_read_is_visible_through_the_public_consumer_api() {
    let visibility = tag_evidence_visibility(Some(PortableTagCoverage::Failed));
    assert_eq!(visibility, TagEvidenceVisibility::FailedVisible);
    assert!(failed_tag_read_visible(visibility));
    assert_ne!(visibility, TagEvidenceVisibility::Verified);
}

#[test]
fn public_tag_observations_aggregate_without_hiding_failure() {
    use TagEvidenceVisibility::{FailedVisible, Incomplete, Unobserved, Verified};

    let complete = merge_tag_evidence(None, Verified);
    assert_eq!(complete, Verified);
    assert_eq!(merge_tag_evidence(Some(complete), Verified), Verified);
    assert_eq!(merge_tag_evidence(Some(complete), Unobserved), Incomplete);
    assert_eq!(merge_tag_evidence(None, Unobserved), Unobserved);
    assert_eq!(
        merge_tag_evidence(Some(complete), FailedVisible),
        FailedVisible
    );
    assert_eq!(
        merge_tag_evidence(Some(FailedVisible), Verified),
        FailedVisible
    );
}

#[test]
fn public_consumer_projections_publish_only_when_valid_and_identical() {
    let counts = BoundaryCounts {
        deployed: 3,
        excluded: 2,
        unclassified: 1,
        unreadable: 1,
    };
    assert_eq!(
        portable_publication_decision(true, counts, counts, TagEvidenceVisibility::Verified),
        PortablePublication::Replace
    );

    let changed = BoundaryCounts {
        deployed: 2,
        ..counts
    };
    assert_eq!(
        portable_publication_decision(true, counts, changed, TagEvidenceVisibility::Verified),
        PortablePublication::RejectCountMismatch
    );
    assert_eq!(
        portable_publication_decision(false, counts, counts, TagEvidenceVisibility::Verified),
        PortablePublication::RejectInvalidInput
    );
    assert_eq!(
        portable_publication_decision(true, counts, counts, TagEvidenceVisibility::FailedVisible),
        PortablePublication::RejectTagEvidence
    );
}

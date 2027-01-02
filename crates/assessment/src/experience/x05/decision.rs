#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortableTagCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagEvidenceVisibility {
    Verified,
    Incomplete,
    FailedVisible,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match coverage {
        Some(PortableTagCoverage::Complete) => TagEvidenceVisibility::Verified,
        Some(PortableTagCoverage::Partial) => TagEvidenceVisibility::Incomplete,
        Some(PortableTagCoverage::Failed) => TagEvidenceVisibility::FailedVisible,
        Some(PortableTagCoverage::Unobserved) | None => TagEvidenceVisibility::Unobserved,
    },
    coverage == Some(PortableTagCoverage::Failed) ==> result == TagEvidenceVisibility::FailedVisible,
    result == TagEvidenceVisibility::Verified ==> coverage == Some(PortableTagCoverage::Complete),
))]
#[must_use]
pub fn tag_evidence_visibility(coverage: Option<PortableTagCoverage>) -> TagEvidenceVisibility {
    match coverage {
        Some(PortableTagCoverage::Complete) => TagEvidenceVisibility::Verified,
        Some(PortableTagCoverage::Partial) => TagEvidenceVisibility::Incomplete,
        Some(PortableTagCoverage::Failed) => TagEvidenceVisibility::FailedVisible,
        Some(PortableTagCoverage::Unobserved) | None => TagEvidenceVisibility::Unobserved,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn failed_tag_read_visible_spec(visibility: TagEvidenceVisibility) -> bool {
        visibility == TagEvidenceVisibility::FailedVisible
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(failed_tag_read_visible_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == failed_tag_read_visible_spec(visibility),
    failed_tag_read_visible_spec(visibility) ==> result,
    result ==> failed_tag_read_visible_spec(visibility),
))]
#[must_use]
pub fn failed_tag_read_visible(visibility: TagEvidenceVisibility) -> bool {
    matches!(visibility, TagEvidenceVisibility::FailedVisible)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    next == TagEvidenceVisibility::FailedVisible ==> result == TagEvidenceVisibility::FailedVisible,
    current == Some(TagEvidenceVisibility::FailedVisible) ==> result == TagEvidenceVisibility::FailedVisible,
    result == TagEvidenceVisibility::FailedVisible ==> current == Some(TagEvidenceVisibility::FailedVisible) || next == TagEvidenceVisibility::FailedVisible,
    current == None ==> result == next,
))]
#[must_use]
pub fn merge_tag_evidence(
    current: Option<TagEvidenceVisibility>,
    next: TagEvidenceVisibility,
) -> TagEvidenceVisibility {
    use TagEvidenceVisibility::{FailedVisible, Incomplete, Unobserved, Verified};
    match (current, next) {
        (None, matched_next) => matched_next,
        (Some(FailedVisible), _) | (_, FailedVisible) => FailedVisible,
        (Some(Unobserved), Unobserved) => Unobserved,
        (Some(Verified), Verified) => Verified,
        _ => Incomplete,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundaryCounts {
    pub deployed: u64,
    pub excluded: u64,
    pub unclassified: u64,
    pub unreadable: u64,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn boundary_counts_equal(cli: BoundaryCounts, desktop: BoundaryCounts) -> bool {
        cli.deployed == desktop.deployed
            && cli.excluded == desktop.excluded
            && cli.unclassified == desktop.unclassified
            && cli.unreadable == desktop.unreadable
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(boundary_counts_equal))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cli.deployed == desktop.deployed
        && cli.excluded == desktop.excluded
        && cli.unclassified == desktop.unclassified
        && cli.unreadable == desktop.unreadable),
    boundary_counts_equal(cli, desktop) ==> result,
    result ==> boundary_counts_equal(cli, desktop),
))]
#[must_use]
pub fn desktop_counts_match_cli(cli: BoundaryCounts, desktop: BoundaryCounts) -> bool {
    cli.deployed == desktop.deployed
        && cli.excluded == desktop.excluded
        && cli.unclassified == desktop.unclassified
        && cli.unreadable == desktop.unreadable
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortablePublication {
    Replace,
    RejectInvalidInput,
    RejectTagEvidence,
    RejectCountMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    !input_valid ==> result == PortablePublication::RejectInvalidInput,
    input_valid && failed_tag_read_visible_spec(tags) ==> result == PortablePublication::RejectTagEvidence,
    input_valid && !failed_tag_read_visible_spec(tags) && !boundary_counts_equal(cli, desktop) ==> result == PortablePublication::RejectCountMismatch,
    input_valid && !failed_tag_read_visible_spec(tags) && boundary_counts_equal(cli, desktop) ==> result == PortablePublication::Replace,
    result == PortablePublication::Replace ==> input_valid && !failed_tag_read_visible_spec(tags) && boundary_counts_equal(cli, desktop),
    result == PortablePublication::RejectTagEvidence ==> input_valid && failed_tag_read_visible_spec(tags),
))]
#[must_use]
pub fn portable_publication_decision(
    input_valid: bool,
    cli: BoundaryCounts,
    desktop: BoundaryCounts,
    tags: TagEvidenceVisibility,
) -> PortablePublication {
    if !input_valid {
        return PortablePublication::RejectInvalidInput;
    }
    if failed_tag_read_visible(tags) {
        return PortablePublication::RejectTagEvidence;
    }
    if !desktop_counts_match_cli(cli, desktop) {
        return PortablePublication::RejectCountMismatch;
    }
    PortablePublication::Replace
}

use super::decision::{self, EvidenceDecision, EvidenceSelection, TagEvidence};
use crate::snapshot::s04::{TagHistory, TagPair};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagSource,
};

fn resource_key(account: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("global")?,
        kind: Kind::parse("AWS::Example::Thing")?,
        id: ResourceId::parse("id")?,
    })
}

fn history<'tags>(
    resource: ResourceKey,
    coverage: TagCoverage,
    source: TagSource,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: Vec<TagPair<'tags>>,
) -> Result<TagHistory<'tags>, crate::snapshot::s04::TagCodecError> {
    TagHistory::new(
        resource,
        coverage,
        source,
        observed_at_ms,
        last_complete_at_ms,
        tags,
    )
}

#[kani::proof]
#[kani::unwind(8)]
fn dedicated_precedence_is_limited_by_freshness_and_source() {
    let listing_inline: bool = kani::any();
    let dedicated_present: bool = kani::any();
    let dedicated_source: bool = kani::any();
    let listing_observed_at_ms: i64 = kani::any();
    let dedicated_observed_at_ms: i64 = kani::any();
    let supersedes = decision::dedicated_supersedes(
        listing_inline,
        dedicated_present,
        dedicated_source,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    );
    let selected = decision::select_evidence(
        listing_inline,
        dedicated_present,
        dedicated_source,
        listing_observed_at_ms,
        dedicated_observed_at_ms,
    );
    let valid_dedicated = listing_inline && dedicated_present && dedicated_source;
    let fresh_dedicated = valid_dedicated && dedicated_observed_at_ms >= listing_observed_at_ms;
    assert_eq!(supersedes, fresh_dedicated);
    assert_eq!(selected == EvidenceSelection::Dedicated, fresh_dedicated);
    assert_eq!(
        selected == EvidenceSelection::Listing,
        listing_inline
            && (!dedicated_present
                || (dedicated_source && dedicated_observed_at_ms < listing_observed_at_ms))
    );
    assert_eq!(
        selected == EvidenceSelection::RejectListingSource,
        !listing_inline
    );
    assert_eq!(
        selected == EvidenceSelection::RejectDedicatedSource,
        listing_inline && dedicated_present && !dedicated_source
    );
    kani::cover!(fresh_dedicated, "dedicated tags supersede listing");
    kani::cover!(
        selected == EvidenceSelection::Listing && dedicated_present && dedicated_source,
        "stale dedicated history does not replace newer inline history"
    );
    kani::cover!(
        fresh_dedicated && dedicated_observed_at_ms == listing_observed_at_ms,
        "dedicated tags supersede inline evidence within one sweep"
    );
    kani::cover!(
        selected == EvidenceSelection::Listing && !dedicated_present,
        "omitted detail preserves listing and is not empty"
    );
    kani::cover!(
        selected == EvidenceSelection::RejectListingSource,
        "invalid listing source is rejected"
    );
    kani::cover!(
        selected == EvidenceSelection::RejectDedicatedSource,
        "invalid dedicated source is rejected"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn complete_replaces_partial_preserves_and_failure_is_denied() {
    let complete = decision::evidence_decision(TagEvidence::Complete);
    assert_eq!(complete, EvidenceDecision::Publish);
    kani::cover!(complete == EvidenceDecision::Publish, "complete tags publish");

    let partial = decision::evidence_decision(TagEvidence::Partial);
    assert_eq!(partial, EvidenceDecision::Preserve);
    kani::cover!(partial == EvidenceDecision::Preserve, "partial does not infer deletion");

    let failed = decision::evidence_decision(TagEvidence::Failed);
    assert_eq!(failed, EvidenceDecision::Deny);
    kani::cover!(failed == EvidenceDecision::Deny, "denial preserves failed signal");

    let unobserved = decision::evidence_decision(TagEvidence::Unobserved);
    assert_eq!(unobserved, EvidenceDecision::Deny);
    kani::cover!(unobserved == EvidenceDecision::Deny, "omitted detail is not success");
}

#[kani::proof]
#[kani::unwind(64)]
fn boundary_empty_complete_set_clears_prior_values() {
    let key = match resource_key("111111111111") {
        Ok(key) => key,
        Err(_) => return,
    };
    let listing = match history(
        key.clone(),
        TagCoverage::Complete,
        TagSource::Inline,
        1,
        Some(1),
        vec![TagPair {
            key: "team",
            value: "old",
        }],
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let dedicated = match history(
        key,
        TagCoverage::Complete,
        TagSource::Dedicated,
        2,
        Some(2),
        Vec::new(),
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let reconciled = super::reconcile_tags(&listing, Some(&dedicated));
    assert!(reconciled.is_ok());
    let reconciled = match reconciled {
        Ok(super::TagReconciliation::Published(observation)) => observation,
        Ok(super::TagReconciliation::Preserved(_))
        | Ok(super::TagReconciliation::Denied(_))
        | Err(_) => panic!("complete evidence denied"),
    };
    assert_eq!(reconciled.source(), TagSource::Dedicated);
    assert_eq!(reconciled.coverage(), TagCoverage::Complete);
    assert!(reconciled.tags().is_empty());
    kani::cover!(reconciled.tags().is_empty(), "empty complete set clears prior values");
}

#[kani::proof]
#[kani::unwind(64)]
fn boundary_stale_dedicated_does_not_replace_newer_inline() {
    let key = match resource_key("111111111111") {
        Ok(key) => key,
        Err(_) => return,
    };
    let listing = match history(
        key.clone(),
        TagCoverage::Complete,
        TagSource::Inline,
        2,
        Some(2),
        vec![TagPair {
            key: "team",
            value: "newer-inline",
        }],
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let dedicated = match history(
        key,
        TagCoverage::Complete,
        TagSource::Dedicated,
        1,
        Some(1),
        vec![TagPair {
            key: "team",
            value: "stale-dedicated",
        }],
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let reconciled = super::reconcile_tags(&listing, Some(&dedicated));
    let observation = match reconciled {
        Ok(super::TagReconciliation::Published(observation)) => observation,
        Ok(super::TagReconciliation::Preserved(_))
        | Ok(super::TagReconciliation::Denied(_))
        | Err(_) => panic!("newer inline evidence was not published"),
    };
    assert_eq!(observation.source(), TagSource::Inline);
    assert_eq!(observation.coverage(), TagCoverage::Complete);
    assert_eq!(
        observation.tags().first().map(|tag| tag.value()),
        Some("newer-inline")
    );
    kani::cover!(
        observation.source() == TagSource::Inline,
        "newer inline history wins across sweeps"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn boundary_denial_after_valid_does_not_reuse_success() {
    let key = match resource_key("111111111111") {
        Ok(key) => key,
        Err(_) => return,
    };
    let listing = match history(
        key.clone(),
        TagCoverage::Complete,
        TagSource::Inline,
        1,
        Some(1),
        vec![TagPair {
            key: "team",
            value: "old",
        }],
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let accepted = match history(
        key.clone(),
        TagCoverage::Complete,
        TagSource::Dedicated,
        1,
        Some(1),
        vec![TagPair {
            key: "team",
            value: "new",
        }],
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let accepted_result = super::reconcile_tags(&listing, Some(&accepted));
    assert!(matches!(
        accepted_result,
        Ok(super::TagReconciliation::Published(_))
    ));
    let accepted_result = match accepted_result {
        Ok(super::TagReconciliation::Published(observation)) => observation,
        Ok(super::TagReconciliation::Preserved(_))
        | Ok(super::TagReconciliation::Denied(_))
        | Err(_) => panic!("complete evidence denied"),
    };
    assert_eq!(accepted_result.tags().first().map(|tag| tag.value()), Some("new"));
    kani::cover!(
        accepted_result.source() == TagSource::Dedicated,
        "dedicated tags supersede listing at the consuming boundary"
    );

    let denied = match history(
        key.clone(),
        TagCoverage::Failed,
        TagSource::Dedicated,
        3,
        Some(2),
        Vec::new(),
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let denied_result = super::reconcile_tags(&listing, Some(&denied));
    assert!(matches!(
        denied_result,
        Ok(super::TagReconciliation::Denied(_))
    ));
    let denied_result = match denied_result {
        Ok(super::TagReconciliation::Denied(observation)) => observation,
        Ok(super::TagReconciliation::Published(_))
        | Ok(super::TagReconciliation::Preserved(_))
        | Err(_) => panic!("failed evidence presented as successful"),
    };
    assert_eq!(denied_result.source(), TagSource::Dedicated);
    assert_eq!(denied_result.coverage(), TagCoverage::Failed);
    assert!(denied_result.tags().is_empty());
    kani::cover!(
        denied_result.coverage() == TagCoverage::Failed,
        "denial preserves failed signal after a valid result"
    );

    let invalid_source = match history(
        key,
        TagCoverage::Complete,
        TagSource::Inline,
        4,
        Some(4),
        vec![TagPair {
            key: "team",
            value: "stale",
        }],
    ) {
        Ok(history) => history,
        Err(_) => return,
    };
    let invalid_result = super::reconcile_tags(&listing, Some(&invalid_source));
    assert_eq!(
        invalid_result,
        Err(super::TagReconcileError::InvalidDedicatedSource)
    );
    kani::cover!(
        matches!(invalid_result, Err(super::TagReconcileError::InvalidDedicatedSource)),
        "invalid adjacent source is rejected without publication"
    );
}

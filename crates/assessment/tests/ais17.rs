#[path = "ais17/fixture.rs"]
mod fixture;

use fixture::{history, resource, TestResult};
use inventory_assessment::snapshot::s17::{TagReconcileError, TagReconciliation, reconcile_tags};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceKey, ResourceId, TagCoverage, TagObservation, TagSource,
};

fn assert_observation_identity(
    observation: &TagObservation,
    expected_resource: &ResourceKey,
    source: TagSource,
) {
    let actual_resource = observation.resource();
    assert_eq!(&actual_resource.account, &expected_resource.account);
    assert_eq!(&actual_resource.region, &expected_resource.region);
    assert_eq!(&actual_resource.kind, &expected_resource.kind);
    assert_eq!(&actual_resource.id, &expected_resource.id);
    assert_eq!(observation.source(), source);
}

fn assert_published(
    result: &TagReconciliation,
    expected_resource: &ResourceKey,
    source: TagSource,
    expected: &[(&str, &str)],
) -> TestResult {
    let TagReconciliation::Published(observation) = result else {
        return Err("tag observation was not published".into());
    };
    assert_observation_identity(observation, expected_resource, source);
    assert_eq!(observation.coverage(), TagCoverage::Complete);
    assert_tags(observation, expected)
}

fn assert_denied(
    result: &TagReconciliation,
    expected_resource: &ResourceKey,
    source: TagSource,
    coverage: TagCoverage,
    expected: Option<&[(&str, &str)]>,
) -> TestResult {
    let TagReconciliation::Denied(observation) = result else {
        return Err("tag observation was not denied".into());
    };
    assert_observation_identity(observation, expected_resource, source);
    assert_eq!(observation.coverage(), coverage);
    match expected {
        Some(expected) => assert_tags(observation, expected),
        None => {
            assert!(observation.tags().is_empty());
            Ok(())
        }
    }
}

fn assert_tags(observation: &TagObservation, expected: &[(&str, &str)]) -> TestResult {
    let tags = observation.tags();
    assert_eq!(tags.len(), expected.len());
    for &(key, value) in expected {
        let expected_count = expected
            .iter()
            .filter(|candidate| candidate.0 == key && candidate.1 == value)
            .count();
        let actual_count = tags
            .iter()
            .filter(|tag| tag.key() == key && tag.value() == value)
            .count();
        assert_eq!(actual_count, expected_count, "tag ({key}, {value})");
    }
    Ok(())
}

fn assert_preserved(
    result: &TagReconciliation,
    expected_resource: &ResourceKey,
    source: TagSource,
    coverage: TagCoverage,
    expected: &[(&str, &str)],
) -> TestResult {
    let TagReconciliation::Preserved(observation) = result else {
        return Err("tag observation was not preserved".into());
    };
    assert_observation_identity(observation, expected_resource, source);
    assert_eq!(observation.coverage(), coverage);
    assert_tags(observation, expected)
}

#[test]
fn partial_dedicated_observation_preserves_complete_listing() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "known"), ("legacy", "keep")],
    )?;
    let partial = history(
        &resource,
        TagCoverage::Partial,
        TagSource::Dedicated,
        11,
        Some(10),
        &[("team", "unverified")],
    )?;

    let result = reconcile_tags(&listing, Some(&partial))?;
    assert_preserved(
        &result,
        &resource,
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", "known"), ("legacy", "keep")],
    )
}

#[test]
fn partial_listing_without_complete_prior_is_denied() -> TestResult {
    let resource = resource()?;
    let partial = history(
        &resource,
        TagCoverage::Partial,
        TagSource::Inline,
        10,
        Some(8),
        &[("team", "incomplete")],
    )?;

    let result = reconcile_tags(&partial, None)?;
    assert_denied(
        &result,
        &resource,
        TagSource::Inline,
        TagCoverage::Partial,
        Some(&[("team", "incomplete")]),
    )
}

fn assert_resource_mismatch(
    listing_resource: &ResourceKey,
    dedicated_resource: &ResourceKey,
) -> TestResult {
    let listing = history(
        listing_resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "listing")],
    )?;
    let dedicated = history(
        dedicated_resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        11,
        Some(11),
        &[("team", "dedicated")],
    )?;

    assert_eq!(
        reconcile_tags(&listing, Some(&dedicated)),
        Err(inventory_assessment::snapshot::s17::TagReconcileError::ResourceMismatch),
    );
    Ok(())
}

#[test]
fn mismatched_resource_histories_are_rejected() -> TestResult {
    let listing_resource = resource()?;
    let different_id = ResourceKey {
        id: ResourceId::parse("i-0def456")?,
        ..listing_resource.clone()
    };
    let different_region = ResourceKey {
        region: Region::parse("us-west-2")?,
        ..listing_resource.clone()
    };
    let different_kind = ResourceKey {
        kind: Kind::parse("aws::ec2::volume")?,
        ..listing_resource.clone()
    };

    assert_ne!(listing_resource.id, different_id.id);
    assert_eq!(listing_resource.id, different_region.id);
    assert_eq!(listing_resource.account, different_region.account);
    assert_ne!(listing_resource.region, different_region.region);
    assert_eq!(listing_resource.id, different_kind.id);
    assert_eq!(listing_resource.account, different_kind.account);
    assert_eq!(listing_resource.region, different_kind.region);
    assert_ne!(listing_resource.kind, different_kind.kind);

    let mismatched_resources = [different_id, different_region, different_kind];
    for dedicated_resource in &mismatched_resources {
        assert_resource_mismatch(&listing_resource, dedicated_resource)?;
    }
    Ok(())
}

#[test]
fn same_id_histories_from_different_accounts_are_rejected() -> TestResult {
    let listing_resource = resource()?;
    let dedicated_resource = ResourceKey {
        account: AccountId::parse("210987654321")?,
        ..listing_resource.clone()
    };

    assert_eq!(listing_resource.id, dedicated_resource.id);
    assert_eq!(listing_resource.region, dedicated_resource.region);
    assert_eq!(listing_resource.kind, dedicated_resource.kind);
    assert_ne!(listing_resource.account, dedicated_resource.account);
    assert_resource_mismatch(&listing_resource, &dedicated_resource)
}

#[test]
fn same_id_histories_with_account_and_region_mismatches_are_rejected() -> TestResult {
    let listing_resource = resource()?;
    let dedicated_resource = ResourceKey {
        account: AccountId::parse("210987654321")?,
        region: Region::parse("us-west-2")?,
        ..listing_resource.clone()
    };

    assert_eq!(listing_resource.id, dedicated_resource.id);
    assert_eq!(listing_resource.kind, dedicated_resource.kind);
    assert_ne!(listing_resource.account, dedicated_resource.account);
    assert_ne!(listing_resource.region, dedicated_resource.region);
    assert_resource_mismatch(&listing_resource, &dedicated_resource)
}

#[test]
fn resource_mismatch_does_not_poison_a_later_valid_pair() -> TestResult {
    let rejected_listing_resource = resource()?;
    let rejected_dedicated_resource = ResourceKey {
        account: AccountId::parse("210987654321")?,
        ..rejected_listing_resource.clone()
    };
    assert_resource_mismatch(
        &rejected_listing_resource,
        &rejected_dedicated_resource,
    )?;

    let valid_resource = ResourceKey {
        account: AccountId::parse("999999999999")?,
        ..rejected_listing_resource
    };
    let listing = history(
        &valid_resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "listing")],
    )?;
    let dedicated = history(
        &valid_resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        21,
        Some(21),
        &[("team", "recovered")],
    )?;
    let result = reconcile_tags(&listing, Some(&dedicated))?;

    assert_published(
        &result,
        &valid_resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )
}

#[test]
fn stale_failed_dedicated_history_does_not_hide_newer_listing() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "listing-current")],
    )?;
    let stale_failure = history(
        &resource,
        TagCoverage::Failed,
        TagSource::Dedicated,
        19,
        Some(18),
        &[("team", "failed-stale")],
    )?;

    let result = reconcile_tags(&listing, Some(&stale_failure))?;
    assert_published(
        &result,
        &resource,
        TagSource::Inline,
        &[("team", "listing-current")],
    )
}

#[test]
fn dedicated_precedence_uses_freshness_and_prefers_dedicated_at_equal_time() -> TestResult {
    let resource = resource()?;
    let listing_tags = [("team", "listing"), ("legacy", "stale")];
    let dedicated_tags = [("extra", "fresh"), ("team", "dedicated")];
    let listing_expected = [("legacy", "stale"), ("team", "listing")];
    let dedicated_expected = [("team", "dedicated"), ("extra", "fresh")];
    let scenarios = [
        (200, 100, TagSource::Inline, &listing_expected),
        (100, 100, TagSource::Dedicated, &dedicated_expected),
        (100, 200, TagSource::Dedicated, &dedicated_expected),
    ];
    let orderings = scenarios
        .iter()
        .copied()
        .chain(scenarios.iter().rev().copied());
    for (listing_at, dedicated_at, source, expected_tags) in orderings {
        let listing = history(
            &resource,
            TagCoverage::Complete,
            TagSource::Inline,
            listing_at,
            Some(listing_at),
            &listing_tags,
        )?;
        let dedicated = history(
            &resource,
            TagCoverage::Complete,
            TagSource::Dedicated,
            dedicated_at,
            Some(dedicated_at),
            &dedicated_tags,
        )?;
        let result = reconcile_tags(&listing, Some(&dedicated))?;
        assert_published(&result, &resource, source, expected_tags)?;
    }
    Ok(())
}

#[test]
fn absent_and_unobserved_detail_never_becomes_an_empty_complete_set() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "known")],
    )?;
    let absent = reconcile_tags(&listing, None)?;
    assert_published(&absent, &resource, TagSource::Inline, &[("team", "known")])?;

    let unobserved = history(
        &resource,
        TagCoverage::Unobserved,
        TagSource::Dedicated,
        11,
        Some(10),
        &[],
    )?;
    let omitted_detail = reconcile_tags(&listing, Some(&unobserved))?;
    assert_denied(
        &omitted_detail,
        &resource,
        TagSource::Dedicated,
        TagCoverage::Unobserved,
        None,
    )?;
    Ok(())
}

#[test]
fn denial_after_publication_keeps_failed_signal_and_later_success_recovers() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "listing"), ("legacy", "listing-stale")],
    )?;
    let valid = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        11,
        Some(11),
        &[("accepted-only", "valid"), ("team", "accepted")],
    )?;
    let accepted = reconcile_tags(&listing, Some(&valid))?;
    assert_published(
        &accepted,
        &resource,
        TagSource::Dedicated,
        &[("team", "accepted"), ("accepted-only", "valid")],
    )?;

    let failed = history(
        &resource,
        TagCoverage::Failed,
        TagSource::Dedicated,
        12,
        Some(11),
        &[("failed-only", "retained"), ("team", "retained")],
    )?;
    let denied = reconcile_tags(&listing, Some(&failed))?;
    assert_denied(
        &denied,
        &resource,
        TagSource::Dedicated,
        TagCoverage::Failed,
        Some(&[("team", "retained"), ("failed-only", "retained")]),
    )?;

    let recovered = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        13,
        Some(13),
        &[("team", "recovered")],
    )?;
    let recovery = reconcile_tags(&listing, Some(&recovered))?;
    assert_published(
        &recovery,
        &resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )?;

    let reverse_recovery = reconcile_tags(&listing, Some(&recovered))?;
    assert_published(
        &reverse_recovery,
        &resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )?;
    let reverse_denial = reconcile_tags(&listing, Some(&failed))?;
    assert_denied(
        &reverse_denial,
        &resource,
        TagSource::Dedicated,
        TagCoverage::Failed,
        Some(&[("team", "retained"), ("failed-only", "retained")]),
    )?;
    let reverse_acceptance = reconcile_tags(&listing, Some(&valid))?;
    assert_published(
        &reverse_acceptance,
        &resource,
        TagSource::Dedicated,
        &[("team", "accepted"), ("accepted-only", "valid")],
    )?;
    Ok(())
}

#[test]
fn complete_empty_dedicated_observation_clears_previous_tag_values() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "old")],
    )?;
    let empty = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        21,
        Some(21),
        &[],
    )?;
    let result = reconcile_tags(&listing, Some(&empty))?;
    assert_published(&result, &resource, TagSource::Dedicated, &[])
}

#[test]
fn invalid_source_histories_are_rejected_and_valid_input_recovers() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "listing")],
    )?;
    let invalid_listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        21,
        Some(21),
        &[("team", "invalid-listing")],
    )?;
    assert_eq!(
        reconcile_tags(&invalid_listing, None),
        Err(TagReconcileError::InvalidListingSource),
    );

    let invalid_dedicated = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        21,
        Some(21),
        &[("team", "invalid-dedicated")],
    )?;
    assert_eq!(
        reconcile_tags(&listing, Some(&invalid_dedicated)),
        Err(TagReconcileError::InvalidDedicatedSource),
    );

    let dedicated = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        22,
        Some(22),
        &[("team", "recovered")],
    )?;
    let result = reconcile_tags(&listing, Some(&dedicated))?;
    assert_published(
        &result,
        &resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )
}

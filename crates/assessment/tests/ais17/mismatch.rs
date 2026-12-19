use super::*;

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
        reconcile_snapshot_pair(&listing, &dedicated),
        Err(TagReconcileError::ResourceMismatch),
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

    for dedicated_resource in [&different_id, &different_region, &different_kind] {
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
    let result = reconcile_local_tags(&listing, Some(&dedicated))?;
    assert_published(
        &result,
        &valid_resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )
}

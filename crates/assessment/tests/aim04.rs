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

use std::collections::BTreeMap;
use std::error::Error;

use inventory_assessment::cloud::{
    ApplicationGroups, CloudFacetSnapshot, CloudProvider, CloudResourceKey, CloudResourceParts,
    CloudScope, NativeField, NativeResourceFacet, NativeTag, NativeTagSource, ProjectionError,
    ResourceCategory, UnassignedReason, UnmappedReason, group_application_facets,
    group_aws_applications, group_azure_applications, group_gcp_applications,
};
use inventory_core::inventory::{
    AccountId, InventoryError, Kind, Region, ResourceId, ResourceKey, ScopeOutcome, Tag,
    TagCoverage, TagObservation,
};
use serde_json::json;

fn cloud_key(
    provider: &str,
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> Result<CloudResourceKey, inventory_assessment::cloud::CloudKeyError> {
    CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some(provider),
        partition: inventory_fleet_core::Partition::Aws,
        scope,
        location,
        kind,
        id,
    })
}

fn aws_key(id: &str) -> Result<ResourceKey, InventoryError> {
    aws_key_with_kind("AWS::EC2::Instance", id)
}

fn aws_key_with_kind(kind: &str, id: &str) -> Result<ResourceKey, InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn scope(provider: CloudProvider, value: &str) -> CloudScope {
    CloudScope {
        provider,
        scope: value.to_owned(),
    }
}

fn facet(
    key: CloudResourceKey,
    tags: Vec<(&str, &str)>,
    tag_coverage: TagCoverage,
    native_fields: Vec<NativeField>,
) -> NativeResourceFacet {
    let provider = key.provider();
    NativeResourceFacet {
        key,
        tag_coverage,
        tag_source: match provider {
            CloudProvider::Aws => {
                NativeTagSource::Aws(inventory_core::inventory::TagSource::Inline)
            }
            CloudProvider::Azure => NativeTagSource::AzureResourceGraph,
            CloudProvider::Gcp => NativeTagSource::GcpCloudAssetInventory,
        },
        tags: tags
            .into_iter()
            .map(|(item_key, value)| NativeTag {
                provider,
                key: item_key.to_owned(),
                value: value.to_owned(),
            })
            .collect(),
        native_fields,
    }
}

fn facet_with_counts(
    key: CloudResourceKey,
    tag_count: usize,
    field_count: usize,
) -> NativeResourceFacet {
    let provider = key.provider();
    let tags = (0..tag_count)
        .map(|index| NativeTag {
            provider,
            key: if index == 0 {
                "Application".to_owned()
            } else {
                format!("key-{index}")
            },
            value: "checkout".to_owned(),
        })
        .collect();
    let native_fields = (0..field_count)
        .map(|index| NativeField {
            provider,
            key: format!("field-{index}"),
            value: serde_json::Value::Null,
        })
        .collect();
    NativeResourceFacet {
        key,
        tag_coverage: TagCoverage::Complete,
        tag_source: match provider {
            CloudProvider::Aws => {
                NativeTagSource::Aws(inventory_core::inventory::TagSource::Inline)
            }
            CloudProvider::Azure => NativeTagSource::AzureResourceGraph,
            CloudProvider::Gcp => NativeTagSource::GcpCloudAssetInventory,
        },
        tags,
        native_fields,
    }
}

fn complete_scopes(entries: &[(CloudProvider, &str)]) -> BTreeMap<CloudScope, ScopeOutcome> {
    entries
        .iter()
        .map(|(provider, value)| (scope(*provider, value), ScopeOutcome::Complete))
        .collect()
}

fn aws_snapshot_with_case_mismatch() -> Result<CloudFacetSnapshot, Box<dyn Error>> {
    let observations = vec![
        TagObservation::new(
            aws_key("i-00000000000000001")?,
            TagCoverage::Complete,
            vec![Tag::new("Application", "checkout")?],
        )?,
        TagObservation::new(
            aws_key("i-00000000000000002")?,
            TagCoverage::Complete,
            vec![Tag::new("application", "ignored-lowercase")?],
        )?,
    ];
    Ok(inventory_assessment::cloud::aws_snapshot(
        &observations,
        &BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
    ))
}

fn azure_complete_coverage() -> Result<inventory_assessment::cloud::AzureCoverage, Box<dyn Error>> {
    let key = cloud_key(
        "azure",
        "6f1c2a3e-0000-4000-8000-000000000001",
        "eastus",
        "Microsoft.Compute/virtualMachines",
        "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Compute/virtualMachines/vm",
    )?;
    Ok(inventory_assessment::cloud::AzureCoverage {
        rows: vec![key.clone()],
        resources: vec![inventory_assessment::cloud::AzureObservedResource {
            key,
            tags: Some(json!({"Application":"checkout"})),
            extended_location: None,
        }],
        scopes: BTreeMap::from([(
            "6f1c2a3e-0000-4000-8000-000000000001".to_owned(),
            ScopeOutcome::Complete,
        )]),
        errors: Vec::new(),
        captured_bodies: BTreeMap::new(),
        adapter_errors: BTreeMap::new(),
    })
}

fn gcp_complete_coverage() -> Result<inventory_assessment::cloud::GcpCoverage, Box<dyn Error>> {
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Instance",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/vm",
    )?;
    Ok(inventory_assessment::cloud::GcpCoverage {
        assets: vec![key.clone()],
        resources: vec![inventory_assessment::cloud::GcpObservedAsset {
            key,
            labels: Some(json!({"Application":"checkout"})),
        }],
        scopes: BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
        errors: Vec::new(),
    })
}

fn group_for<'a>(
    groups: &'a ApplicationGroups,
    application: &str,
    category: ResourceCategory,
) -> Option<&'a inventory_assessment::cloud::ApplicationGroup> {
    groups
        .groups
        .iter()
        .find(|group| group.application == application && group.category == category)
}

#[test]
fn unmapped_aws_facet_preserves_legacy_tag_source_and_raw_tags() -> Result<(), Box<dyn Error>> {
    let observation = TagObservation::dedicated(
        aws_key_with_kind("AWS::EC2::Volume", "vol-0123456789abcdef0")?,
        TagCoverage::Partial,
        vec![Tag::new("Application", "payments")?],
    )?;
    let groups = group_aws_applications(
        &[observation],
        &BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
        "Application",
    )?;
    assert!(groups.groups.is_empty());
    assert_eq!(
        groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::UnsupportedKind)
    );
    let unmapped = groups.unmapped.first();
    assert_eq!(
        unmapped.map(|row| row.tag_source),
        Some(NativeTagSource::Aws(
            inventory_core::inventory::TagSource::Dedicated
        ))
    );
    assert_eq!(
        unmapped.map(|row| row.tag_coverage),
        Some(TagCoverage::Partial)
    );
    assert_eq!(
        unmapped
            .and_then(|row| row.fields.first())
            .map(|field| field.key.as_str()),
        Some("tags.Application")
    );
    assert_eq!(
        unmapped
            .and_then(|row| row.fields.first())
            .map(|field| &field.value),
        Some(&json!("payments"))
    );
    Ok(())
}

fn mixed_cloud_snapshot() -> Result<CloudFacetSnapshot, Box<dyn Error>> {
    let mut snapshot = aws_snapshot_with_case_mismatch()?;
    let azure = inventory_assessment::cloud::azure_snapshot(&azure_complete_coverage()?);
    let gcp = inventory_assessment::cloud::gcp_snapshot(&gcp_complete_coverage()?);
    snapshot.resources.extend(azure.resources);
    snapshot.resources.extend(gcp.resources);
    snapshot.scopes.extend(azure.scopes);
    snapshot.scopes.extend(gcp.scopes);
    snapshot.errors.extend(azure.errors);
    snapshot.errors.extend(gcp.errors);
    Ok(snapshot)
}

fn cross_provider_category_snapshot() -> Result<CloudFacetSnapshot, Box<dyn Error>> {
    let observations = [
        ("AWS::EC2::Instance", "i-00000000000000011"),
        ("AWS::EC2::VPC", "vpc-0123456789abcdef0"),
        ("AWS::S3::Bucket", "bucket-one"),
    ]
    .into_iter()
    .map(|(kind, id)| {
        TagObservation::new(
            aws_key_with_kind(kind, id)?,
            TagCoverage::Complete,
            vec![Tag::new("Application", "checkout")?],
        )
    })
    .collect::<Result<Vec<_>, InventoryError>>()?;
    let mut snapshot = inventory_assessment::cloud::aws_snapshot(
        &observations,
        &BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
    );
    let azure = inventory_assessment::cloud::azure_snapshot(&azure_category_coverage()?);
    let gcp = inventory_assessment::cloud::gcp_snapshot(&gcp_category_coverage()?);
    snapshot.resources.extend(azure.resources);
    snapshot.resources.extend(gcp.resources);
    snapshot.scopes.extend(azure.scopes);
    snapshot.scopes.extend(gcp.scopes);
    snapshot.errors.extend(azure.errors);
    snapshot.errors.extend(gcp.errors);
    Ok(snapshot)
}

fn azure_category_coverage() -> Result<inventory_assessment::cloud::AzureCoverage, Box<dyn Error>> {
    let mut coverage = azure_complete_coverage()?;
    for (kind, id) in [
        (
            "Microsoft.Network/virtualNetworks",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Network/virtualNetworks/net",
        ),
        (
            "Microsoft.Storage/storageAccounts",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Storage/storageAccounts/store",
        ),
    ] {
        let key = cloud_key(
            "azure",
            "6f1c2a3e-0000-4000-8000-000000000001",
            "eastus",
            kind,
            id,
        )?;
        coverage.rows.push(key.clone());
        coverage
            .resources
            .push(inventory_assessment::cloud::AzureObservedResource {
                key,
                tags: Some(json!({"Application":"checkout"})),
                extended_location: None,
            });
    }
    Ok(coverage)
}

fn gcp_category_coverage() -> Result<inventory_assessment::cloud::GcpCoverage, Box<dyn Error>> {
    let mut coverage = gcp_complete_coverage()?;
    for (kind, location, id) in [
        (
            "compute.googleapis.com/Network",
            "us-central1-a",
            "//compute.googleapis.com/projects/123456789012/global/networks/net",
        ),
        (
            "storage.googleapis.com/Bucket",
            "global",
            "//storage.googleapis.com/projects/123456789012/buckets/bucket",
        ),
    ] {
        let key = cloud_key("gcp", "123456789012", location, kind, id)?;
        coverage.assets.push(key.clone());
        coverage
            .resources
            .push(inventory_assessment::cloud::GcpObservedAsset {
                key,
                labels: Some(json!({"Application":"checkout"})),
            });
    }
    Ok(coverage)
}

fn aws_category_groups() -> Result<ApplicationGroups, Box<dyn Error>> {
    let observations = [
        ("AWS::EC2::Instance", "i-00000000000000011"),
        ("AWS::EC2::VPC", "vpc-0123456789abcdef0"),
        ("AWS::S3::Bucket", "bucket-one"),
    ]
    .into_iter()
    .map(|(kind, id)| {
        TagObservation::new(
            aws_key_with_kind(kind, id)?,
            TagCoverage::Complete,
            vec![Tag::new("Application", "checkout")?],
        )
    })
    .collect::<Result<Vec<_>, InventoryError>>()?;
    Ok(group_aws_applications(
        &observations,
        &BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
        "Application",
    )?)
}

fn azure_category_groups() -> Result<ApplicationGroups, Box<dyn Error>> {
    let mut coverage = azure_complete_coverage()?;
    for (kind, id) in [
        (
            "Microsoft.Network/virtualNetworks",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Network/virtualNetworks/net",
        ),
        (
            "Microsoft.Storage/storageAccounts",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Storage/storageAccounts/store",
        ),
    ] {
        let key = cloud_key(
            "azure",
            "6f1c2a3e-0000-4000-8000-000000000001",
            "eastus",
            kind,
            id,
        )?;
        coverage.rows.push(key.clone());
        coverage
            .resources
            .push(inventory_assessment::cloud::AzureObservedResource {
                key,
                tags: Some(json!({"Application":"checkout"})),
                extended_location: None,
            });
    }
    Ok(group_azure_applications(&coverage, "Application")?)
}

fn gcp_category_groups() -> Result<ApplicationGroups, Box<dyn Error>> {
    let mut coverage = gcp_complete_coverage()?;
    for (kind, location, id) in [
        (
            "compute.googleapis.com/Network",
            "us-central1-a",
            "//compute.googleapis.com/projects/123456789012/global/networks/net",
        ),
        (
            "storage.googleapis.com/Bucket",
            "global",
            "//storage.googleapis.com/projects/123456789012/buckets/bucket",
        ),
    ] {
        let key = cloud_key("gcp", "123456789012", location, kind, id)?;
        coverage.assets.push(key.clone());
        coverage
            .resources
            .push(inventory_assessment::cloud::GcpObservedAsset {
                key,
                labels: Some(json!({"Application":"checkout"})),
            });
    }
    Ok(group_gcp_applications(&coverage, "Application")?)
}

#[test]
fn provider_public_consumers_map_supported_categories_and_keep_aws_compatibility()
-> Result<(), Box<dyn Error>> {
    let aws = aws_category_groups()?;
    let azure = azure_category_groups()?;
    let gcp = gcp_category_groups()?;
    for groups in [&aws, &azure, &gcp] {
        assert_eq!(
            group_for(groups, "checkout", ResourceCategory::Compute)
                .map(|group| group.resources.len()),
            Some(1)
        );
        assert_eq!(
            group_for(groups, "checkout", ResourceCategory::Network)
                .map(|group| group.resources.len()),
            Some(1)
        );
        assert_eq!(
            group_for(groups, "checkout", ResourceCategory::Storage)
                .map(|group| group.resources.len()),
            Some(1)
        );
        assert!(groups.unassigned.is_empty());
        assert!(groups.unmapped.is_empty());
    }
    assert!(
        group_for(&aws, "checkout", ResourceCategory::Compute).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "AWS::EC2::Instance"))
    );
    assert!(
        group_for(&aws, "checkout", ResourceCategory::Network).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "AWS::EC2::VPC"))
    );
    assert!(
        group_for(&aws, "checkout", ResourceCategory::Storage).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "AWS::S3::Bucket"))
    );
    assert_eq!(
        group_for(&azure, "checkout", ResourceCategory::Network)
            .and_then(|group| group.resources.first())
            .map(|resource| resource.key.provider()),
        Some(CloudProvider::Azure)
    );
    assert!(
        group_for(&azure, "checkout", ResourceCategory::Compute).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "Microsoft.Compute/virtualMachines"))
    );
    assert!(
        group_for(&azure, "checkout", ResourceCategory::Network).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "Microsoft.Network/virtualNetworks"))
    );
    assert!(
        group_for(&azure, "checkout", ResourceCategory::Storage).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "Microsoft.Storage/storageAccounts"))
    );
    assert_eq!(
        group_for(&gcp, "checkout", ResourceCategory::Storage)
            .and_then(|group| group.resources.first())
            .map(|resource| resource.key.provider()),
        Some(CloudProvider::Gcp)
    );
    assert!(
        group_for(&gcp, "checkout", ResourceCategory::Compute).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "compute.googleapis.com/Instance"))
    );
    assert!(
        group_for(&gcp, "checkout", ResourceCategory::Network).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "compute.googleapis.com/Network"))
    );
    assert!(
        group_for(&gcp, "checkout", ResourceCategory::Storage).is_some_and(|group| group
            .resources
            .iter()
            .any(|resource| resource.key.kind() == "storage.googleapis.com/Bucket"))
    );
    Ok(())
}

#[test]
fn public_consumer_groups_aws_azure_gcp_by_exact_application_tag() -> Result<(), Box<dyn Error>> {
    let grouped = group_application_facets(mixed_cloud_snapshot()?, "Application")?;
    assert_eq!(grouped.unmapped.len(), 1);
    assert_eq!(
        grouped.unmapped.first().map(|row| row.reason.clone()),
        Some(UnmappedReason::MissingGroupTag)
    );
    assert!(grouped.unmapped.first().is_some_and(|row| {
        row.fields.iter().any(|field| {
            field.key == "tags.application" && field.value == json!("ignored-lowercase")
        })
    }));

    assert_eq!(
        grouped
            .groups
            .iter()
            .map(|group| group.application.as_str())
            .collect::<Vec<_>>(),
        ["checkout"]
    );
    let compute = group_for(&grouped, "checkout", ResourceCategory::Compute);
    assert_eq!(compute.map(|group| group.resources.len()), Some(3));
    assert_eq!(grouped.unassigned.len(), 1);
    assert_eq!(
        compute
            .and_then(|group| group.resources.get(0))
            .map(|row| row.key.provider()),
        Some(CloudProvider::Aws),
    );
    assert_eq!(
        compute
            .and_then(|group| group.resources.get(1))
            .map(|row| row.key.provider()),
        Some(CloudProvider::Azure),
    );
    assert_eq!(
        compute
            .and_then(|group| group.resources.get(2))
            .map(|row| row.key.provider()),
        Some(CloudProvider::Gcp),
    );
    assert!(
        compute
            .and_then(|group| group.resources.get(1))
            .is_some_and(|row| row.native_fields.is_empty())
    );
    assert_eq!(
        compute
            .and_then(|group| group.resources.get(2))
            .and_then(|row| row.native_fields.first())
            .map(|field| field.key.as_str()),
        None,
    );
    Ok(())
}

#[test]
fn public_consumer_maps_supported_compute_network_and_storage_kinds() -> Result<(), Box<dyn Error>>
{
    let groups = group_application_facets(cross_provider_category_snapshot()?, "Application")?;
    assert!(groups.unassigned.is_empty());
    assert!(groups.unmapped.is_empty());
    let compute = group_for(&groups, "checkout", ResourceCategory::Compute);
    let network = group_for(&groups, "checkout", ResourceCategory::Network);
    let storage = group_for(&groups, "checkout", ResourceCategory::Storage);
    assert_eq!(compute.map(|group| group.resources.len()), Some(3));
    assert_eq!(network.map(|group| group.resources.len()), Some(3));
    assert_eq!(storage.map(|group| group.resources.len()), Some(3));
    assert_eq!(
        network.map(|group| group
            .resources
            .iter()
            .map(|row| row.key.provider())
            .collect::<Vec<_>>()),
        Some(vec![
            CloudProvider::Aws,
            CloudProvider::Azure,
            CloudProvider::Gcp
        ]),
    );
    assert_eq!(
        network
            .and_then(|group| group.resources.first())
            .map(|row| row.key.id()),
        Some("vpc-0123456789abcdef0")
    );
    assert!(network.is_some_and(|group| {
        group
            .resources
            .iter()
            .any(|row| row.key.kind() == "AWS::EC2::VPC")
    }));
    assert!(storage.is_some_and(|group| {
        group
            .resources
            .iter()
            .any(|row| row.key.kind() == "AWS::S3::Bucket")
    }));
    Ok(())
}

#[test]
fn provider_public_consumers_preserve_aws_source_and_native_cloud_fields()
-> Result<(), Box<dyn Error>> {
    let aws = TagObservation::dedicated(
        aws_key("i-00000000000000003")?,
        TagCoverage::Complete,
        vec![Tag::new("Application", "checkout")?],
    )?;
    let aws_groups = group_aws_applications(
        &[aws],
        &BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
        "Application",
    )?;
    let aws_resource = group_for(&aws_groups, "checkout", ResourceCategory::Compute)
        .and_then(|group| group.resources.first());
    assert_eq!(
        aws_resource.map(|resource| resource.key.provider()),
        Some(CloudProvider::Aws)
    );
    assert!(matches!(
        aws_resource.map(|resource| resource.tag_source),
        Some(NativeTagSource::Aws(
            inventory_core::inventory::TagSource::Dedicated
        )),
    ));

    let azure = azure_complete_coverage()?;
    let azure_groups = group_azure_applications(&azure, "Application")?;
    let azure_resource = group_for(&azure_groups, "checkout", ResourceCategory::Compute)
        .and_then(|group| group.resources.first());
    assert_eq!(
        group_for(&azure_groups, "checkout", ResourceCategory::Compute)
            .map(|group| group.application.as_str()),
        Some("checkout")
    );
    assert_eq!(
        azure_resource.map(|resource| resource.tag_source),
        Some(NativeTagSource::AzureResourceGraph)
    );
    assert!(azure_resource.is_some_and(|resource| resource.native_fields.is_empty()));

    let gcp = gcp_complete_coverage()?;
    let gcp_groups = group_gcp_applications(&gcp, "Application")?;
    assert_eq!(
        group_for(&gcp_groups, "checkout", ResourceCategory::Compute)
            .map(|group| group.application.as_str()),
        Some("checkout")
    );
    assert_eq!(
        group_for(&gcp_groups, "checkout", ResourceCategory::Compute)
            .and_then(|group| group.resources.first())
            .map(|resource| resource.tag_source),
        Some(NativeTagSource::GcpCloudAssetInventory),
    );
    assert_eq!(gcp.assets.len(), 1);
    assert_eq!(gcp.resources.len(), 1);
    Ok(())
}

fn complete_snapshot_with(
    resources: Vec<NativeResourceFacet>,
    scopes: BTreeMap<CloudScope, ScopeOutcome>,
) -> CloudFacetSnapshot {
    CloudFacetSnapshot {
        resources,
        scopes,
        errors: Vec::new(),
    }
}

#[test]
fn public_azure_consumer_isolates_failed_scopes_from_complete_scopes() -> Result<(), Box<dyn Error>>
{
    let failed_subscription = "6f1c2a3e-0000-4000-8000-000000000002";
    let mut coverage = azure_complete_coverage()?;
    let key = cloud_key(
        "azure",
        failed_subscription,
        "westus",
        "Microsoft.Compute/virtualMachines",
        "/subscriptions/6f1c2a3e-0000-4000-8000-000000000002/resourceGroups/r/providers/Microsoft.Compute/virtualMachines/blocked",
    )?;
    coverage.rows.push(key.clone());
    coverage
        .resources
        .push(inventory_assessment::cloud::AzureObservedResource {
            key,
            tags: Some(json!({"Application":"checkout"})),
            extended_location: None,
        });
    coverage
        .scopes
        .insert(failed_subscription.to_owned(), ScopeOutcome::Failed);

    let groups = group_azure_applications(&coverage, "Application")?;
    let compute = group_for(&groups, "checkout", ResourceCategory::Compute);
    assert_eq!(compute.map(|group| group.resources.len()), Some(1));
    assert!(compute.is_some_and(|group| {
        group
            .resources
            .iter()
            .any(|resource| resource.key.scope() == "6f1c2a3e-0000-4000-8000-000000000001")
    }));
    assert_eq!(groups.unassigned.len(), 1);
    assert_eq!(
        groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteScope),
    );
    assert_eq!(
        groups
            .unassigned
            .first()
            .map(|row| row.resource.key.scope()),
        Some(failed_subscription)
    );
    assert_eq!(
        groups.unassigned.first().map(|row| row.resource.key.id()),
        Some(
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000002/resourceGroups/r/providers/Microsoft.Compute/virtualMachines/blocked"
        ),
    );
    Ok(())
}

#[test]
fn azure_public_consumer_accepts_rejects_and_recovers_from_fresh_evidence()
-> Result<(), Box<dyn Error>> {
    let mut azure_valid = azure_complete_coverage()?;
    let azure_valid_groups = group_azure_applications(&azure_valid, "Application")?;
    assert_eq!(
        group_for(&azure_valid_groups, "checkout", ResourceCategory::Compute)
            .map(|group| group.resources.len()),
        Some(1),
    );

    azure_valid
        .resources
        .first_mut()
        .ok_or_else(|| std::io::Error::other("missing Azure fixture resource"))?
        .tags = Some(json!({"Application":"must-not-publish", "Legacy":7}));
    let azure_adverse = group_azure_applications(&azure_valid, "Application")?;
    assert!(azure_adverse.groups.is_empty());
    assert_eq!(
        azure_adverse.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteTags),
    );
    assert_eq!(
        azure_adverse.unmapped.first().map(|row| row.reason.clone()),
        Some(UnmappedReason::UnknownNativeField("tags.Legacy".to_owned())),
    );

    let mut azure_recovery = azure_complete_coverage()?;
    azure_recovery
        .resources
        .first_mut()
        .ok_or_else(|| std::io::Error::other("missing Azure recovery resource"))?
        .tags = Some(json!({"Application":"fresh-azure"}));
    let azure_recovered = group_azure_applications(&azure_recovery, "Application")?;
    assert_eq!(
        group_for(&azure_recovered, "fresh-azure", ResourceCategory::Compute)
            .map(|group| group.resources.len()),
        Some(1),
    );
    assert!(azure_recovered.unassigned.is_empty());
    assert!(azure_recovered.unmapped.is_empty());
    Ok(())
}

#[test]
fn gcp_public_consumer_accepts_rejects_and_recovers_from_fresh_evidence()
-> Result<(), Box<dyn Error>> {
    let mut gcp_valid = gcp_complete_coverage()?;
    let gcp_valid_groups = group_gcp_applications(&gcp_valid, "Application")?;
    assert_eq!(
        group_for(&gcp_valid_groups, "checkout", ResourceCategory::Compute)
            .map(|group| group.resources.len()),
        Some(1),
    );

    gcp_valid
        .resources
        .first_mut()
        .ok_or_else(|| std::io::Error::other("missing GCP fixture resource"))?
        .labels = Some(json!({"Application":"must-not-publish", "Legacy":7}));
    let gcp_adverse = group_gcp_applications(&gcp_valid, "Application")?;
    assert!(gcp_adverse.groups.is_empty());
    assert_eq!(
        gcp_adverse.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteTags),
    );
    assert_eq!(
        gcp_adverse.unmapped.first().map(|row| row.reason.clone()),
        Some(UnmappedReason::UnknownNativeField(
            "labels.Legacy".to_owned()
        )),
    );

    let mut gcp_recovery = gcp_complete_coverage()?;
    gcp_recovery
        .resources
        .first_mut()
        .ok_or_else(|| std::io::Error::other("missing GCP recovery resource"))?
        .labels = Some(json!({"Application":"fresh-gcp"}));
    let gcp_recovered = group_gcp_applications(&gcp_recovery, "Application")?;
    assert_eq!(
        group_for(&gcp_recovered, "fresh-gcp", ResourceCategory::Compute)
            .map(|group| group.resources.len()),
        Some(1),
    );
    assert!(gcp_recovered.unassigned.is_empty());
    assert!(gcp_recovered.unmapped.is_empty());
    Ok(())
}

#[test]
fn accepted_projection_preserves_native_string_tags_and_exact_application_value()
-> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Instance",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/vm",
    )?;
    let raw = json!({"Application":"new-app", "Legacy":"preserved"});
    let (coverage, tags, fields) =
        inventory_assessment::cloud::tags_from_json(CloudProvider::Gcp, Some(&raw));
    let complete = complete_snapshot_with(
        vec![facet(
            key,
            tags.iter()
                .map(|tag| (tag.key.as_str(), tag.value.as_str()))
                .collect(),
            coverage,
            fields.clone(),
        )],
        complete_scopes(&[(CloudProvider::Gcp, "123456789012")]),
    );
    let accepted = group_application_facets(complete, "Application")?;
    assert_eq!(
        accepted
            .groups
            .first()
            .map(|group| group.application.as_str()),
        Some("new-app")
    );
    assert_eq!(
        accepted
            .groups
            .first()
            .and_then(|group| group.resources.first())
            .map(|resource| resource
                .tags
                .iter()
                .map(|tag| (tag.key.as_str(), tag.value.as_str()))
                .collect::<Vec<_>>()),
        Some(vec![("Application", "new-app"), ("Legacy", "preserved")]),
    );
    assert!(
        accepted
            .groups
            .first()
            .and_then(|group| group.resources.first())
            .is_some_and(|resource| resource.native_fields.is_empty())
    );
    Ok(())
}

#[test]
fn valid_adverse_and_fresh_recovery_use_only_current_evidence() -> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Instance",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/vm",
    )?;
    let accepted = group_application_facets(
        complete_snapshot_with(
            vec![facet(
                key.clone(),
                vec![("Application", "previous-success")],
                TagCoverage::Complete,
                Vec::new(),
            )],
            complete_scopes(&[(CloudProvider::Gcp, "123456789012")]),
        ),
        "Application",
    )?;
    assert_eq!(
        accepted
            .groups
            .first()
            .map(|group| group.application.as_str()),
        Some("previous-success")
    );

    let (_, failed_tags, failed_fields) = inventory_assessment::cloud::tags_from_json(
        CloudProvider::Gcp,
        Some(&json!({"Application":"must-not-publish", "Legacy": 7})),
    );
    let failed = group_application_facets(
        complete_snapshot_with(
            vec![facet(
                key.clone(),
                failed_tags
                    .iter()
                    .map(|tag| (tag.key.as_str(), tag.value.as_str()))
                    .collect(),
                TagCoverage::Partial,
                failed_fields.clone(),
            )],
            BTreeMap::from([(
                scope(CloudProvider::Gcp, "123456789012"),
                ScopeOutcome::Failed,
            )]),
        ),
        "Application",
    )?;
    assert!(failed.groups.is_empty());
    assert_eq!(
        failed.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteScope)
    );
    assert_eq!(
        failed
            .unassigned
            .first()
            .map(|row| row.resource.native_fields.as_slice()),
        Some(failed_fields.as_slice()),
    );
    assert_eq!(
        failed.unmapped.first().map(|row| row.reason.clone()),
        Some(UnmappedReason::UnknownNativeField(
            "labels.Legacy".to_owned()
        ))
    );
    let mut expected_fields = failed_fields.clone();
    expected_fields.push(NativeField {
        provider: CloudProvider::Gcp,
        key: "labels.Application".to_owned(),
        value: json!("must-not-publish"),
    });
    assert_eq!(
        failed.unmapped.first().map(|row| row.fields.as_slice()),
        Some(expected_fields.as_slice())
    );
    assert_eq!(
        failed
            .scopes
            .get(&scope(CloudProvider::Gcp, "123456789012")),
        Some(&ScopeOutcome::Failed)
    );

    let recovered = group_application_facets(
        complete_snapshot_with(
            vec![facet(
                key,
                vec![("Application", "recovered")],
                TagCoverage::Complete,
                Vec::new(),
            )],
            complete_scopes(&[(CloudProvider::Gcp, "123456789012")]),
        ),
        "Application",
    )?;
    assert_eq!(
        recovered
            .groups
            .first()
            .map(|group| group.application.as_str()),
        Some("recovered")
    );
    assert!(recovered.unassigned.is_empty());
    assert!(recovered.errors.is_empty());
    assert!(recovered.unmapped.is_empty());
    Ok(())
}

#[test]
fn malformed_tag_key_and_value_are_rejected_before_projection() -> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "aws",
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-00000000000000001",
    )?;
    let invalid = facet(
        key,
        vec![("Application", "x\0y")],
        TagCoverage::Complete,
        Vec::new(),
    );
    let result = group_application_facets(
        complete_snapshot_with(
            vec![invalid],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    );
    assert!(matches!(result, Err(ProjectionError::InvalidTags(_))));
    Ok(())
}

#[test]
fn invalid_tag_key_lengths_and_control_chars_are_rejected() -> Result<(), Box<dyn Error>> {
    let aws = cloud_key(
        "aws",
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-00000000000000001",
    )?;
    let long_key = "k".repeat(129);
    let result = group_application_facets(
        complete_snapshot_with(
            vec![facet(
                aws.clone(),
                vec![(&long_key, "x")],
                TagCoverage::Complete,
                Vec::new(),
            )],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    );
    assert!(matches!(result, Err(ProjectionError::InvalidTags(_))));

    let next_result = group_application_facets(
        complete_snapshot_with(
            vec![facet(
                aws,
                vec![("bad\u{1}", "x")],
                TagCoverage::Complete,
                Vec::new(),
            )],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    );
    assert!(matches!(next_result, Err(ProjectionError::InvalidTags(_))));
    Ok(())
}

#[test]
fn tag_and_native_field_limits_are_enforced_before_projection() -> Result<(), Box<dyn Error>> {
    let aws = cloud_key(
        "aws",
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-00000000000000001",
    )?;
    let allowed_tags = facet_with_counts(aws.clone(), 100, 0);
    let accepted = group_application_facets(
        complete_snapshot_with(
            vec![allowed_tags],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    )?;
    assert_eq!(
        accepted.groups.first().map(|group| group.resources.len()),
        Some(1)
    );

    let allowed_fields = facet_with_counts(aws.clone(), 68, 32);
    let retained = group_application_facets(
        complete_snapshot_with(
            vec![allowed_fields],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    )?;
    assert_eq!(
        retained
            .unmapped
            .first()
            .map(|resource| resource.fields.len()),
        Some(100)
    );

    let too_many_tags = facet_with_counts(aws.clone(), 101, 0);
    let result = group_application_facets(
        complete_snapshot_with(
            vec![too_many_tags],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    );
    assert!(matches!(result, Err(ProjectionError::InvalidTags(_))));

    let too_many_fields = facet_with_counts(aws, 1, 33);
    let next_result = group_application_facets(
        complete_snapshot_with(
            vec![too_many_fields],
            complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
        ),
        "Application",
    );
    assert!(matches!(
        next_result,
        Err(ProjectionError::InvalidNativeFields(_))
    ));
    Ok(())
}

#[test]
fn invalid_native_field_key_is_rejected_before_projection() -> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "azure",
        "6f1c2a3e-0000-4000-8000-000000000001",
        "eastus",
        "Microsoft.Compute/virtualMachines",
        "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Compute/virtualMachines/vm",
    )?;
    let invalid = facet(
        key,
        vec![("Application", "x")],
        TagCoverage::Complete,
        vec![NativeField {
            provider: CloudProvider::Azure,
            key: "bad\u{1}".to_owned(),
            value: json!(true),
        }],
    );
    let result = group_application_facets(
        complete_snapshot_with(
            vec![invalid],
            complete_scopes(&[(CloudProvider::Azure, "6f1c2a3e-0000-4000-8000-000000000001")]),
        ),
        "Application",
    );
    assert!(matches!(
        result,
        Err(ProjectionError::InvalidNativeFields(_))
    ));
    Ok(())
}

#[test]
fn application_tag_key_must_be_nonempty() -> Result<(), Box<dyn Error>> {
    let snapshot = CloudFacetSnapshot {
        resources: Vec::new(),
        scopes: BTreeMap::new(),
        errors: Vec::new(),
    };
    let result = group_application_facets(snapshot, "");
    assert!(matches!(
        result,
        Err(ProjectionError::InvalidApplicationTagKey)
    ));
    Ok(())
}

#[test]
fn absent_partial_and_case_mismatched_application_evidence_never_claims_a_group()
-> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Instance",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/vm",
    )?;
    let (absent, absent_tags, absent_fields) =
        inventory_assessment::cloud::tags_from_json(CloudProvider::Gcp, None);
    assert_eq!(absent, TagCoverage::Unobserved);
    assert!(absent_tags.is_empty());
    assert!(absent_fields.is_empty());
    let (partial, partial_tags, partial_fields) = inventory_assessment::cloud::tags_from_json(
        CloudProvider::Gcp,
        Some(&json!({"Application":"x", "NoLoss":{"raw":true}})),
    );
    assert_eq!(partial, TagCoverage::Partial);
    assert_eq!(
        partial_tags.first().map(|tag| tag.key.as_str()),
        Some("Application")
    );
    assert_eq!(
        partial_fields.first().map(|field| field.key.as_str()),
        Some("labels.NoLoss")
    );
    assert_eq!(
        partial_fields.first().map(|field| &field.value),
        Some(&json!({"raw":true}))
    );
    let projected = group_application_facets(
        complete_snapshot_with(
            vec![facet(
                key.clone(),
                vec![("application", "wrong-case")],
                TagCoverage::Complete,
                Vec::new(),
            )],
            complete_scopes(&[(CloudProvider::Gcp, "123456789012")]),
        ),
        "Application",
    )?;
    assert!(projected.groups.is_empty());
    assert_eq!(
        projected.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::MissingApplicationTag)
    );
    assert!(projected.unmapped.first().is_some_and(|row| {
        row.fields
            .iter()
            .any(|field| field.key == "labels.application" && field.value == json!("wrong-case"))
    }));
    Ok(())
}

#[test]
fn application_tag_matching_is_case_sensitive_for_adjacent_keys() -> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "aws",
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-00000000000000001",
    )?;
    let snapshot = complete_snapshot_with(
        vec![facet(
            key,
            vec![("Application", "upper"), ("application", "lower")],
            TagCoverage::Complete,
            Vec::new(),
        )],
        complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
    );
    let exact = group_application_facets(snapshot.clone(), "Application")?;
    let lowercase = group_application_facets(snapshot, "application")?;
    assert_eq!(
        exact.groups.first().map(|group| group.application.as_str()),
        Some("upper")
    );
    assert_eq!(
        lowercase
            .groups
            .first()
            .map(|group| group.application.as_str()),
        Some("lower")
    );
    Ok(())
}

#[test]
fn provider_mismatches_and_duplicate_resources_are_rejected_without_partial_output()
-> Result<(), Box<dyn Error>> {
    let aws = cloud_key(
        "aws",
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-00000000000000001",
    )?;
    let foreign = NativeResourceFacet {
        key: aws.clone(),
        tag_coverage: TagCoverage::Complete,
        tag_source: NativeTagSource::Aws(inventory_core::inventory::TagSource::Inline),
        tags: vec![NativeTag {
            provider: CloudProvider::Gcp,
            key: "Application".to_owned(),
            value: "bad".to_owned(),
        }],
        native_fields: Vec::new(),
    };
    let result = group_application_facets(
        CloudFacetSnapshot {
            resources: vec![foreign],
            scopes: complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
            errors: Vec::new(),
        },
        "Application",
    );
    assert!(matches!(
        result,
        Err(ProjectionError::TagKeyMismatch { .. })
    ));
    let wrong_source = NativeResourceFacet {
        key: aws.clone(),
        tag_coverage: TagCoverage::Complete,
        tag_source: NativeTagSource::GcpCloudAssetInventory,
        tags: Vec::new(),
        native_fields: Vec::new(),
    };
    let next_result = group_application_facets(
        CloudFacetSnapshot {
            resources: vec![wrong_source],
            scopes: complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
            errors: Vec::new(),
        },
        "Application",
    );
    assert!(matches!(
        next_result,
        Err(ProjectionError::TagSourceMismatch(_))
    ));

    let duplicate_tags = NativeResourceFacet {
        key: aws.clone(),
        tag_coverage: TagCoverage::Complete,
        tag_source: NativeTagSource::Aws(inventory_core::inventory::TagSource::Inline),
        tags: vec![
            NativeTag {
                provider: CloudProvider::Aws,
                key: "Application".to_owned(),
                value: "first".to_owned(),
            },
            NativeTag {
                provider: CloudProvider::Aws,
                key: "Application".to_owned(),
                value: "second".to_owned(),
            },
        ],
        native_fields: Vec::new(),
    };
    let trailing_result = group_application_facets(
        CloudFacetSnapshot {
            resources: vec![duplicate_tags],
            scopes: complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
            errors: Vec::new(),
        },
        "Application",
    );
    assert!(matches!(
        trailing_result,
        Err(ProjectionError::DuplicateTagKey { .. })
    ));

    let duplicate = facet(
        aws,
        vec![("Application", "x")],
        TagCoverage::Complete,
        Vec::new(),
    );
    let deduped_result = group_application_facets(
        CloudFacetSnapshot {
            resources: vec![duplicate.clone(), duplicate],
            scopes: complete_scopes(&[(CloudProvider::Aws, "123456789012")]),
            errors: Vec::new(),
        },
        "Application",
    );
    assert!(matches!(
        deduped_result,
        Err(ProjectionError::DuplicateResource(_))
    ));
    Ok(())
}

#[test]
fn public_consumers_retain_provider_errors_and_reject_unverified_facets()
-> Result<(), Box<dyn Error>> {
    let subscription = "6f1c2a3e-0000-4000-8000-000000000001".to_owned();
    let mut azure = azure_complete_coverage()?;
    azure.adapter_errors.insert(
        subscription.clone(),
        inventory_assessment::cloud::AzureAdapterError::Transport,
    );
    let azure_groups = group_azure_applications(&azure, "Application")?;
    assert!(azure_groups.groups.is_empty());
    assert_eq!(
        azure_groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteScope)
    );
    assert_eq!(
        azure_groups
            .scopes
            .get(&scope(CloudProvider::Azure, &subscription)),
        Some(&ScopeOutcome::Complete)
    );
    assert!(azure_groups.groups.is_empty());
    assert!(matches!(
        azure_groups.errors.first(),
        Some(inventory_assessment::cloud::ProviderEvidenceError::AzureAdapter {
            scope, source: inventory_assessment::cloud::AzureAdapterError::Transport,
        }) if scope == &subscription
    ));

    let project = "123456789012".to_owned();
    let mut gcp = gcp_complete_coverage()?;
    gcp.errors.push((
        project.clone(),
        inventory_assessment::cloud::CloudKeyError::ScopeMismatch,
    ));
    let gcp_groups = group_gcp_applications(&gcp, "Application")?;
    assert!(gcp_groups.groups.is_empty());
    assert_eq!(
        gcp_groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteScope)
    );
    assert_eq!(
        gcp_groups.scopes.get(&scope(CloudProvider::Gcp, &project)),
        Some(&ScopeOutcome::Complete)
    );
    assert!(matches!(
        gcp_groups.errors.first(),
        Some(inventory_assessment::cloud::ProviderEvidenceError::GcpKey {
            scope, source: inventory_assessment::cloud::CloudKeyError::ScopeMismatch,
        }) if scope == &project
    ));
    Ok(())
}

#[test]
fn malformed_scope_error_forces_unassigned_and_retains_error_provenance()
-> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Instance",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/vm",
    )?;
    let mut snapshot = complete_snapshot_with(
        vec![facet(
            key,
            vec![("Application", "not-authoritative")],
            TagCoverage::Complete,
            Vec::new(),
        )],
        complete_scopes(&[(CloudProvider::Gcp, "123456789012")]),
    );
    snapshot
        .errors
        .push(inventory_assessment::cloud::ProviderEvidenceError::GcpKey {
            scope: "123456789012".to_owned(),
            source: inventory_assessment::cloud::CloudKeyError::ScopeMismatch,
        });
    let groups = group_application_facets(snapshot, "Application")?;
    assert!(groups.groups.is_empty());
    assert_eq!(
        groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteScope)
    );
    assert!(matches!(
        groups.errors.first(),
        Some(inventory_assessment::cloud::ProviderEvidenceError::GcpKey {
            source: inventory_assessment::cloud::CloudKeyError::ScopeMismatch,
            ..
        })
    ));
    Ok(())
}

#[test]
fn public_azure_consumer_retains_unmapped_provider_resources() -> Result<(), Box<dyn Error>> {
    let mut coverage = azure_complete_coverage()?;
    coverage.rows.clear();
    coverage.resources.clear();
    let key = cloud_key(
        "azure",
        "6f1c2a3e-0000-4000-8000-000000000001",
        "eastus",
        "Microsoft.Network/virtualNetworks",
        "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Network/virtualNetworks/net",
    )?;
    coverage.rows.push(key.clone());
    coverage
        .resources
        .push(inventory_assessment::cloud::AzureObservedResource {
            key,
            tags: Some(json!({"Application":"network-app", "native":false})),
            extended_location: None,
        });
    let groups = group_azure_applications(&coverage, "Application")?;
    assert!(groups.groups.is_empty());
    let unmapped = groups.unmapped.first();
    assert_eq!(
        unmapped.map(|resource| resource.provider),
        Some(CloudProvider::Azure)
    );
    assert_eq!(
        unmapped.map(|resource| resource.kind.as_str()),
        Some("Microsoft.Network/virtualNetworks")
    );
    assert_eq!(
        unmapped.map(|resource| resource.reason.clone()),
        Some(UnmappedReason::UnknownNativeField("tags.native".to_owned()))
    );
    assert!(unmapped.is_some_and(|resource| {
        resource
            .fields
            .iter()
            .any(|field| field.key == "tags.native" && field.value == json!(false))
    }));
    assert!(unmapped.is_some_and(|resource| {
        resource
            .fields
            .iter()
            .any(|field| field.key == "tags.Application" && field.value == json!("network-app"))
    }));
    assert_eq!(unmapped.map(|resource| resource.fields.len()), Some(2));
    assert_eq!(
        unmapped.map(|resource| resource.tag_coverage),
        Some(TagCoverage::Partial)
    );
    assert_eq!(
        unmapped.map(|resource| resource.tag_source),
        Some(NativeTagSource::AzureResourceGraph)
    );
    assert_eq!(
        groups
            .unassigned
            .iter()
            .find(|row| row.resource.key.kind() == "Microsoft.Network/virtualNetworks")
            .map(|row| row.reason),
        Some(UnassignedReason::IncompleteTags)
    );
    Ok(())
}

#[test]
fn public_azure_consumer_preserves_tags_and_extended_location() -> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "azure",
        "6f1c2a3e-0000-4000-8000-000000000001",
        "eastus",
        "Microsoft.Compute/virtualMachines",
        "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourceGroups/r/providers/Microsoft.Compute/virtualMachines/vm",
    )?;
    let coverage = inventory_assessment::cloud::AzureCoverage {
        rows: vec![key.clone()],
        resources: vec![inventory_assessment::cloud::AzureObservedResource {
            key,
            tags: Some(json!({"Application":"payments"})),
            extended_location: Some(json!({"name":"zone-1"})),
        }],
        scopes: BTreeMap::from([(
            "6f1c2a3e-0000-4000-8000-000000000001".to_owned(),
            ScopeOutcome::Complete,
        )]),
        errors: Vec::new(),
        captured_bodies: BTreeMap::new(),
        adapter_errors: BTreeMap::new(),
    };
    let groups = group_azure_applications(&coverage, "Application")?;
    assert!(groups.groups.is_empty());
    assert_eq!(
        groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::NativeFieldsPresent)
    );
    let fields = groups
        .unassigned
        .first()
        .map(|row| row.resource.native_fields.as_slice());
    assert_eq!(
        fields
            .and_then(|item_fields| item_fields.first())
            .map(|field| field.key.as_str()),
        Some("extendedLocation")
    );
    assert_eq!(
        fields
            .and_then(|item_fields| item_fields.first())
            .map(|field| &field.value),
        Some(&json!({"name":"zone-1"}))
    );
    assert_eq!(
        groups
            .unmapped
            .first()
            .map(|resource| resource.reason.clone()),
        Some(UnmappedReason::UnknownNativeField(
            "extendedLocation".to_owned()
        ))
    );
    assert_eq!(
        groups
            .unmapped
            .first()
            .map(|resource| resource.tag_coverage),
        Some(TagCoverage::Complete)
    );
    assert_eq!(
        groups.unmapped.first().map(|resource| resource.tag_source),
        Some(NativeTagSource::AzureResourceGraph)
    );
    Ok(())
}

#[test]
fn public_gcp_watch_list_does_not_promote_unlisted_fields_to_evidence() -> Result<(), Box<dyn Error>>
{
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Disk",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/disks/data",
    )?;
    let coverage = inventory_assessment::cloud::GcpCoverage {
        assets: vec![key.clone()],
        resources: vec![inventory_assessment::cloud::GcpObservedAsset {
            key,
            labels: Some(json!({"Application":"payments", "raw":"preserved"})),
        }],
        scopes: BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
        errors: Vec::new(),
    };
    let groups = group_gcp_applications(&coverage, "Application")?;
    assert_eq!(
        groups.unmapped.first().map(|row| row.reason.clone()),
        Some(UnmappedReason::UnknownKind)
    );
    assert!(groups.unmapped.first().is_some_and(|row| {
        row.fields
            .iter()
            .any(|field| field.key == "labels.Application" && field.value == json!("payments"))
    }));
    assert_eq!(
        groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::UnsupportedKind)
    );
    Ok(())
}

#[test]
fn public_gcp_consumer_retains_unmapped_provider_assets() -> Result<(), Box<dyn Error>> {
    let mut coverage = gcp_complete_coverage()?;
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Disk",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/disks/data",
    )?;
    coverage.assets.push(key.clone());
    coverage
        .resources
        .push(inventory_assessment::cloud::GcpObservedAsset {
            key,
            labels: Some(json!({"native":null})),
        });
    let groups = group_gcp_applications(&coverage, "Application")?;
    assert_eq!(
        groups.groups.first().map(|group| group.resources.len()),
        Some(1)
    );
    assert_eq!(
        groups.groups.first().map(|group| group.category),
        Some(ResourceCategory::Compute)
    );
    let unmapped = groups.unmapped.first();
    assert_eq!(
        unmapped.map(|resource| resource.provider),
        Some(CloudProvider::Gcp)
    );
    assert_eq!(
        unmapped.map(|resource| resource.kind.as_str()),
        Some("compute.googleapis.com/Disk")
    );
    assert_eq!(
        unmapped
            .and_then(|resource| resource.fields.first())
            .map(|field| field.key.as_str()),
        Some("labels.native")
    );
    assert_eq!(
        unmapped
            .and_then(|resource| resource.fields.first())
            .map(|field| &field.value),
        Some(&json!(null))
    );
    Ok(())
}

#[test]
fn public_gcp_consumer_keeps_partial_raw_labels_unassigned() -> Result<(), Box<dyn Error>> {
    let key = cloud_key(
        "gcp",
        "123456789012",
        "us-central1-a",
        "compute.googleapis.com/Instance",
        "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/vm",
    )?;
    let coverage = inventory_assessment::cloud::GcpCoverage {
        assets: vec![key.clone()],
        resources: vec![inventory_assessment::cloud::GcpObservedAsset {
            key,
            labels: Some(json!({"Application":"payments", "raw":false})),
        }],
        scopes: BTreeMap::from([("123456789012".to_owned(), ScopeOutcome::Complete)]),
        errors: Vec::new(),
    };
    let groups = group_gcp_applications(&coverage, "Application")?;
    assert!(groups.groups.is_empty());
    assert_eq!(
        groups.unassigned.first().map(|row| row.reason),
        Some(UnassignedReason::IncompleteTags)
    );
    assert_eq!(
        groups
            .unassigned
            .first()
            .and_then(|row| row.resource.native_fields.first())
            .map(|field| field.key.as_str()),
        Some("labels.raw")
    );
    Ok(())
}

#[test]
fn azure_resource_graph_lowercase_types_map_to_categories() -> Result<(), Box<dyn Error>> {
    let subscription = "6f1c2a3e-0000-4000-8000-000000000001";
    let mut coverage = azure_complete_coverage()?;
    coverage.rows.clear();
    coverage.resources.clear();
    for (kind, id) in [
        (
            "microsoft.compute/virtualmachines",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourcegroups/r/providers/microsoft.compute/virtualmachines/vm",
        ),
        (
            "microsoft.network/virtualnetworks",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourcegroups/r/providers/microsoft.network/virtualnetworks/net",
        ),
        (
            "microsoft.storage/storageaccounts",
            "/subscriptions/6f1c2a3e-0000-4000-8000-000000000001/resourcegroups/r/providers/microsoft.storage/storageaccounts/store",
        ),
    ] {
        let key = cloud_key("azure", subscription, "eastus", kind, id)?;
        coverage.rows.push(key.clone());
        coverage
            .resources
            .push(inventory_assessment::cloud::AzureObservedResource {
                key,
                tags: Some(json!({"Application":"checkout"})),
                extended_location: None,
            });
    }
    let groups = group_azure_applications(&coverage, "Application")?;
    for category in [
        ResourceCategory::Compute,
        ResourceCategory::Network,
        ResourceCategory::Storage,
    ] {
        let members = group_for(&groups, "checkout", category).map(|group| group.resources.len());
        if members != Some(1) {
            return Err(format!("{category:?} had {members:?} members: {groups:?}").into());
        }
    }
    if !groups.unassigned.is_empty() || !groups.unmapped.is_empty() {
        return Err(format!("lowercase Azure kinds were not mapped: {groups:?}").into());
    }
    Ok(())
}

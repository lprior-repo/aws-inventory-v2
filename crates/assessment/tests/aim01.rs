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

use inventory_assessment::cloud::{
    CloudKeyError, CloudProvider, CloudResourceIndex, CloudResourceKey, CloudResourceParts,
    decide_provider, key_from_parts,
};
use inventory_fleet_core::Partition;

#[test]
fn provider_key_namespace_preserves_cloud_identity_dimensions() -> Result<(), CloudKeyError> {
    let id = "same-resource-id";
    let aws = key_from_parts(
        Some("aws"),
        "123456789012",
        "us-east-1",
        "AWS::EC2::VPC",
        id,
    )?;
    let azure = key_from_parts(
        Some("azure"),
        "6f1c2a3e-0000-4000-8000-000000000001",
        "eastus",
        "Microsoft.Compute/virtualMachines",
        id,
    )?;
    let gcp = key_from_parts(
        Some("gcp"),
        "123456789012",
        "us-central1",
        "compute.googleapis.com/Instance",
        id,
    )?;
    assert_eq!(aws.provider(), CloudProvider::Aws);
    assert_eq!(azure.provider(), CloudProvider::Azure);
    assert_eq!(gcp.provider(), CloudProvider::Gcp);
    assert_eq!(aws.id(), id);
    assert_eq!(azure.id(), id);
    assert_eq!(gcp.id(), id);
    assert_ne!(aws, azure);
    assert_ne!(azure, gcp);
    assert_ne!(aws.digest(), azure.digest());
    assert_ne!(azure.digest(), gcp.digest());
    Ok(())
}

#[test]
fn aws_constructor_paths_share_default_global_identity_and_digest() -> Result<(), CloudKeyError> {
    let scope = "123456789012";
    let kind = "AWS::EC2::VPC";
    let id = "same-resource-id";
    let public = key_from_parts(Some("aws"), scope, "global", kind, id)?;
    let default_partition = CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some("aws"),
        partition: Partition::Aws,
        scope,
        location: "global",
        kind,
        id,
    })?;
    let legacy = CloudResourceKey::from_legacy_aws(inventory_core::inventory::ResourceKey {
        account: inventory_core::inventory::AccountId::parse(scope)
            .map_err(|_| CloudKeyError::Scope)?,
        region: inventory_core::inventory::Region::parse("global")
            .map_err(|_| CloudKeyError::Location)?,
        kind: inventory_core::inventory::Kind::parse(kind).map_err(|_| CloudKeyError::Kind)?,
        id: inventory_core::inventory::ResourceId::parse(id).map_err(|_| CloudKeyError::Id)?,
    });
    assert_eq!(public, default_partition);
    assert_eq!(default_partition, legacy);
    assert_eq!(public.digest(), legacy.digest());

    let mut index = CloudResourceIndex::default();
    index.insert_legacy_aws(
        inventory_core::inventory::ResourceKey {
            account: inventory_core::inventory::AccountId::parse(scope)
                .map_err(|_| CloudKeyError::Scope)?,
            region: inventory_core::inventory::Region::parse("global")
                .map_err(|_| CloudKeyError::Location)?,
            kind: inventory_core::inventory::Kind::parse(kind).map_err(|_| CloudKeyError::Kind)?,
            id: inventory_core::inventory::ResourceId::parse(id).map_err(|_| CloudKeyError::Id)?,
        },
        "legacy value",
    );
    assert_eq!(index.get(&public), Some(&"legacy value"));
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope,
            location: "global",
            kind,
            id,
        })?,
        Some(&"legacy value")
    );

    let china = CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some("aws"),
        partition: Partition::AwsCn,
        scope,
        location: "global",
        kind,
        id,
    })?;
    assert_ne!(china, legacy);
    assert_ne!(china.digest(), legacy.digest());
    index.insert(china.clone(), "china value");
    assert_eq!(index.get(&china), Some(&"china value"));
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::AwsCn,
            scope,
            location: "global",
            kind,
            id,
        })?,
        Some(&"china value")
    );
    Ok(())
}

#[test]
fn public_index_lookup_keeps_aws_global_partitions_distinct() -> Result<(), CloudKeyError> {
    let id = "same-resource-id";
    let keys = [
        CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "global",
            kind: "AWS::EC2::VPC",
            id,
        })?,
        CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::AwsCn,
            scope: "123456789012",
            location: "global",
            kind: "AWS::EC2::VPC",
            id,
        })?,
        CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::AwsUsGov,
            scope: "123456789012",
            location: "global",
            kind: "AWS::EC2::VPC",
            id,
        })?,
    ];
    let [aws, china, gov] = keys;
    assert_ne!(aws, china);
    assert_ne!(china, gov);
    assert_ne!(aws.digest(), china.digest());
    assert_ne!(china.digest(), gov.digest());
    let mut index = CloudResourceIndex::default();
    index.insert(aws.clone(), "aws global");
    index.insert(china.clone(), "china global");
    index.insert(gov.clone(), "gov global");
    assert_eq!(index.get(&aws), Some(&"aws global"));
    assert_eq!(index.get(&china), Some(&"china global"));
    assert_eq!(index.get(&gov), Some(&"gov global"));
    for (partition, expected) in [
        (Partition::Aws, "aws global"),
        (Partition::AwsCn, "china global"),
        (Partition::AwsUsGov, "gov global"),
    ] {
        assert_eq!(
            index.get_parts(&CloudResourceParts {
                provider: Some("aws"),
                partition,
                scope: "123456789012",
                location: "global",
                kind: "AWS::EC2::VPC",
                id,
            })?,
            Some(&expected)
        );
    }
    Ok(())
}

#[test]
fn rejected_public_insert_preserves_previous_value() -> Result<(), CloudKeyError> {
    let mut index = CloudResourceIndex::default();
    index
        .insert_parts(
            CloudResourceParts {
                provider: Some("aws"),
                partition: Partition::Aws,
                scope: "123456789012",
                location: "us-east-1",
                kind: "AWS::EC2::VPC",
                id: "vpc-0123456789abcdef0",
            },
            "published value",
        )
        .map_err(|failure| failure.error())?;
    let error = index
        .insert_parts(
            CloudResourceParts {
                provider: Some("AWS"),
                partition: Partition::Aws,
                scope: "123456789012",
                location: "us-east-1",
                kind: "AWS::EC2::VPC",
                id: "not published",
            },
            "rejected value",
        )
        .unwrap_err();
    assert_eq!(error.error(), CloudKeyError::UnknownProvider);
    assert_eq!(error.into_parts().1, "rejected value");
    assert_eq!(index.len(), 1);
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "vpc-0123456789abcdef0",
        }),
        Ok(Some(&"published value"))
    );
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "not published",
        }),
        Ok(None)
    );
    Ok(())
}

#[test]
fn malformed_provider_and_missing_provider_are_publicly_rejected() {
    assert_eq!(decide_provider(None), Err(CloudKeyError::MissingProvider));
    for provider in ["AWS", "", "unknown", " aws"] {
        assert_eq!(
            decide_provider(Some(provider)),
            Err(CloudKeyError::UnknownProvider)
        );
    }
}

#[test]
fn public_provider_enum_and_key_expose_expected_provider() -> Result<(), CloudKeyError> {
    let cases = [
        ("aws", CloudProvider::Aws),
        ("azure", CloudProvider::Azure),
        ("gcp", CloudProvider::Gcp),
    ];
    for (raw, expected) in cases {
        assert_eq!(decide_provider(Some(raw)), Ok(expected));
    }
    let key = CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some("aws"),
        partition: Partition::Aws,
        scope: "123456789012",
        location: "us-east-1",
        kind: "AWS::EC2::VPC",
        id: "vpc-0123456789abcdef0",
    })?;
    assert_eq!(key.provider(), CloudProvider::Aws);
    assert_eq!(key.partition(), None);
    Ok(())
}

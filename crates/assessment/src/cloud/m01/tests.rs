use super::*;
use proptest::prelude::*;

const AZURE_SCOPE: &str = "6f1c2a3e-0000-4000-8000-000000000001";
const SHARED_ID: &str = "same-resource-id";

#[test]
fn public_api_preserves_aws_digest_and_lookup() -> Result<(), CloudKeyError> {
    let key = key_from_parts(
        Some("aws"),
        "123456789012",
        "us-east-1",
        "AWS::EC2::VPC",
        "vpc-0123456789abcdef0",
    )?;
    assert_eq!(key.provider(), CloudProvider::Aws);
    assert_eq!(
        key.digest(),
        hex32("89132cc01f708de54ac66e0e708c46b3c8b39f728e973666a475c90ab0284ad3")
    );
    let mut index = CloudResourceIndex::default();
    index.insert(key.clone(), "fixture result");
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "vpc-0123456789abcdef0",
        }),
        Ok(Some(&"fixture result"))
    );
    Ok(())
}

#[test]
fn missing_provider_after_success_keeps_the_published_entry_unchanged() -> Result<(), CloudKeyError>
{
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
            7_u8,
        )
        .map_err(|failure| failure.error())?;
    let rejected = index.insert_parts(
        CloudResourceParts {
            provider: None,
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "different-id",
        },
        9_u8,
    );
    let Err(failure) = rejected else {
        return Err(CloudKeyError::UnknownProvider);
    };
    let (error, unpublished) = failure.into_parts();
    assert_eq!(error, CloudKeyError::MissingProvider);
    assert_eq!(unpublished, 9);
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
        Ok(Some(&7_u8))
    );
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "different-id",
        }),
        Ok(None)
    );
    assert_recovered_insert_keeps_previous_value(&mut index)?;
    Ok(())
}

fn assert_recovered_insert_keeps_previous_value(
    index: &mut CloudResourceIndex<u8>,
) -> Result<(), CloudKeyError> {
    assert_eq!(
        index.insert_parts(
            CloudResourceParts {
                provider: Some("aws"),
                partition: Partition::Aws,
                scope: "123456789012",
                location: "us-east-1",
                kind: "AWS::EC2::VPC",
                id: "different-id",
            },
            11_u8,
        ),
        Ok(None)
    );
    assert_eq!(index.len(), 2);
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "vpc-0123456789abcdef0",
        }),
        Ok(Some(&7_u8))
    );
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "different-id",
        }),
        Ok(Some(&11_u8))
    );
    Ok(())
}

#[test]
fn id_limits_apply_to_aws_azure_and_gcp_key_construction() {
    let max = "x".repeat(MAX_RESOURCE_ID_BYTES);
    let over = "x".repeat(MAX_RESOURCE_ID_BYTES + 1);
    let cases = [
        ("aws", "123456789012", "us-east-1", "AWS::EC2::VPC"),
        (
            "azure",
            AZURE_SCOPE,
            "eastus",
            "Microsoft.Compute/virtualMachines",
        ),
        (
            "gcp",
            "123456789012",
            "us-central1",
            "compute.googleapis.com/Instance",
        ),
    ];
    for (provider, scope, location, kind) in cases {
        assert!(key_from_parts(Some(provider), scope, location, kind, &max).is_ok());
        assert_eq!(
            key_from_parts(Some(provider), scope, location, kind, &over),
            Err(CloudKeyError::Id),
        );
    }
}

#[test]
fn explicit_provider_schema_rejects_malformed_provider_values() {
    assert_eq!(decide_provider(None), Err(CloudKeyError::MissingProvider));
    assert_eq!("aws".parse::<CloudProvider>(), Ok(CloudProvider::Aws));
    assert_eq!(
        CloudKeyError::MissingProvider.to_string(),
        "MissingProvider"
    );
    assert_eq!(
        CloudKeyError::UnknownProvider.to_string(),
        "UnknownProvider"
    );
    assert_eq!("azure".parse::<CloudProvider>(), Ok(CloudProvider::Azure));
    assert_eq!("gcp".parse::<CloudProvider>(), Ok(CloudProvider::Gcp));
    assert_eq!(
        "AWS".parse::<CloudProvider>(),
        Err(CloudKeyError::UnknownProvider)
    );
    for provider in ["AWS", "", "unknown", " aws"] {
        assert_eq!(
            decide_provider(Some(provider)),
            Err(CloudKeyError::UnknownProvider)
        );
        assert_eq!(
            key_from_parts(
                Some(provider),
                "123456789012",
                "us-east-1",
                "AWS::EC2::VPC",
                "id",
            ),
            Err(CloudKeyError::UnknownProvider)
        );
    }
}

#[test]
fn all_identity_dimensions_are_retained_by_provider_keys() -> Result<(), CloudKeyError> {
    let aws_global = key_from_parts(Some("aws"), "123456789012", "global", "AWS::EC2::VPC", "id")?;
    assert_eq!(aws_global.provider(), CloudProvider::Aws);
    assert_eq!(aws_global.location(), "global");
    let aws = key_from_parts(
        Some("aws"),
        "123456789012",
        "us-east-1",
        "AWS::EC2::VPC",
        SHARED_ID,
    )?;
    let global = ResourceIdentity::new("123456789012", "global", "AWS::EC2::VPC", SHARED_ID)
        .map_err(|_| CloudKeyError::Scope)?;
    let global_aws = CloudResourceKey::from_legacy_snapshot(Partition::Aws, &global)?;
    assert_eq!(global_aws.partition(), Some(Partition::Aws));
    let azure = key_from_parts(
        Some("azure"),
        AZURE_SCOPE,
        "eastus",
        "Microsoft.Compute/virtualMachines",
        SHARED_ID,
    )?;
    let gcp = key_from_parts(
        Some("gcp"),
        "123456789012",
        "us-central1",
        "compute.googleapis.com/Instance",
        SHARED_ID,
    )?;
    assert_eq!(aws.id(), SHARED_ID);
    assert_eq!(azure.id(), SHARED_ID);
    assert_eq!(gcp.id(), SHARED_ID);
    assert_eq!(azure.scope(), AZURE_SCOPE);
    assert_eq!(gcp.scope(), "123456789012");
    assert_ne!(aws, azure);
    assert_ne!(azure, gcp);
    assert_ne!(aws.digest(), azure.digest());
    assert_ne!(azure.digest(), gcp.digest());
    let mut index = CloudResourceIndex::default();
    index.insert(aws.clone(), "aws");
    index.insert(azure.clone(), "azure");
    index.insert(gcp.clone(), "gcp");
    assert_eq!(index.len(), 3);
    assert_eq!(index.get(&aws), Some(&"aws"));
    assert_eq!(index.get(&azure), Some(&"azure"));
    assert_eq!(index.get(&gcp), Some(&"gcp"));
    Ok(())
}

#[test]
fn independent_digest_oracles_cover_aws_gcp_and_legacy_domain() -> Result<(), CloudKeyError> {
    let aws = key_from_parts(
        Some("aws"),
        "123456789012",
        "us-east-1",
        "AWS::EC2::VPC",
        "vpc-0123456789abcdef0",
    )?;
    assert_eq!(
        aws.digest(),
        hex32("89132cc01f708de54ac66e0e708c46b3c8b39f728e973666a475c90ab0284ad3")
    );
    let gcp = key_from_parts(
        Some("gcp"),
        "123456789012",
        "us-central1",
        "compute.googleapis.com/Instance",
        "1234567890123456789",
    )?;
    assert_eq!(
        gcp.digest(),
        hex32("2ac907d94142a30e28119673d466f91a79bfc8525b5f149da50fda4f7780c05d")
    );
    let aws_cloud = digest_parts(
        CloudProvider::Aws,
        "123456789012",
        "us-central1",
        "compute.googleapis.com/Instance",
        "1234567890123456789",
    );
    let legacy_synthetic = legacy_digest_parts(
        "123456789012",
        "us-central1",
        "compute.googleapis.com/Instance",
        "1234567890123456789",
    );
    assert_eq!(
        aws_cloud,
        hex32("80b89144090def8591df3cc8f850b7153b7eed551aa7fb32de195243d5598eb7")
    );
    assert_eq!(
        legacy_synthetic,
        hex32("9eca31eb1216fe99b4dd825591d58ba6062207ff2161a1477eccf82f7a5d3c88")
    );
    assert_ne!(gcp.digest(), aws_cloud);
    assert_ne!(gcp.digest(), legacy_synthetic);
    assert_ne!(aws_cloud, legacy_synthetic);
    Ok(())
}

#[test]
fn id_byte_limits_and_adjacent_invalid_inputs_are_rejected() -> Result<(), CloudKeyError> {
    let max_id = "x".repeat(MAX_RESOURCE_ID_BYTES);
    let over_id = "x".repeat(MAX_RESOURCE_ID_BYTES + 1);
    assert!(
        key_from_parts(
            Some("aws"),
            "123456789012",
            "us-east-1",
            "AWS::EC2::VPC",
            &max_id,
        )
        .is_ok()
    );
    assert_eq!(
        key_from_parts(
            Some("aws"),
            "123456789012",
            "us-east-1",
            "AWS::EC2::VPC",
            &over_id,
        ),
        Err(CloudKeyError::Id)
    );
    assert_eq!(
        key_from_parts(
            Some("aws"),
            "123456789012",
            "us-east-1",
            "AWS::EC2::VPC",
            "a\0b",
        ),
        Err(CloudKeyError::Id)
    );
    assert_eq!(
        key_from_parts(
            Some("aws"),
            "12345678901",
            "us-east-1",
            "AWS::EC2::VPC",
            "id"
        ),
        Err(CloudKeyError::Scope)
    );
    assert_eq!(
        key_from_parts(
            Some("azure"),
            "6f1c2a3e-0000-4000-8000-00000000001",
            "eastus",
            "Microsoft.Compute/virtualMachines",
            "id"
        ),
        Err(CloudKeyError::Scope)
    );
    assert_eq!(
        key_from_parts(
            Some("gcp"),
            "my-project-1",
            "us-central1",
            "compute.googleapis.com/Instance",
            "id"
        ),
        Err(CloudKeyError::Scope)
    );
    Ok(())
}

#[test]
fn aws_snapshot_consumer_migrates_partitioned_identity_and_keeps_global_rule()
-> Result<(), CloudKeyError> {
    assert_eq!(
        CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "cn-north-1",
            kind: "AWS::EC2::VPC",
            id: "x",
        }),
        Err(CloudKeyError::Location)
    );
    assert_eq!(
        CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::AwsCn,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "x",
        }),
        Err(CloudKeyError::Location)
    );
    let identity = ResourceIdentity::new(
        "123456789012",
        "cn-north-1",
        "AWS::EC2::VPC",
        "vpc-0123456789abcdef0",
    )
    .map_err(|_| CloudKeyError::Scope)?;
    let mut index = CloudResourceIndex::default();
    assert_eq!(
        index.insert_legacy_snapshot(Partition::Aws, &identity, "unreachable"),
        Err(CloudKeyError::Location)
    );
    index.insert_legacy_snapshot(Partition::AwsCn, &identity, "China inventory")?;
    assert_eq!(index.len(), 1);
    assert_eq!(
        index.get_legacy_snapshot(Partition::AwsCn, &identity)?,
        Some(&"China inventory")
    );
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::AwsCn,
            scope: "123456789012",
            location: "cn-north-1",
            kind: "AWS::EC2::VPC",
            id: "vpc-0123456789abcdef0",
        })?,
        Some(&"China inventory")
    );
    let global = ResourceIdentity::new(
        "123456789012",
        "global",
        "AWS::EC2::VPC",
        "vpc-0123456789abcdef0",
    )
    .map_err(|_| CloudKeyError::Scope)?;
    assert_global_partition_snapshots(&mut index, &global)?;
    Ok(())
}

fn assert_global_partition_snapshots(
    index: &mut CloudResourceIndex<&'static str>,
    identity: &ResourceIdentity,
) -> Result<(), CloudKeyError> {
    for (partition, value) in [
        (Partition::Aws, "global inventory"),
        (Partition::AwsCn, "China global inventory"),
        (Partition::AwsUsGov, "Gov global inventory"),
    ] {
        index.insert_legacy_snapshot(partition, identity, value)?;
    }
    assert_eq!(index.len(), 4);
    let [aws, china, gov] = [
        CloudResourceKey::from_legacy_snapshot(Partition::Aws, identity)?,
        CloudResourceKey::from_legacy_snapshot(Partition::AwsCn, identity)?,
        CloudResourceKey::from_legacy_snapshot(Partition::AwsUsGov, identity)?,
    ];
    let expected = [
        (Partition::Aws, &aws, "global inventory"),
        (Partition::AwsCn, &china, "China global inventory"),
        (Partition::AwsUsGov, &gov, "Gov global inventory"),
    ];
    for (partition, key, value) in expected {
        assert_eq!(key.partition(), Some(partition));
        assert_eq!(index.get(key), Some(&value));
        assert_eq!(
            index.get_legacy_snapshot(partition, identity)?,
            Some(&value)
        );
        assert_eq!(
            index.get_parts(&CloudResourceParts {
                provider: Some("aws"),
                partition,
                scope: "123456789012",
                location: "global",
                kind: "AWS::EC2::VPC",
                id: "vpc-0123456789abcdef0",
            })?,
            Some(&value)
        );
    }
    assert_ne!(aws, china);
    assert_ne!(china, gov);
    assert_ne!(aws.digest(), china.digest());
    assert_ne!(china.digest(), gov.digest());
    Ok(())
}

fn digest_parts(
    provider: CloudProvider,
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/cloud-resource-key/v1\0");
    for part in [provider.as_str(), scope, location, kind, id] {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    *hasher.finalize().as_bytes()
}

fn legacy_digest_parts(scope: &str, location: &str, kind: &str, id: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/resource-key/v1\0");
    for part in [scope, location, kind, id] {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    *hasher.finalize().as_bytes()
}

fn hex32(hex: &str) -> [u8; 32] {
    let mut bytes = [0_u8; 32];
    for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
        if let (Some(high), Some(low)) = (pair.first(), pair.get(1)) {
            if let (Some(present_high), Some(present_low)) = (hex_nibble(*high), hex_nibble(*low)) {
                if let Some(slot) = bytes.get_mut(index) {
                    *slot = present_high * 16 + present_low;
                }
            }
        }
    }
    bytes
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(15656), ..ProptestConfig::default() })]

    #[test]
    fn provider_schema_is_exact_for_short_ascii_strings(bytes in prop::collection::vec(0_u8..=127, 0..=12)) {
        let raw = String::from_iter(bytes.iter().copied().map(char::from));
        let expected = match raw.as_str() {
            "aws" => Ok(CloudProvider::Aws),
            "azure" => Ok(CloudProvider::Azure),
            "gcp" => Ok(CloudProvider::Gcp),
            _ => Err(CloudKeyError::UnknownProvider),
        };
        prop_assert_eq!(decide_provider(Some(&raw)), expected);
    }

    #[test]
    fn aws_resource_ids_follow_the_bounded_ascii_control_rule(bytes in prop::collection::vec(0_u8..=127, 0..=32)) {
        let id = String::from_iter(bytes.iter().copied().map(char::from));
        let expected_valid = !id.is_empty() && !id.chars().any(char::is_control);
        let result = key_from_parts(Some("aws"), "123456789012", "us-east-1", "AWS::EC2::VPC", &id);
        prop_assert_eq!(result.is_ok(), expected_valid);
    }
}

#[test]
fn aws_global_parts_lookup_requires_and_uses_partition_evidence() -> Result<(), CloudKeyError> {
    let mut index = CloudResourceIndex::default();
    for (partition, value) in [
        (Partition::Aws, "aws"),
        (Partition::AwsCn, "aws-cn"),
        (Partition::AwsUsGov, "aws-us-gov"),
    ] {
        index
            .insert_parts(
                CloudResourceParts {
                    provider: Some("aws"),
                    partition,
                    scope: "123456789012",
                    location: "global",
                    kind: "AWS::EC2::VPC",
                    id: "id",
                },
                value,
            )
            .map_err(|failure| failure.error())?;
    }
    for (partition, expected) in [
        (Partition::Aws, "aws"),
        (Partition::AwsCn, "aws-cn"),
        (Partition::AwsUsGov, "aws-us-gov"),
    ] {
        assert_eq!(
            index.get_parts(&CloudResourceParts {
                provider: Some("aws"),
                partition,
                scope: "123456789012",
                location: "global",
                kind: "AWS::EC2::VPC",
                id: "id",
            })?,
            Some(&expected)
        );
    }
    assert_eq!(
        index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::AwsCn,
            scope: "123456789012",
            location: "us-east-1",
            kind: "AWS::EC2::VPC",
            id: "id",
        }),
        Err(CloudKeyError::Location)
    );
    assert_eq!(
        index
            .insert_parts(
                CloudResourceParts {
                    provider: Some("aws"),
                    partition: Partition::Aws,
                    scope: "123456789012",
                    location: "global",
                    kind: "AWS::EC2::VPC",
                    id: "id",
                },
                "overwritten",
            )
            .map_err(|failure| failure.error())?,
        Some("aws")
    );
    Ok(())
}

#[test]
fn aws_legacy_key_and_snapshot_key_have_stable_legacy_and_partitioned_digests()
-> Result<(), CloudKeyError> {
    let global_key = ResourceKey {
        account: AccountId::parse("123456789012").map_err(|_| CloudKeyError::Scope)?,
        region: Region::parse("global").map_err(|_| CloudKeyError::Location)?,
        kind: Kind::parse("AWS::EC2::VPC").map_err(|_| CloudKeyError::Kind)?,
        id: ResourceId::parse("vpc-0123456789abcdef0").map_err(|_| CloudKeyError::Id)?,
    };
    let legacy_digest = *global_key.digest().as_bytes();
    let wrapped_global = CloudResourceKey::from_legacy_aws(global_key.clone());
    assert_eq!(wrapped_global.digest(), legacy_digest);
    let mut legacy_index = CloudResourceIndex::default();
    legacy_index.insert_legacy_aws(global_key, "legacy global");
    assert_eq!(
        legacy_index.get_parts(&CloudResourceParts {
            provider: Some("aws"),
            partition: Partition::Aws,
            scope: "123456789012",
            location: "global",
            kind: "AWS::EC2::VPC",
            id: "vpc-0123456789abcdef0",
        })?,
        Some(&"legacy global")
    );
    let snapshot_identity = ResourceIdentity::new(
        "123456789012",
        "us-east-1",
        "AWS::EC2::VPC",
        "vpc-0123456789abcdef0",
    )
    .map_err(|_| CloudKeyError::Scope)?;
    let snapshot_key = CloudResourceKey::from_legacy_snapshot(Partition::Aws, &snapshot_identity)?;
    let snapshot_legacy_key = ResourceKey {
        account: AccountId::parse(snapshot_identity.account()).map_err(|_| CloudKeyError::Scope)?,
        region: Region::parse(snapshot_identity.region()).map_err(|_| CloudKeyError::Location)?,
        kind: Kind::parse(snapshot_identity.kind()).map_err(|_| CloudKeyError::Kind)?,
        id: ResourceId::parse(snapshot_identity.id()).map_err(|_| CloudKeyError::Id)?,
    };
    assert_eq!(
        snapshot_key.digest(),
        *snapshot_legacy_key.digest().as_bytes()
    );
    assert_eq!(
        snapshot_key.digest(),
        hex32("89132cc01f708de54ac66e0e708c46b3c8b39f728e973666a475c90ab0284ad3")
    );
    let global = ResourceIdentity::new(
        "123456789012",
        "global",
        "AWS::EC2::VPC",
        "vpc-0123456789abcdef0",
    )
    .map_err(|_| CloudKeyError::Scope)?;
    let aws = CloudResourceKey::from_legacy_snapshot(Partition::Aws, &global)?;
    let china = CloudResourceKey::from_legacy_snapshot(Partition::AwsCn, &global)?;
    assert_ne!(aws, china);
    assert_ne!(aws.digest(), china.digest());
    Ok(())
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}
#[test]
fn gcp_kind_double_slash_is_rejected() {
    assert_eq!(
        key_from_parts(
            Some("gcp"),
            "123456789012",
            "us-central1",
            "compute.googleapis.com//Instance",
            "id",
        ),
        Err(CloudKeyError::Kind)
    );
    assert!(
        key_from_parts(
            Some("gcp"),
            "123456789012",
            "us-central1",
            "compute.googleapis.com/Instance",
            "id",
        )
        .is_ok()
    );
}

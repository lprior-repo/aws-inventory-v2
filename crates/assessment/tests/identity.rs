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

use inventory_assessment::snapshot::{IdentityMismatch, SnapshotIdentity};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use sha2::{Digest, Sha256};

#[test]
fn catalog_opens_only_the_matching_payload() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let expected = SnapshotIdentity::for_catalog(Partition::AwsCn, &catalog);
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    check_payload(expected, &digest);
    Ok(())
}

fn check_payload(expected: SnapshotIdentity<'_>, digest: &[u8; 32]) {
    let mut header = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: digest,
    };
    let mut payload = b"AB".iter().copied();
    assert_eq!(expected.open(1, &header, || payload.next()), Ok(Some(b'A')));
    for major in [0, 2, u16::MAX] {
        assert_eq!(
            expected.open(major, &header, || payload.next()),
            Err(IdentityMismatch {
                major,
                partition_matches: true,
                catalog_matches: true,
            })
        );
    }
    for partition in [Partition::Aws, Partition::AwsUsGov] {
        header.partition = partition;
        assert_eq!(
            expected.open(1, &header, || payload.next()),
            Err(IdentityMismatch {
                major: 1,
                partition_matches: false,
                catalog_matches: true,
            })
        );
    }
    header.partition = Partition::AwsCn;
    assert_eq!(expected.open(1, &header, || payload.next()), Ok(Some(b'B')));
}

#[test]
fn each_digest_position_prevents_a_read() {
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &[0; 32],
    };
    for position in 0..32 {
        let mut bytes = [0_u8; 32];
        if let Some(byte) = bytes.get_mut(position) {
            *byte = 1;
        }
        let observed = SnapshotIdentity {
            partition: Partition::Aws,
            catalog_digest: &bytes,
        };
        let mut read = false;
        assert_eq!(
            expected.open(1, &observed, || read = true),
            Err(IdentityMismatch {
                major: 1,
                partition_matches: true,
                catalog_matches: false,
            })
        );
        assert!(!read);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(7391), ..ProptestConfig::default() })]
    #[test]
    fn admission_preserves_the_payload_only_for_v1(
        major in prop_oneof![Just(1_u16), any::<u16>()],
        bytes in any::<[u8; 32]>(),
        same_partition in any::<bool>(),
        same_digest in any::<bool>(),
    ) {
        let expected = SnapshotIdentity { partition: Partition::AwsUsGov, catalog_digest: &bytes };
        let changed = bytes.map(|b| !b);
        let observed = SnapshotIdentity {
            partition: if same_partition { Partition::AwsUsGov } else { Partition::Aws },
            catalog_digest: if same_digest { &bytes } else { &changed },
        };
        let mut payload = Some(29);
        let result = expected.open(major, &observed, || payload.take());
        match (major, same_partition, same_digest) {
            (1, true, true) => prop_assert_eq!((result, payload), (Ok(Some(29)), None)),
            _ => prop_assert_eq!((result, payload), (Err(IdentityMismatch {
                major, partition_matches: same_partition, catalog_matches: same_digest,
            }), Some(29))),
        }
    }
}

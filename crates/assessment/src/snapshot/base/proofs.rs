use super::{IdentityMismatch, Partition, SnapshotIdentity};

fn partition() -> Partition {
    match kani::any::<u8>() {
        0 => Partition::Aws,
        1 => Partition::AwsCn,
        _ => Partition::AwsUsGov,
    }
}

#[kani::proof]
#[kani::unwind(34)]
fn admit_only_matching_v1_before_payload() {
    let major: u16 = kani::any();
    let wanted: [u8; 32] = kani::any();
    let actual: [u8; 32] = kani::any();
    let expected = SnapshotIdentity {
        partition: partition(),
        catalog_digest: &wanted,
    };
    let observed = SnapshotIdentity {
        partition: partition(),
        catalog_digest: &actual,
    };
    let mut read = false;
    let outcome = expected.open(major, &observed, || {
        read = true;
        17_u8
    });
    let partition_matches = expected.partition == observed.partition;
    let catalog_matches = wanted.iter().zip(&actual).all(|(a, b)| a == b);
    if major == 1 && partition_matches && catalog_matches {
        assert!(read && outcome == Ok(17));
    } else {
        assert!(
            !read
                && outcome
                    == Err(IdentityMismatch {
                        major,
                        partition_matches,
                        catalog_matches
                    })
        );
    }
    kani::cover!(read, "admitted matching header");
    kani::cover!(
        major == 0 && partition_matches && catalog_matches,
        "zero major"
    );
    kani::cover!(
        major == 2 && partition_matches && catalog_matches,
        "next major"
    );
    kani::cover!(
        major == u16::MAX && partition_matches && catalog_matches,
        "max major"
    );
    kani::cover!(
        major == 1 && !partition_matches && catalog_matches,
        "partition only"
    );
    kani::cover!(
        major == 1
            && partition_matches
            && wanted[..31] == actual[..31]
            && wanted[31] == 0
            && actual[31] == 1,
        "adjacent catalog digests"
    );
}

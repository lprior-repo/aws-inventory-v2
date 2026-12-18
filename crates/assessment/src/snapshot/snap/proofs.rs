use super::{
    SnapshotError, SnapshotIdentity, decision, open, preflight_frame, s01::SectionCodec,
    s01::SectionFrame, s01::SectionKind,
};
use inventory_fleet_core::Partition;

const OVERSIZED_FRAME_DIRECTORY: [u8; 54] = [
    0x84, 0x01, 0x01, 0x01, 0x81, 0x87, 0x00, 0x01, 0x01, 0x01, 0x00, 0x1b, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x58, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
];

#[kani::proof]
#[kani::unwind(8)]
fn snapshot_admission_rejects_catalog_skew_after_success() {
    let major: u16 = kani::any();
    let partition_matches: bool = kani::any();
    let catalog_matches: bool = kani::any();
    let admitted = decision::interpretation_admitted(major, partition_matches, catalog_matches);
    assert_eq!(admitted, major == 1 && partition_matches && catalog_matches);
    kani::cover!(admitted);
    kani::cover!(major == 1 && partition_matches && !catalog_matches && !admitted);
    kani::cover!(major != 1 && !admitted);
    kani::cover!(!partition_matches && !admitted);
    assert!(decision::interpretation_admitted(1, true, true));
    assert!(!decision::interpretation_admitted(1, true, false));
    assert!(decision::interpretation_admitted(1, true, true));
}

#[kani::proof]
#[kani::unwind(16)]
fn public_open_checks_directory_frame_limit_before_allocation() {
    let length: u64 = kani::any();
    let mut directory = OVERSIZED_FRAME_DIRECTORY;
    let encoded_length = length.to_be_bytes();
    directory[12..20].copy_from_slice(&encoded_length);
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &[0; 32],
    };
    let result = open(&expected, &directory);
    let rejected_for_size = matches!(&result, Err(SnapshotError::SectionSize));
    if length > super::super::s01::MAX_SECTION_BYTES {
        assert!(rejected_for_size);
    } else {
        assert!(!rejected_for_size);
    }
    kani::cover!(length == super::super::s01::MAX_SECTION_BYTES - 1 && !rejected_for_size);
    kani::cover!(length == super::super::s01::MAX_SECTION_BYTES && !rejected_for_size);
    kani::cover!(length == super::super::s01::MAX_SECTION_BYTES + 1 && rejected_for_size);
    kani::cover!(length == u64::MAX && rejected_for_size);
}

#[kani::proof]
#[kani::unwind(8)]
fn oversized_frame_is_refused_by_allocation_free_preflight() {
    let length: u64 = kani::any();
    let frame = SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset: 0,
        length,
        digest: [0; 32],
    };
    let result = preflight_frame(&frame, super::super::s01::MAX_SECTION_BYTES);
    assert_eq!(
        result.is_ok(),
        length <= super::super::s01::MAX_SECTION_BYTES
    );
    kani::cover!(length == super::super::s01::MAX_SECTION_BYTES - 1 && result.is_ok());
    kani::cover!(length == super::super::s01::MAX_SECTION_BYTES && result.is_ok());
    kani::cover!(
        length == super::super::s01::MAX_SECTION_BYTES + 1
            && result == Err(SnapshotError::SectionSize)
    );
    kani::cover!(length == u64::MAX && result == Err(SnapshotError::SectionSize));
}

#[kani::proof]
#[kani::unwind(16)]
fn invalid_snapshot_ranges_are_rejected_after_valid_boundary() {
    let max = super::super::s01::MAX_SECTION_BYTES;
    let valid = SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset: 0,
        length: max,
        digest: [0; 32],
    };
    assert_eq!(preflight_frame(&valid, max), Ok(()));
    kani::cover!(decision::range_admitted(valid.offset, valid.length, max));

    let invalid_offset = SectionFrame {
        offset: 2,
        length: 1,
        ..valid
    };
    let invalid_end = SectionFrame {
        offset: u64::MAX,
        length: 1,
        ..valid
    };
    assert_eq!(
        preflight_frame(&invalid_offset, 2),
        Err(SnapshotError::SectionRange)
    );
    assert_eq!(
        preflight_frame(&invalid_end, u64::MAX),
        Err(SnapshotError::SectionRange)
    );
    kani::cover!(!decision::range_admitted(
        invalid_offset.offset,
        invalid_offset.length,
        2
    ));
    kani::cover!(!decision::range_admitted(
        invalid_end.offset,
        invalid_end.length,
        u64::MAX
    ));
}

#[kani::proof]
#[kani::unwind(16)]
fn invalid_file_size_boundaries_are_rejected() {
    let maximum = super::super::s01::MAX_FILE_BYTES;
    assert!(decision::file_size_admitted(maximum - 1));
    assert!(decision::file_size_admitted(maximum));
    assert!(!decision::file_size_admitted(maximum + 1));
    assert!(!decision::file_size_admitted(u64::MAX));
    kani::cover!(decision::file_size_admitted(maximum));
    kani::cover!(!decision::file_size_admitted(maximum + 1));

    assert!(!decision::interpretation_admitted(1, true, false));
    assert!(!decision::interpretation_admitted(2, true, true));
}

use super::{
    DirectoryError, MAX_FILE_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
    decision,
};
const ZERO_BYTE_DIGEST: [u8; 32] = [
    0x6e, 0x34, 0x0b, 0x9c, 0xff, 0xb3, 0x7a, 0x98, 0x9c, 0xa5, 0x44, 0xe6, 0xbb, 0x78, 0x0a, 0x2c,
    0x78, 0x90, 0x1d, 0x3f, 0xb3, 0x37, 0x38, 0x76, 0x85, 0x11, 0xa3, 0x06, 0x17, 0xaf, 0xa0, 0x1d,
];

fn payload_frame(kind: SectionKind, offset: u64) -> SectionFrame {
    SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset,
        length: 1,
        digest: ZERO_BYTE_DIGEST,
    }
}

#[kani::proof]
#[kani::unwind(40)]
fn production_consumer_decodes_two_adjacent_frames() {
    let offset = u64::from(kani::any::<u8>());
    let first_bytes: [u8; 1] = kani::any();
    let second_bytes: [u8; 1] = kani::any();
    let first = super::VerifiedSection {
        frame: payload_frame(SectionKind::Identity, offset),
        bytes: &first_bytes,
    };
    let second = super::VerifiedSection {
        frame: payload_frame(SectionKind::Sweep, offset.saturating_add(1)),
        bytes: &second_bytes,
    };
    let observed = super::join_adjacent(first, second);
    assert_eq!(observed, Ok((first, second)));
    kani::cover!(
        first_bytes != second_bytes && observed.is_ok(),
        "distinct adjacent payloads retained"
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn production_consumer_rejects_nonadjacent_pair_after_success() {
    let first = super::VerifiedSection {
        frame: payload_frame(SectionKind::Identity, 100),
        bytes: &[0],
    };
    let mut second = super::VerifiedSection {
        frame: payload_frame(SectionKind::Sweep, 101),
        bytes: &[0],
    };
    let valid = super::join_adjacent(first, second);
    assert_eq!(valid, Ok((first, second)));
    kani::cover!(valid.is_ok(), "valid pair succeeds before invalid boundary");
    let gap = u64::from(kani::any::<u8>());
    second.frame.offset = 102_u64.saturating_add(gap);
    let invalid = super::join_adjacent(first, second);
    assert!(matches!(invalid, Err(DirectoryError::NotAdjacent)));
    kani::cover!(
        gap == 0 && matches!(invalid, Err(DirectoryError::NotAdjacent)),
        "one-byte gap rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn bounded_range_predicate_accepts_exact_end_and_rejects_overflow() {
    let offset: u64 = kani::any();
    let length: u64 = kani::any();
    let minimum: u64 = kani::any();
    let file_length: u64 = kani::any();
    let admitted = decision::range_end(offset, length)
        .is_some_and(|end| decision::range_valid(offset, end, minimum, file_length));
    let exact_end = u128::from(offset) + u128::from(length);
    assert_eq!(
        admitted,
        offset >= minimum && exact_end <= u128::from(file_length)
    );
    kani::cover!(
        admitted && offset.checked_add(length) == Some(file_length),
        "valid exact end"
    );
    kani::cover!(
        offset.checked_add(length).is_none(),
        "arithmetic overflow rejected"
    );
    kani::cover!(offset < minimum, "section begins before directory end");
    let next: u64 = kani::any();
    let adjacent =
        decision::range_end(offset, length).is_some_and(|end| decision::adjacent(end, next));
    let exact_adjacency = exact_end <= u128::from(u64::MAX) && exact_end == u128::from(next);
    assert_eq!(adjacent, exact_adjacency);
    kani::cover!(adjacent, "adjacent range admitted");
    kani::cover!(
        exact_end > u128::from(u64::MAX) && !adjacent,
        "adjacency arithmetic overflow rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn production_directory_rejects_overlap_and_overflow_after_valid_candidate() {
    let payload_digest = [0_u8; 32];
    let valid_frame = SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset: 100,
        length: 0,
        digest: payload_digest,
    };
    let valid = SectionDirectory::build(1, vec![valid_frame], 100);
    assert!(valid.is_ok());
    let invalid_length: u64 = kani::any();
    let invalid_frame = SectionFrame {
        offset: u64::MAX,
        length: invalid_length,
        ..valid_frame
    };
    let invalid = SectionDirectory::build(1, vec![invalid_frame], MAX_FILE_BYTES);
    if invalid_length > super::MAX_SECTION_BYTES {
        assert!(matches!(invalid, Err(DirectoryError::SizeLimit)));
    } else if invalid_length > 0 {
        assert!(matches!(invalid, Err(DirectoryError::ArithmeticOverflow)));
    } else {
        assert!(matches!(invalid, Err(DirectoryError::OutOfBounds)));
    }
    kani::cover!(
        invalid_length == 0 && valid.is_ok(),
        "empty section boundary"
    );
    kani::cover!(
        invalid_length > 0 && matches!(invalid, Err(DirectoryError::ArithmeticOverflow)),
        "overflow rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn production_directory_rejects_overlapping_frames() {
    let first = SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset: 100,
        length: 4,
        digest: [1; 32],
    };
    let second = SectionFrame {
        kind: SectionKind::Sweep,
        offset: 103,
        length: 1,
        ..first
    };
    let frames = vec![first, second];
    let result = SectionDirectory::build(3, frames, 110);
    assert!(matches!(result, Err(DirectoryError::Overlap)));
    kani::cover!(
        matches!(result, Err(DirectoryError::Overlap)),
        "overlap rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn production_directory_distinguishes_present_empty_from_missing() {
    let present_empty = SectionFrame {
        kind: SectionKind::Records,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset: 100,
        length: 0,
        digest: [0_u8; 32],
    };
    let present = SectionDirectory::build(SectionKind::Records.bit(), vec![present_empty], 100);
    assert!(present.is_ok());
    let absent = SectionDirectory::build(SectionKind::Records.bit(), Vec::new(), 100);
    assert!(matches!(absent, Err(DirectoryError::InvalidBitmap)));
    kani::cover!(present.is_ok(), "observed empty scope represented");
    kani::cover!(
        matches!(absent, Err(DirectoryError::InvalidBitmap)),
        "required section absent"
    );
}

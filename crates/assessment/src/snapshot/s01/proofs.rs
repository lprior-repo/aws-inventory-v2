use super::{decision, DirectoryError, SectionCodec, SectionDirectory, SectionFrame, SectionKind, MAX_FILE_BYTES};

#[kani::proof]
#[kani::unwind(16)]
fn bounded_range_predicate_accepts_exact_end_and_rejects_overflow() {
    let offset: u64 = kani::any();
    let length: u64 = kani::any();
    let minimum: u64 = kani::any();
    let file_length: u64 = kani::any();
    let admitted = decision::range_valid(offset, length, minimum, file_length);
    if admitted {
        assert!(offset >= minimum);
        assert!(offset <= file_length);
        assert!(offset.checked_add(length).is_some_and(|end| end <= file_length));
    } else if offset.checked_add(length).is_none() {
        assert!(!admitted);
    }
    kani::cover!(admitted && offset.checked_add(length) == Some(file_length), "valid exact end");
    kani::cover!(offset.checked_add(length).is_none(), "arithmetic overflow rejected");
    kani::cover!(offset < minimum, "section begins before directory end");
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
    let invalid_frame = SectionFrame { offset: u64::MAX, length: invalid_length, ..valid_frame };
    let invalid = SectionDirectory::build(1, vec![invalid_frame], MAX_FILE_BYTES);
    if invalid_length > 0 {
        assert!(matches!(invalid, Err(DirectoryError::ArithmeticOverflow) | Err(DirectoryError::OutOfBounds)));
    }
    kani::cover!(invalid_length == 0 && valid.is_ok(), "empty section boundary");
    kani::cover!(invalid_length > 0 && matches!(invalid, Err(DirectoryError::ArithmeticOverflow)), "overflow rejected");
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
    kani::cover!(matches!(result, Err(DirectoryError::Overlap)), "overlap rejected");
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
    let present = SectionDirectory::build(1 << SectionKind::Records as u8, vec![present_empty], 100);
    assert!(present.is_ok());
    let absent = SectionDirectory::build(1 << SectionKind::Records as u8, Vec::new(), 100);
    assert!(matches!(absent, Err(DirectoryError::InvalidBitmap)));
    kani::cover!(present.is_ok(), "observed empty scope represented");
    kani::cover!(matches!(absent, Err(DirectoryError::InvalidBitmap)), "required section absent");
}

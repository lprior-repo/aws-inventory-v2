use super::{
    DirectoryError, MAX_FILE_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
    decision,
};
const ZERO_BYTE_DIGEST: [u8; 32] = [
    0x6e, 0x34, 0x0b, 0x9c, 0xff, 0xb3, 0x7a, 0x98, 0x9c, 0xa5, 0x44, 0xe6, 0xbb, 0x78, 0x0a, 0x2c,
    0x78, 0x90, 0x1d, 0x3f, 0xb3, 0x37, 0x38, 0x76, 0x85, 0x11, 0xa3, 0x06, 0x17, 0xaf, 0xa0, 0x1d,
];
const ONE_BYTE_DIGEST: [u8; 32] = [
    0x4b, 0xf5, 0x12, 0x2f, 0x34, 0x45, 0x54, 0xc5, 0x3b, 0xde, 0x2e, 0xbb, 0x8c, 0xd2, 0xb7, 0xe3,
    0xd1, 0x60, 0x0a, 0xd6, 0x31, 0xc3, 0x85, 0xa5, 0xd7, 0xcc, 0xe2, 0x3c, 0x77, 0x85, 0x45, 0x9a,
];
const EMPTY_DIGEST: [u8; 32] = [
    0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9, 0x24,
    0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52, 0xb8, 0x55,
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
fn production_consumer_joins_adjacent_borrowed_sections() {
    let offset = u64::from(kani::any::<u8>());
    let first_bytes: [u8; 1] = kani::any();
    let second_bytes: [u8; 1] = kani::any();
    let first = super::VerifiedSection {
        frame: payload_frame(SectionKind::Identity, offset),
        bytes: first_bytes.as_slice(),
    };
    let second = super::VerifiedSection {
        frame: payload_frame(SectionKind::Sweep, offset + 1),
        bytes: second_bytes.as_slice(),
    };
    let observed = super::join_adjacent(
        first,
        SectionKind::Identity,
        second,
        SectionKind::Sweep,
        0,
        offset + 2,
    );
    assert_eq!(observed, Ok((first, second)));
    kani::cover!(
        first_bytes != second_bytes && observed.is_ok(),
        "distinct adjacent borrowed payloads retained"
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn production_consumer_rejects_nonadjacent_pair_after_success() {
    let first = super::VerifiedSection {
        frame: payload_frame(SectionKind::Identity, 100),
        bytes: &[0_u8],
    };
    let second = super::VerifiedSection {
        frame: payload_frame(SectionKind::Sweep, 101),
        bytes: &[0_u8],
    };
    let valid = super::join_adjacent(
        first,
        SectionKind::Identity,
        second,
        SectionKind::Sweep,
        0,
        400,
    );
    assert_eq!(valid, Ok((first, second)));
    kani::cover!(valid.is_ok(), "valid pair succeeds before invalid boundary");
    let gap = u64::from(kani::any::<u8>());
    let invalid = super::join_adjacent(
        first,
        SectionKind::Identity,
        super::VerifiedSection {
            frame: payload_frame(SectionKind::Sweep, 102 + gap),
            ..second
        },
        SectionKind::Sweep,
        0,
        400,
    );
    assert!(matches!(invalid, Err(DirectoryError::NotAdjacent)));
    kani::cover!(
        gap == 0 && matches!(invalid, Err(DirectoryError::NotAdjacent)),
        "one-byte gap rejected"
    );
}

fn write_pair_header(file: &mut [u8], frames: [&SectionFrame; 2]) -> Result<(), DirectoryError> {
    let header = file.get_mut(..100).ok_or(DirectoryError::OutOfBounds)?;
    let mut encoder = minicbor::Encoder::new(header);
    encoder
        .array(4)
        .and_then(|e| e.u8(1))
        .and_then(|e| e.u8(3))
        .and_then(|e| e.u8(2))
        .and_then(|e| e.array(2))
        .map_err(|_| DirectoryError::Encode)?;
    for frame in frames {
        encoder
            .array(7)
            .and_then(|e| e.u8(frame.kind.byte()))
            .and_then(|e| e.u8(frame.version))
            .and_then(|e| e.u8(frame.codec.byte()))
            .and_then(|e| e.u32(frame.count))
            .and_then(|e| e.u64(frame.offset))
            .and_then(|e| e.u64(frame.length))
            .and_then(|e| e.bytes(&frame.digest))
            .map_err(|_| DirectoryError::Encode)?;
    }
    Ok(())
}

fn borrows_file_byte(bytes: &[u8], file: &[u8], offset: u8) -> bool {
    file.get(usize::from(offset))
        .is_some_and(|byte| std::ptr::eq(bytes.as_ptr(), byte))
}

#[kani::proof]
#[kani::unwind(128)]
fn public_decoder_borrows_nonempty_adjacent_sections_then_rejects_invalid_range() {
    let (first_offset, second_offset, gapped_offset): (u8, u8, u8) = if kani::any::<bool>() {
        (100, 101, 102)
    } else {
        (102, 103, 104)
    };
    let first_frame = payload_frame(SectionKind::Identity, u64::from(first_offset));
    let mut second_frame = SectionFrame {
        digest: ONE_BYTE_DIGEST,
        ..payload_frame(SectionKind::Sweep, u64::from(second_offset))
    };
    let mut file = [1_u8; 105];
    let marker = file
        .get_mut(usize::from(first_offset))
        .map(|byte| *byte = 0);
    assert_eq!(marker, Some(()));
    assert_eq!(
        write_pair_header(&mut file, [&first_frame, &second_frame]),
        Ok(())
    );

    let valid =
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Identity, SectionKind::Sweep)
            .map(|(first, second)| {
                assert_eq!(first.frame(), first_frame);
                assert_eq!(second.frame(), second_frame);
                assert_eq!(first.bytes(), &[0_u8]);
                assert_eq!(second.bytes(), &[1_u8]);
                assert!(borrows_file_byte(first.bytes(), &file, first_offset));
                assert!(borrows_file_byte(second.bytes(), &file, second_offset));
            });
    assert_eq!(valid, Ok(()));
    kani::cover!(
        valid.is_ok() && first_offset == 100,
        "first nonempty layout accepted"
    );
    kani::cover!(
        valid.is_ok() && first_offset == 102,
        "second nonempty layout accepted"
    );

    let (offset, expected) = match kani::any::<u8>() & 3 {
        0 => (first_frame.offset, DirectoryError::Overlap),
        1 => (u64::MAX, DirectoryError::ArithmeticOverflow),
        2 => (105, DirectoryError::OutOfBounds),
        _ => (u64::from(gapped_offset), DirectoryError::NotAdjacent),
    };
    second_frame.offset = offset;
    assert_eq!(
        write_pair_header(&mut file, [&first_frame, &second_frame]),
        Ok(())
    );
    let invalid =
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Identity, SectionKind::Sweep);
    assert_eq!(invalid, Err(expected));
    kani::cover!(
        valid.is_ok() && invalid == Err(DirectoryError::Overlap),
        "overlap after success"
    );
    kani::cover!(
        valid.is_ok() && invalid == Err(DirectoryError::ArithmeticOverflow),
        "overflow after success"
    );
    kani::cover!(
        valid.is_ok() && invalid == Err(DirectoryError::OutOfBounds),
        "out-of-bounds range after success"
    );
    kani::cover!(
        valid.is_ok() && invalid == Err(DirectoryError::NotAdjacent),
        "gap after success"
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn public_decode_adjacent_rejects_file_length_before_digest_work() {
    let frame = payload_frame(SectionKind::Identity, 100);
    let directory = SectionDirectory::build(1, vec![frame], 101);
    assert!(directory.is_ok());
    let result = directory.and_then(|decoded| {
        decoded.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &[])
    });
    assert!(matches!(result, Err(DirectoryError::LengthMismatch)));
    kani::cover!(
        matches!(result, Err(DirectoryError::LengthMismatch)),
        "public decoder rejects file length before digest verification"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn ordered_range_rejects_overlap_overflow_and_out_of_bounds() {
    let offset: u64 = kani::any();
    let length: u64 = kani::any();
    let minimum: u64 = kani::any();
    let file_length: u64 = kani::any();
    let result = decision::ordered_range(offset, length, minimum, file_length);
    let end = u128::from(offset) + u128::from(length);
    let valid = offset >= minimum && end <= u128::from(u64::MAX) && end <= u128::from(file_length);
    assert_eq!(result.is_ok(), valid);
    if offset < minimum && end <= u128::from(u64::MAX) {
        assert_eq!(result, Err(decision::RangeError::Overlap));
    }
    if end > u128::from(u64::MAX) {
        assert_eq!(result, Err(decision::RangeError::Overflow));
    }
    kani::cover!(
        result.is_ok() && end == u128::from(file_length),
        "exact file end"
    );
    kani::cover!(
        matches!(result, Err(decision::RangeError::Overlap)),
        "overlap rejected"
    );
    kani::cover!(
        matches!(result, Err(decision::RangeError::Overflow)),
        "overflow rejected"
    );
    kani::cover!(
        matches!(result, Err(decision::RangeError::OutOfBounds)),
        "out of bounds rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn adjacent_ranges_reject_invalid_boundaries() {
    let first_offset: u64 = kani::any();
    let first_length: u64 = kani::any();
    let second_offset: u64 = kani::any();
    let second_length: u64 = kani::any();
    let minimum: u64 = kani::any();
    let file_length: u64 = kani::any();
    let result = decision::adjacent_ranges(
        first_offset,
        first_length,
        second_offset,
        second_length,
        minimum,
        file_length,
    );
    let first_end = u128::from(first_offset) + u128::from(first_length);
    let second_end = u128::from(second_offset) + u128::from(second_length);
    let valid = first_end <= u128::from(u64::MAX)
        && u128::from(first_offset) >= u128::from(minimum)
        && first_end <= u128::from(file_length)
        && first_end == u128::from(second_offset)
        && second_end <= u128::from(u64::MAX)
        && second_end <= u128::from(file_length);
    assert_eq!(result.is_ok(), valid);
    kani::cover!(result.is_ok(), "bounded adjacent ranges accepted");
    kani::cover!(
        matches!(result, Err(decision::RangeError::NotAdjacent)),
        "gap rejected"
    );
    kani::cover!(
        matches!(result, Err(decision::RangeError::Overlap)),
        "overlap rejected"
    );
    kani::cover!(
        matches!(result, Err(decision::RangeError::Overflow)),
        "range overflow rejected"
    );
    kani::cover!(
        matches!(result, Err(decision::RangeError::OutOfBounds)),
        "out of bounds rejected"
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
#[kani::unwind(128)]
fn public_decoder_verifies_and_joins_adjacent_empty_sections() {
    let first = SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset: 200,
        length: 0,
        digest: EMPTY_DIGEST,
    };
    let second = SectionFrame {
        kind: SectionKind::Sweep,
        ..first
    };
    let third = SectionFrame {
        kind: SectionKind::History,
        ..first
    };
    let result = SectionDirectory::build(7, vec![first, second, third], 200)
        .and_then(|directory| directory.encode())
        .and_then(|encoded| {
            let mut file = [0_u8; 200];
            let header = file
                .get_mut(..encoded.len())
                .ok_or(DirectoryError::OutOfBounds)?;
            header.copy_from_slice(&encoded);
            SectionDirectory::decode(&encoded, 200).and_then(|directory| {
                let alias =
                    directory.decode_adjacent(SectionKind::Identity, SectionKind::Identity, &file);
                assert_eq!(alias, Err(DirectoryError::DuplicateKind));
                SectionDirectory::decode_file_adjacent(
                    &file,
                    SectionKind::Sweep,
                    SectionKind::History,
                )
                .map(|(first, second)| {
                    first.frame().kind == SectionKind::Sweep
                        && second.frame().kind == SectionKind::History
                        && first.frame().count == 0
                        && second.frame().count == 0
                        && first.bytes().is_empty()
                        && second.bytes().is_empty()
                })
            })
        });
    let verified_empty_pair = matches!(result, Ok(true));
    assert!(verified_empty_pair);
    kani::cover!(
        verified_empty_pair,
        "decoded empty sections are verified and joined"
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn production_builder_and_decoder_reject_nonzero_count_for_empty_payload() {
    let frame = SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset: 100,
        length: 0,
        digest: EMPTY_DIGEST,
    };
    let built = SectionDirectory::build(1, vec![frame], 100);
    assert_eq!(built, Err(DirectoryError::InvalidCount));
    kani::cover!(
        matches!(built, Err(DirectoryError::InvalidCount)),
        "builder rejects counted empty payload"
    );

    let zero_count = SectionDirectory::build(1, vec![SectionFrame { count: 0, ..frame }], 100)
        .and_then(|directory| directory.encode());
    assert!(zero_count.is_ok());
    let mut encoded = match zero_count {
        Ok(encoded) => encoded,
        Err(_) => return,
    };
    let count_byte = encoded.get_mut(9);
    if let Some(count_byte) = count_byte {
        *count_byte = 1;
    } else {
        assert!(false);
        return;
    }
    let decoded = SectionDirectory::decode(&encoded, 100);
    assert_eq!(decoded, Err(DirectoryError::InvalidCount));
    kani::cover!(
        matches!(decoded, Err(DirectoryError::InvalidCount)),
        "decoder rejects counted empty payload"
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
        offset: 200,
        length: 0,
        digest: EMPTY_DIGEST,
    };
    let present = SectionDirectory::build(SectionKind::Records.bit(), vec![present_empty], 200);
    assert!(present.is_ok());
    let observed = present
        .and_then(|directory| directory.encode())
        .and_then(|encoded| {
            let mut file = [0_u8; 200];
            let header = file
                .get_mut(..encoded.len())
                .ok_or(DirectoryError::OutOfBounds)?;
            header.copy_from_slice(&encoded);
            SectionDirectory::decode_file(&file)
                .and_then(|directory| directory.verify(SectionKind::Records, &file))
                .map(|section| section.frame() == present_empty && section.bytes().is_empty())
        });
    assert_eq!(observed, Ok(true));

    let absent = SectionDirectory::build(0, Vec::new(), 200);
    assert!(absent.is_ok());
    let missing = absent
        .and_then(|directory| directory.encode())
        .and_then(|encoded| {
            let mut file = [0_u8; 200];
            let header = file
                .get_mut(..encoded.len())
                .ok_or(DirectoryError::OutOfBounds)?;
            header.copy_from_slice(&encoded);
            SectionDirectory::decode_file(&file)
                .and_then(|directory| directory.verify(SectionKind::Records, &file))
                .map(|section| section.bytes().is_empty())
        });
    assert_eq!(missing, Err(DirectoryError::MissingSection));

    let missing_required = SectionDirectory::build(SectionKind::Records.bit(), Vec::new(), 200);
    assert_eq!(missing_required, Err(DirectoryError::InvalidBitmap));
    kani::cover!(observed == Ok(true), "verified empty scope distinguished");
    kani::cover!(
        missing == Err(DirectoryError::MissingSection),
        "absent optional section rejected by consumer"
    );
    kani::cover!(
        missing_required == Err(DirectoryError::InvalidBitmap),
        "required section absent from directory rejected"
    );
}

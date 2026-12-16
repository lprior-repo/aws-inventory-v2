use inventory_assessment::snapshot::s01::{
    DirectoryError, SectionCodec, SectionDirectory, SectionFrame, SectionKind, MAX_FILE_BYTES,
};
use sha2::{Digest, Sha256};

fn wire(required: u8, frames: &[SectionFrame]) -> Vec<u8> {
    let mut output = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut output);
    encoder.array(4).expect("test fixture encoder");
    encoder.u8(1).expect("test fixture encoder");
    encoder.u8(required).expect("test fixture encoder");
    encoder.u8(u8::try_from(frames.len()).expect("bounded test frame count")).expect("test fixture encoder");
    encoder.array(u64::try_from(frames.len()).expect("bounded test frame count")).expect("test fixture encoder");
    for frame in frames {
        encoder.array(7).expect("test fixture encoder");
        encoder.u8(frame.kind as u8).expect("test fixture encoder");
        encoder.u8(frame.version).expect("test fixture encoder");
        encoder.u8(1).expect("test fixture encoder");
        encoder.u32(frame.count).expect("test fixture encoder");
        encoder.u64(frame.offset).expect("test fixture encoder");
        encoder.u64(frame.length).expect("test fixture encoder");
        encoder.bytes(&frame.digest).expect("test fixture encoder");
    }
    output
}

fn frame(kind: SectionKind, offset: u64, bytes: &[u8]) -> SectionFrame {
    SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset,
        length: u64::try_from(bytes.len()).expect("test payload length is bounded"),
        digest: Sha256::digest(bytes).into(),
    }
}

#[test]
fn accepts_and_consumes_two_adjacent_digest_verified_frames() {
    let first = b"identity";
    let second = b"scope";
    let frames = [frame(SectionKind::Identity, 100, first), frame(SectionKind::Sweep, 108, second)];
    let encoded = wire(3, &frames);
    let mut file = vec![0_u8; 113];
    file[100..108].copy_from_slice(first);
    file[108..113].copy_from_slice(second);

    let directory = SectionDirectory::decode(&encoded, 113).expect("valid directory");
    let (decoded_first, decoded_second) = directory
        .decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file)
        .expect("adjacent verified frames");
    assert_eq!(decoded_first.bytes, first);
    assert_eq!(decoded_second.bytes, second);
    assert_eq!(decoded_first.frame.count, 1);
    assert_eq!(decoded_second.frame.offset, 108);
}

#[test]
fn rejects_overlap_after_success_without_retaining_successful_result() {
    let payload = b"abc";
    let valid_frames = [frame(SectionKind::Identity, 100, payload), frame(SectionKind::Sweep, 103, payload)];
    let valid_bytes = wire(3, &valid_frames);
    let mut file = vec![0_u8; 106];
    file[100..103].copy_from_slice(payload);
    file[103..106].copy_from_slice(payload);
    let valid = SectionDirectory::decode(&valid_bytes, 106).expect("valid fixture");
    assert_eq!(valid.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file).map(|pair| pair.1.bytes), Ok(&payload[..]));

    let overlapping_frames = [frame(SectionKind::Identity, 100, payload), frame(SectionKind::Sweep, 102, payload)];
    let overlapping = wire(3, &overlapping_frames);
    assert_eq!(SectionDirectory::decode(&overlapping, 106), Err(DirectoryError::Overlap));
}

#[test]
fn rejects_u64_offset_overflow_at_the_public_decode_boundary() {
    let overflowing = [SectionFrame {
        kind: SectionKind::Identity,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset: u64::MAX,
        length: 1,
        digest: [0; 32],
    }];
    let encoded = wire(1, &overflowing);
    assert_eq!(SectionDirectory::decode(&encoded, MAX_FILE_BYTES), Err(DirectoryError::ArithmeticOverflow));
}

#[test]
fn present_empty_observation_is_distinct_from_absent_required_section() {
    let empty_observed = [SectionFrame {
        kind: SectionKind::Records,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset: 100,
        length: 0,
        digest: Sha256::digest([]).into(),
    }];
    let encoded = wire(1 << SectionKind::Records as u8, &empty_observed);
    let directory = SectionDirectory::decode(&encoded, 100).expect("present empty section");
    let file = vec![0_u8; 100];
    let observed = directory.verify(SectionKind::Records, &file).expect("empty section is present");
    assert_eq!(observed.frame.count, 0);
    assert!(observed.bytes.is_empty());

    let absent = wire(1 << SectionKind::Records as u8, &[]);
    assert_eq!(SectionDirectory::decode(&absent, 100), Err(DirectoryError::InvalidBitmap));
}

#[test]
fn rejects_digest_mismatch_trailing_bytes_and_unknown_frame_version() {
    let payload = b"known";
    let bad_digest = [SectionFrame { digest: [0; 32], ..frame(SectionKind::Identity, 100, payload) }];
    let encoded = wire(1, &bad_digest);
    let mut file = vec![0_u8; 105];
    file[100..105].copy_from_slice(payload);
    let directory = SectionDirectory::decode(&encoded, 105).expect("well-formed metadata");
    assert_eq!(directory.verify(SectionKind::Identity, &file), Err(DirectoryError::DigestMismatch));
    let mut trailing = encoded;
    trailing.push(0);
    assert_eq!(SectionDirectory::decode(&trailing, 105), Err(DirectoryError::TrailingBytes));

    let unknown_version = [SectionFrame { version: 2, ..frame(SectionKind::Identity, 100, payload) }];
    assert_eq!(SectionDirectory::decode(&wire(1, &unknown_version), 105), Err(DirectoryError::Version(2)));
}

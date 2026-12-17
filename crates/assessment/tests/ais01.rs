use inventory_assessment::snapshot::s01::{
    DirectoryError, MAX_FILE_BYTES, MAX_RECORDS, MAX_SECTION_BYTES, MAX_SECTIONS, SectionCodec,
    SectionDirectory, SectionFrame, SectionKind, VerifiedSection,
};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::num::TryFromIntError;

#[derive(Debug)]
enum FixtureError {
    Encoding,
    Allocation,
    Integer,
    UnexpectedDirectory(DirectoryError),
    Assertion(&'static str),
}

impl Display for FixtureError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Encoding => formatter.write_str("fixture CBOR encoding failed"),
            Self::Allocation => formatter.write_str("fixture allocation failed"),
            Self::Integer => formatter.write_str("fixture integer conversion failed"),
            Self::UnexpectedDirectory(error) => {
                write!(formatter, "unexpected directory result: {error}")
            }
            Self::Assertion(message) => formatter.write_str(message),
        }
    }
}

impl Error for FixtureError {}

impl From<DirectoryError> for FixtureError {
    fn from(error: DirectoryError) -> Self {
        Self::UnexpectedDirectory(error)
    }
}

impl From<TryFromIntError> for FixtureError {
    fn from(_: TryFromIntError) -> Self {
        Self::Integer
    }
}

fn check(condition: bool, message: &'static str) -> Result<(), FixtureError> {
    if condition {
        Ok(())
    } else {
        Err(FixtureError::Assertion(message))
    }
}

fn check_eq<T: PartialEq>(
    actual: T,
    expected: T,
    message: &'static str,
) -> Result<(), FixtureError> {
    check(actual == expected, message)
}

fn kind_code(kind: SectionKind) -> u8 {
    match kind {
        SectionKind::Identity => 0,
        SectionKind::Sweep => 1,
        SectionKind::History => 2,
        SectionKind::Tags => 3,
        SectionKind::Edges => 4,
        SectionKind::Authority => 5,
        SectionKind::Records => 6,
        SectionKind::Reserved => 7,
    }
}

fn wire(required: u8, frames: &[SectionFrame]) -> Result<Vec<u8>, FixtureError> {
    let mut output = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut output);
    encoder.array(4).map_err(|_| FixtureError::Encoding)?;
    encoder.u8(1).map_err(|_| FixtureError::Encoding)?;
    encoder.u8(required).map_err(|_| FixtureError::Encoding)?;
    encoder
        .u8(u8::try_from(frames.len())?)
        .map_err(|_| FixtureError::Encoding)?;
    encoder
        .array(u64::try_from(frames.len())?)
        .map_err(|_| FixtureError::Encoding)?;
    for frame in frames {
        encoder.array(7).map_err(|_| FixtureError::Encoding)?;
        encoder
            .u8(kind_code(frame.kind))
            .map_err(|_| FixtureError::Encoding)?;
        encoder
            .u8(frame.version)
            .map_err(|_| FixtureError::Encoding)?;
        encoder.u8(1).map_err(|_| FixtureError::Encoding)?;
        encoder
            .u32(frame.count)
            .map_err(|_| FixtureError::Encoding)?;
        encoder
            .u64(frame.offset)
            .map_err(|_| FixtureError::Encoding)?;
        encoder
            .u64(frame.length)
            .map_err(|_| FixtureError::Encoding)?;
        encoder
            .bytes(&frame.digest)
            .map_err(|_| FixtureError::Encoding)?;
    }
    Ok(output)
}

fn frame(kind: SectionKind, offset: u64, length: u64) -> SectionFrame {
    SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset,
        length,
        digest: [0; 32],
    }
}

fn empty_frame(kind: SectionKind, offset: u64) -> SectionFrame {
    SectionFrame {
        digest: Sha256::digest([]).into(),
        ..frame(kind, offset, 0)
    }
}

fn set_wire_byte(encoded: &mut [u8], offset: usize, value: u8) -> Result<(), FixtureError> {
    let byte = encoded.get_mut(offset).ok_or(FixtureError::Integer)?;
    *byte = value;
    Ok(())
}

fn canonical_wire(required: u8, frames: &mut [SectionFrame]) -> Result<Vec<u8>, FixtureError> {
    for _ in 0..4 {
        let encoded = wire(required, frames)?;
        let directory_length = u64::try_from(encoded.len())?;
        if frames.iter().all(|frame| frame.offset == directory_length) {
            return Ok(encoded);
        }
        frames
            .iter_mut()
            .for_each(|frame| frame.offset = directory_length);
    }
    Err(FixtureError::Assertion("wire length did not stabilize"))
}

fn check_build_matches_wire(
    required: u8,
    mut frames: Vec<SectionFrame>,
) -> Result<(), FixtureError> {
    let encoded = canonical_wire(required, &mut frames)?;
    let header_length = u64::try_from(encoded.len())?;
    let file_length = frames.iter().try_fold(header_length, |end, frame| {
        frame
            .offset
            .checked_add(frame.length)
            .map(|frame_end| end.max(frame_end))
            .ok_or(FixtureError::Integer)
    })?;
    let first = frames
        .first()
        .ok_or(FixtureError::Assertion("directory has no first frame"))?;
    check(
        first.offset == header_length,
        "wire length exceeds first frame offset",
    )?;
    let decoded = SectionDirectory::decode(&encoded, file_length)?;
    let one_byte_under = header_length.checked_sub(1).ok_or(FixtureError::Integer)?;
    let under_frames = frames
        .iter()
        .copied()
        .map(|frame| SectionFrame {
            offset: one_byte_under,
            ..frame
        })
        .collect();
    let built = SectionDirectory::build(required, frames, file_length)?;
    check_eq(
        built.frames(),
        decoded.frames(),
        "build differs from independent wire decode",
    )?;
    check_eq(
        built.encode()?,
        encoded,
        "builder encoding differs from independent wire",
    )?;
    check_eq(
        SectionDirectory::build(required, under_frames, file_length),
        Err(DirectoryError::Overlap),
        "builder accepted an offset one byte before directory end",
    )
}

fn canonical_gapped_wire(
    first_length: u64,
    gap: u64,
    second_length: u64,
) -> Result<(Vec<u8>, [SectionFrame; 2]), FixtureError> {
    let mut first = empty_frame(SectionKind::Identity, 0);
    let mut second = empty_frame(SectionKind::Sweep, 0);
    first.length = first_length;
    second.length = second_length;
    for _ in 0..4 {
        let encoded = wire(3, &[first, second])?;
        let directory_length = u64::try_from(encoded.len())?;
        let first_end = directory_length
            .checked_add(first_length)
            .ok_or(FixtureError::Integer)?;
        let second_start = first_end.checked_add(gap).ok_or(FixtureError::Integer)?;
        if first.offset == directory_length && second.offset == second_start {
            return Ok((encoded, [first, second]));
        }
        first.offset = directory_length;
        second.offset = second_start;
    }
    Err(FixtureError::Assertion(
        "gapped wire length did not stabilize",
    ))
}

fn payload_frame(
    kind: SectionKind,
    offset: u64,
    bytes: &[u8],
) -> Result<SectionFrame, FixtureError> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 1,
        offset,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn blank_file(length: usize) -> Result<Vec<u8>, FixtureError> {
    let mut file = Vec::new();
    file.try_reserve_exact(length)
        .map_err(|_| FixtureError::Allocation)?;
    file.resize(length, 0);
    Ok(file)
}

fn put(file: &mut [u8], offset: usize, bytes: &[u8]) -> Result<(), FixtureError> {
    let end = offset
        .checked_add(bytes.len())
        .ok_or(FixtureError::Integer)?;
    let destination = file.get_mut(offset..end).ok_or(FixtureError::Integer)?;
    destination.copy_from_slice(bytes);
    Ok(())
}

fn range_oracle(
    frames: &[SectionFrame],
    file_length: u64,
    directory_length: u64,
) -> Result<(), DirectoryError> {
    if file_length > MAX_FILE_BYTES || frames.len() > MAX_SECTIONS {
        return Err(DirectoryError::SizeLimit);
    }
    for frame in frames {
        if frame.version != 1 {
            return Err(DirectoryError::Version(frame.version));
        }
        if frame.count > MAX_RECORDS {
            return Err(DirectoryError::InvalidCount);
        }
        if frame.length > MAX_SECTION_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
    }
    if directory_length > file_length {
        return Err(DirectoryError::OutOfBounds);
    }
    let mut previous_end = directory_length;
    for frame in frames {
        let end = frame
            .offset
            .checked_add(frame.length)
            .ok_or(DirectoryError::ArithmeticOverflow)?;
        if frame.offset < previous_end {
            return Err(DirectoryError::Overlap);
        }
        if frame.offset > file_length || end > file_length {
            return Err(DirectoryError::OutOfBounds);
        }
        previous_end = end;
    }
    Ok(())
}

fn adjacent_pair_file() -> Result<([u8; 113], [SectionFrame; 2]), FixtureError> {
    let mut file = [0; 113];
    let frames = write_identity_sweep_file(&mut file, 108)?;
    Ok((file, frames))
}

fn write_identity_sweep_file(
    file: &mut [u8],
    sweep_offset: usize,
) -> Result<[SectionFrame; 2], FixtureError> {
    let first = b"identity";
    let second = b"scope";
    let frames = [
        payload_frame(SectionKind::Identity, 100, first)?,
        payload_frame(SectionKind::Sweep, u64::try_from(sweep_offset)?, second)?,
    ];
    put(file, 0, &wire(3, &frames)?)?;
    put(file, 100, first)?;
    put(file, sweep_offset, second)?;
    Ok(frames)
}

fn consume_identity_sweep(
    file: &[u8],
) -> Result<(VerifiedSection<'_>, VerifiedSection<'_>), DirectoryError> {
    SectionDirectory::decode_file_adjacent(file, SectionKind::Identity, SectionKind::Sweep)
}

fn check_identity_sweep(
    (identity, sweep): (VerifiedSection<'_>, VerifiedSection<'_>),
    [expected_identity, expected_sweep]: &[SectionFrame; 2],
) -> Result<(), FixtureError> {
    check_eq(
        (identity.frame(), identity.bytes()),
        (*expected_identity, b"identity".as_slice()),
        "identity frame metadata or payload differs",
    )?;
    check_eq(
        (sweep.frame(), sweep.bytes()),
        (*expected_sweep, b"scope".as_slice()),
        "sweep frame metadata or payload differs",
    )
}

#[test]
fn replays_adjacent_file_and_rejects_invalid_frames_after_success() -> Result<(), FixtureError> {
    let (mut file, frames) = adjacent_pair_file()?;
    let accepted = consume_identity_sweep(&file)?;
    check_identity_sweep(accepted, &frames)?;
    check_eq(
        consume_identity_sweep(&file),
        Ok(accepted),
        "identical file replay changed the verified pair",
    )?;

    let [identity, sweep] = frames;
    let valid_header = wire(3, &frames)?;
    for (invalid_sweep, error, message) in [
        (
            payload_frame(SectionKind::Sweep, 107, b"yscope")?,
            DirectoryError::Overlap,
            "one-byte overlap was not rejected after a successful pair",
        ),
        (
            SectionFrame {
                offset: u64::MAX,
                ..sweep
            },
            DirectoryError::ArithmeticOverflow,
            "second range overflow was not rejected after a successful pair",
        ),
        (
            payload_frame(SectionKind::Sweep, sweep.offset, b"")?,
            DirectoryError::InvalidCount,
            "a counted empty payload was not rejected after a successful pair",
        ),
    ] {
        let invalid_header = wire(3, &[identity, invalid_sweep])?;
        put(&mut file, 0, &invalid_header)?;
        check_eq(consume_identity_sweep(&file), Err(error), message)?;
        put(&mut file, 0, &valid_header)?;
        file.get_mut(valid_header.len()..valid_header.len().max(invalid_header.len()))
            .ok_or(FixtureError::Integer)?
            .fill(0);
        check_identity_sweep(consume_identity_sweep(&file)?, &frames)?;
    }

    let (_, truncated) = file.split_last().ok_or(FixtureError::Integer)?;
    check_eq(
        consume_identity_sweep(truncated),
        Err(DirectoryError::OutOfBounds),
        "truncating the exact-end payload did not reject the pair",
    )?;
    check_identity_sweep(consume_identity_sweep(&file)?, &frames)
}

#[test]
fn rejects_digest_correct_gap_between_exact_full_file_replays() -> Result<(), FixtureError> {
    let (file, frames) = adjacent_pair_file()?;
    let mut gapped_file = [0; 114];
    let gapped_frames = write_identity_sweep_file(&mut gapped_file, 109)?;
    let directory = SectionDirectory::decode_file(&gapped_file)?;
    check_identity_sweep(
        (
            directory.verify(SectionKind::Identity, &gapped_file)?,
            directory.verify(SectionKind::Sweep, &gapped_file)?,
        ),
        &gapped_frames,
    )?;

    let accepted = consume_identity_sweep(&file)?;
    check_identity_sweep(accepted, &frames)?;
    check_eq(
        consume_identity_sweep(&gapped_file),
        Err(DirectoryError::NotAdjacent),
        "full-file consumption accepted two valid payloads separated by one byte",
    )?;
    check_eq(
        consume_identity_sweep(&file),
        Ok(accepted),
        "the rejected gap changed the replayed frame metadata or payloads",
    )
}

fn adjacent_triple_file() -> Result<(Vec<u8>, [SectionFrame; 3]), FixtureError> {
    let mut frames = [
        payload_frame(SectionKind::Identity, 0, b"identity")?,
        payload_frame(SectionKind::Sweep, 0, b"sweep")?,
        payload_frame(SectionKind::History, 0, b"history")?,
    ];
    let mut encoded = wire(7, &frames)?;
    for _ in 0..4 {
        let mut offset = u64::try_from(encoded.len())?;
        let mut unchanged = true;
        for frame in &mut frames {
            unchanged &= frame.offset == offset;
            frame.offset = offset;
            offset = offset
                .checked_add(frame.length)
                .ok_or(FixtureError::Integer)?;
        }
        if unchanged {
            break;
        }
        encoded = wire(7, &frames)?;
    }
    encoded = wire(7, &frames)?;
    let mut expected_offset = u64::try_from(encoded.len())?;
    for frame in &frames {
        check_eq(
            frame.offset,
            expected_offset,
            "contiguous fixture offsets did not stabilize",
        )?;
        expected_offset = expected_offset
            .checked_add(frame.length)
            .ok_or(FixtureError::Integer)?;
    }
    let encoded = wire(7, &frames)?;
    let file_length = frames
        .iter()
        .try_fold(u64::try_from(encoded.len())?, |end, frame| {
            frame
                .offset
                .checked_add(frame.length)
                .map(|next| end.max(next))
        })
        .ok_or(FixtureError::Integer)?;
    let mut file = blank_file(usize::try_from(file_length)?)?;
    put(&mut file, 0, &encoded)?;
    for (frame, payload) in frames.iter().zip([
        b"identity".as_slice(),
        b"sweep".as_slice(),
        b"history".as_slice(),
    ]) {
        put(&mut file, usize::try_from(frame.offset)?, payload)?;
    }
    Ok((file, frames))
}

#[test]
fn selects_requested_distinct_frames_after_validating_full_range_order() -> Result<(), FixtureError>
{
    let (file, frames) = adjacent_triple_file()?;
    let (sweep, history) =
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Sweep, SectionKind::History)?;
    check_eq(
        sweep.frame().kind,
        SectionKind::Sweep,
        "selected first kind differs",
    )?;
    check_eq(
        history.frame().kind,
        SectionKind::History,
        "selected second kind differs",
    )?;
    check_eq(sweep.bytes(), b"sweep", "selected sweep payload differs")?;
    check_eq(
        history.bytes(),
        b"history",
        "selected history payload differs",
    )?;
    let sweep_offset = frames
        .get(1)
        .map(|frame| frame.offset)
        .ok_or(FixtureError::Assertion("sweep frame missing"))?;
    let history_offset = frames
        .get(2)
        .map(|frame| frame.offset)
        .ok_or(FixtureError::Assertion("history frame missing"))?;
    check_eq(
        sweep.frame().offset,
        sweep_offset,
        "selected sweep offset differs",
    )?;
    check_eq(
        history.frame().offset,
        history_offset,
        "selected history offset differs",
    )?;
    check_eq(
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Identity, SectionKind::Sweep)
            .map(|(first, second)| (first.bytes(), second.bytes())),
        Ok((b"identity".as_slice(), b"sweep".as_slice())),
        "earlier adjacent pair selection differs",
    )?;

    let mut overlapping_frames = frames;
    let second_offset = overlapping_frames
        .get(1)
        .map(|frame| frame.offset)
        .ok_or(FixtureError::Assertion("second frame missing"))?;
    let first_frame = overlapping_frames
        .get_mut(0)
        .ok_or(FixtureError::Assertion("first frame missing"))?;
    first_frame.offset = second_offset;
    let overlapping_header = wire(7, &overlapping_frames)?;
    let file_length = u64::try_from(file.len())?;
    check_eq(
        SectionDirectory::decode(&overlapping_header, file_length),
        Err(DirectoryError::Overlap),
        "range validation skipped a preceding unselected frame",
    )?;
    let mut overlapping_file = file;
    put(&mut overlapping_file, 0, &overlapping_header)?;
    check_eq(
        SectionDirectory::decode_file_adjacent(
            &overlapping_file,
            SectionKind::Sweep,
            SectionKind::History,
        ),
        Err(DirectoryError::Overlap),
        "consumer selected later frames without validating the preceding range",
    )
}

#[test]
fn detached_directory_replays_and_rejects_changed_file() -> Result<(), FixtureError> {
    let (mut file, frames) = adjacent_pair_file()?;
    let valid_bytes = wire(3, &frames)?;
    let file_length = u64::try_from(file.len())?;
    let valid = SectionDirectory::decode(&valid_bytes, file_length)?;
    check_eq(
        SectionDirectory::decode(&valid_bytes, file_length).as_ref(),
        Ok(&valid),
        "identical detached decode differs after previous success",
    )?;
    check_identity_sweep(
        valid.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file)?,
        &frames,
    )?;
    check_eq(
        valid.decode_adjacent(SectionKind::Identity, SectionKind::Identity, &file),
        Err(DirectoryError::DuplicateKind),
        "same requested kind was accepted as a distinct pair",
    )?;

    set_wire_byte(&mut file, 108, b'S')?;
    check_eq(
        consume_identity_sweep(&file),
        Err(DirectoryError::DigestMismatch),
        "file consumption returned a pair with a corrupt second payload",
    )?;
    check_eq(
        valid.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file),
        Err(DirectoryError::DigestMismatch),
        "second digest mismatch was accepted after a valid pair",
    )?;
    set_wire_byte(&mut file, 108, b's')?;

    put(&mut file, 0, &wire(1, &frames)?)?;
    check_eq(
        valid.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file),
        Err(DirectoryError::DigestMismatch),
        "detached directory accepted a different file header",
    )?;
    check_identity_sweep(consume_identity_sweep(&file)?, &frames)
}

#[test]
fn decoded_header_is_bound_to_consumed_file() -> Result<(), FixtureError> {
    let frames = [
        empty_frame(SectionKind::Identity, 100),
        empty_frame(SectionKind::Sweep, 100),
    ];
    let original_header = wire(3, &frames)?;
    let mut file = blank_file(100)?;
    put(&mut file, 0, &original_header)?;
    let directory = SectionDirectory::decode_file(&file)?;

    let changed_header = wire(1, &frames)?;
    put(&mut file, 0, &changed_header)?;
    check_eq(
        directory.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file),
        Err(DirectoryError::DigestMismatch),
        "changed same-length header was accepted by detached metadata",
    )?;
    let (first, second) =
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Identity, SectionKind::Sweep)?;
    check_eq(
        first.frame().kind,
        SectionKind::Identity,
        "first rebound frame differs",
    )?;
    check_eq(
        second.frame().kind,
        SectionKind::Sweep,
        "second rebound frame differs",
    )?;
    check(
        first.bytes().is_empty() && second.bytes().is_empty(),
        "rebinding changed empty section payloads",
    )
}

#[test]
fn rejects_u64_offset_overflow_at_the_public_decode_boundary() -> Result<(), FixtureError> {
    let encoded = wire(1, &[frame(SectionKind::Identity, u64::MAX, 1)])?;
    check_eq(
        SectionDirectory::decode(&encoded, MAX_FILE_BYTES),
        Err(DirectoryError::ArithmeticOverflow),
        "u64 offset overflow was accepted",
    )
}

#[test]
fn present_empty_observation_is_distinct_from_absent_required_section() -> Result<(), FixtureError>
{
    let empty_observed = [empty_frame(SectionKind::Records, 100)];
    let encoded = wire(64, &empty_observed)?;
    let directory = SectionDirectory::decode(&encoded, 100)?;
    let mut file = blank_file(100)?;
    put(&mut file, 0, &encoded)?;
    let observed = directory.verify(SectionKind::Records, &file)?;
    check_eq(observed.frame().count, 0, "empty section count is not zero")?;
    check(
        observed.bytes().is_empty(),
        "present empty section has bytes",
    )?;
    check_eq(
        directory.decode_adjacent(SectionKind::Records, SectionKind::Records, &file),
        Err(DirectoryError::DuplicateKind),
        "one empty frame was accepted as two adjacent frames",
    )?;

    let distinct_empty_frames = [
        empty_frame(SectionKind::Identity, 100),
        empty_frame(SectionKind::Records, 100),
    ];
    let distinct_empty_wire = wire(65, &distinct_empty_frames)?;
    let distinct_empty_directory = SectionDirectory::decode(&distinct_empty_wire, 100)?;
    put(&mut file, 0, &distinct_empty_wire)?;
    let (identity, records) = distinct_empty_directory.decode_adjacent(
        SectionKind::Identity,
        SectionKind::Records,
        &file,
    )?;
    let [expected_identity, expected_records] = distinct_empty_frames;
    check_eq(
        identity.frame(),
        expected_identity,
        "first empty frame differs",
    )?;
    check_eq(
        records.frame(),
        expected_records,
        "second empty frame differs",
    )?;
    check(
        identity.bytes().is_empty(),
        "first distinct empty frame has bytes",
    )?;
    check(
        records.bytes().is_empty(),
        "second distinct empty frame has bytes",
    )?;

    check_eq(
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Identity, SectionKind::Records),
        Ok((identity, records)),
        "file consumption lost the observed empty sections at EOF",
    )?;
    let absent = wire(64, &[])?;
    check_eq(
        SectionDirectory::decode(&absent, 100),
        Err(DirectoryError::InvalidBitmap),
        "required absent section was accepted",
    )?;
    file.fill(0);
    put(&mut file, 0, &wire(65, &[expected_identity])?)?;
    check_eq(
        SectionDirectory::decode_file_adjacent(&file, SectionKind::Identity, SectionKind::Records),
        Err(DirectoryError::InvalidBitmap),
        "file consumption returned a pair for a missing required section",
    )
}

#[test]
fn rejects_digest_mismatch_trailing_bytes_and_unknown_frame_version() -> Result<(), FixtureError> {
    let payload = b"known";
    let bad_digest = [SectionFrame {
        digest: [0; 32],
        ..payload_frame(SectionKind::Identity, 100, payload)?
    }];
    let encoded = wire(1, &bad_digest)?;
    let mut file = blank_file(105)?;
    put(&mut file, 100, payload)?;
    let directory = SectionDirectory::decode(&encoded, 105)?;
    put(&mut file, 0, &encoded)?;
    check_eq(
        directory.verify(SectionKind::Identity, &file),
        Err(DirectoryError::DigestMismatch),
        "digest mismatch was accepted",
    )?;
    let mut trailing = encoded;
    trailing
        .try_reserve(1)
        .map_err(|_| FixtureError::Allocation)?;
    trailing.push(0);
    check_eq(
        SectionDirectory::decode(&trailing, 105),
        Err(DirectoryError::TrailingBytes),
        "trailing bytes were accepted",
    )?;

    let unknown_version = [SectionFrame {
        version: 2,
        ..frame(SectionKind::Identity, 100, 5)
    }];
    check_eq(
        SectionDirectory::decode(&wire(1, &unknown_version)?, 105),
        Err(DirectoryError::Version(2)),
        "unknown frame version was accepted",
    )
}

#[test]
fn build_length_matches_wire_count_and_bitmap_integer_transitions() -> Result<(), FixtureError> {
    for count in [23, 24, 255, 256, 65_535, 65_536] {
        check_build_matches_wire(
            1,
            vec![SectionFrame {
                count: 0,
                length: 0,
                ..frame(SectionKind::Identity, 0, 0)
            }],
        )?;
        check_build_matches_wire(
            1,
            vec![SectionFrame {
                count,
                length: 1,
                ..frame(SectionKind::Identity, 0, 1)
            }],
        )?;
    }

    let bitmap_23 = vec![
        frame(SectionKind::Identity, 0, 0),
        frame(SectionKind::Sweep, 0, 0),
        frame(SectionKind::History, 0, 0),
        frame(SectionKind::Edges, 0, 0),
    ];
    check_build_matches_wire(23, bitmap_23)?;
    check_build_matches_wire(
        24,
        vec![
            frame(SectionKind::Tags, 0, 0),
            frame(SectionKind::Edges, 0, 0),
        ],
    )?;
    check_build_matches_wire(128, vec![frame(SectionKind::Reserved, 0, 0)])
}

#[test]
fn decoder_reports_each_structural_error_variant() -> Result<(), FixtureError> {
    check_eq(
        SectionDirectory::decode(&[0xff], 1),
        Err(DirectoryError::Malformed),
        "malformed CBOR was not rejected",
    )?;

    let one = [frame(SectionKind::Identity, 0, 0)];
    let mut unknown_kind = wire(1, &one)?;
    set_wire_byte(&mut unknown_kind, 6, 8)?;
    check_eq(
        SectionDirectory::decode(&unknown_kind, u64::try_from(unknown_kind.len())?),
        Err(DirectoryError::UnknownKind(8)),
        "unknown kind did not report its variant",
    )?;

    let mut unknown_codec = wire(1, &one)?;
    set_wire_byte(&mut unknown_codec, 8, 2)?;
    check_eq(
        SectionDirectory::decode(&unknown_codec, u64::try_from(unknown_codec.len())?),
        Err(DirectoryError::UnknownCodec(2)),
        "unknown codec did not report its variant",
    )?;

    let too_many = vec![frame(SectionKind::Identity, 0, 0); MAX_SECTIONS + 1];
    let too_many_wire = wire(0, &too_many)?;
    check_eq(
        SectionDirectory::decode(&too_many_wire, u64::try_from(too_many_wire.len())?),
        Err(DirectoryError::TooManySections),
        "section limit did not report its variant",
    )?;

    let duplicates = [
        frame(SectionKind::Identity, 0, 0),
        frame(SectionKind::Identity, 0, 0),
    ];
    let duplicate_wire = wire(1, &duplicates)?;
    check_eq(
        SectionDirectory::decode(&duplicate_wire, u64::try_from(duplicate_wire.len())?),
        Err(DirectoryError::DuplicateKind),
        "duplicate kind did not report its variant",
    )
}

#[test]
fn section_verification_reports_missing_length_and_nonadjacent_errors() -> Result<(), FixtureError>
{
    let empty_directory = wire(0, &[])?;
    let empty_length = u64::try_from(empty_directory.len())?;
    let directory = SectionDirectory::decode(&empty_directory, empty_length)?;
    check_eq(
        directory.verify(SectionKind::Records, &[]),
        Err(DirectoryError::MissingSection),
        "missing section did not report its variant",
    )?;

    let mut one_frame = [empty_frame(SectionKind::Identity, 0)];
    let one_wire = canonical_wire(1, &mut one_frame)?;
    let one_length = u64::try_from(one_wire.len())?;
    let directory = SectionDirectory::decode(&one_wire, one_length)?;
    let mut matching_file = blank_file(usize::try_from(one_length)?)?;
    put(&mut matching_file, 0, &one_wire)?;
    let wrong_file_length = usize::try_from(one_length)?
        .checked_add(1)
        .ok_or(FixtureError::Integer)?;
    let wrong_length = blank_file(wrong_file_length)?;
    check_eq(
        directory.verify(SectionKind::Identity, &wrong_length),
        Err(DirectoryError::LengthMismatch),
        "file length mismatch did not report its variant",
    )?;

    let (gapped, frames) = canonical_gapped_wire(0, 1, 0)?;
    let last = frames
        .get(1)
        .ok_or(FixtureError::Assertion("second frame missing"))?;
    let file_length = last
        .offset
        .checked_add(last.length)
        .ok_or(FixtureError::Integer)?;
    let directory = SectionDirectory::decode(&gapped, file_length)?;
    let mut file = blank_file(usize::try_from(file_length)?)?;
    put(&mut file, 0, &gapped)?;
    check_eq(
        directory.decode_adjacent(SectionKind::Identity, SectionKind::Sweep, &file),
        Err(DirectoryError::NotAdjacent),
        "gapped frames did not report NotAdjacent",
    )
}

#[test]
fn numeric_limits_accept_exact_bounds_and_reject_one_over() -> Result<(), FixtureError> {
    check_build_matches_wire(
        1,
        vec![SectionFrame {
            count: MAX_RECORDS,
            length: 1,
            ..frame(SectionKind::Identity, 0, 1)
        }],
    )?;
    let over_records = MAX_RECORDS.checked_add(1).ok_or(FixtureError::Integer)?;
    let mut over_record_frame = [SectionFrame {
        count: over_records,
        length: 1,
        ..frame(SectionKind::Identity, 0, 1)
    }];
    let too_many_records = canonical_wire(1, &mut over_record_frame)?;
    let too_many_records_file_length = u64::try_from(too_many_records.len())?
        .checked_add(1)
        .ok_or(FixtureError::Integer)?;
    check_eq(
        SectionDirectory::decode(&too_many_records, too_many_records_file_length),
        Err(DirectoryError::InvalidCount),
        "MAX_RECORDS plus one was accepted",
    )?;
    let over_record_frame = over_record_frame
        .first()
        .copied()
        .ok_or(FixtureError::Assertion("over-record frame missing"))?;
    check_eq(
        SectionDirectory::build(1, vec![over_record_frame], too_many_records_file_length),
        Err(DirectoryError::InvalidCount),
        "builder accepted MAX_RECORDS plus one",
    )?;
    check_eq(
        SectionDirectory::build(
            1,
            vec![SectionFrame {
                count: 1,
                ..frame(SectionKind::Identity, 0, 0)
            }],
            0,
        ),
        Err(DirectoryError::InvalidCount),
        "builder accepted a nonzero count with no payload",
    )?;
    let invalid_zero_payload = wire(
        1,
        &[SectionFrame {
            count: 1,
            ..frame(SectionKind::Identity, 0, 0)
        }],
    )?;
    check_eq(
        SectionDirectory::decode(&invalid_zero_payload, MAX_FILE_BYTES),
        Err(DirectoryError::InvalidCount),
        "decoder accepted a nonzero count with no payload",
    )?;
    let valid_range_zero_payload = wire(
        1,
        &[SectionFrame {
            count: 1,
            offset: u64::try_from(wire(1, &[frame(SectionKind::Identity, 0, 0)])?.len())?,
            ..frame(SectionKind::Identity, 0, 0)
        }],
    )?;
    check_eq(
        SectionDirectory::decode(&valid_range_zero_payload, MAX_FILE_BYTES),
        Err(DirectoryError::InvalidCount),
        "decoder accepted nonzero count with zero payload and valid section range",
    )?;
    let mut invalid_frames = [SectionFrame {
        count: 1,
        ..frame(SectionKind::Identity, 0, 0)
    }];
    let invalid_zero_payload_with_header = canonical_wire(1, &mut invalid_frames)?;
    check_eq(
        SectionDirectory::decode(&invalid_zero_payload_with_header, MAX_FILE_BYTES),
        Err(DirectoryError::InvalidCount),
        "decoder accepted nonzero count with zero payload and a valid range",
    )?;
    check_build_matches_wire(1, vec![empty_frame(SectionKind::Identity, 0)])?;

    let mut maximum_section = vec![frame(SectionKind::Identity, 0, MAX_SECTION_BYTES)];
    let maximum_wire = canonical_wire(1, &mut maximum_section)?;
    let maximum_metadata_length = u64::try_from(maximum_wire.len())?;
    let maximum_frame = maximum_section
        .first()
        .ok_or(FixtureError::Assertion("maximum section frame missing"))?;
    let maximum_offset = maximum_frame.offset;
    let maximum_file_length = maximum_metadata_length
        .checked_add(MAX_SECTION_BYTES)
        .ok_or(FixtureError::Integer)?;
    let decoded = SectionDirectory::decode(&maximum_wire, maximum_file_length)?;
    let built = SectionDirectory::build(1, maximum_section, maximum_file_length)?;
    check_eq(
        built.frames(),
        decoded.frames(),
        "MAX_SECTION_BYTES differs between build and wire decode",
    )?;

    let over_section = MAX_SECTION_BYTES
        .checked_add(1)
        .ok_or(FixtureError::Integer)?;
    let too_large = wire(
        1,
        &[frame(SectionKind::Identity, maximum_offset, over_section)],
    )?;
    check_eq(
        SectionDirectory::decode(&too_large, maximum_file_length),
        Err(DirectoryError::SizeLimit),
        "MAX_SECTION_BYTES plus one was accepted",
    )?;
    check_eq(
        SectionDirectory::build(
            1,
            vec![frame(SectionKind::Identity, maximum_offset, over_section)],
            maximum_file_length,
        ),
        Err(DirectoryError::SizeLimit),
        "builder accepted MAX_SECTION_BYTES plus one",
    )?;

    let empty_wire = wire(0, &[])?;
    check(
        SectionDirectory::decode(&empty_wire, MAX_FILE_BYTES).is_ok(),
        "MAX_FILE_BYTES was rejected",
    )?;
    let over_file = MAX_FILE_BYTES.checked_add(1).ok_or(FixtureError::Integer)?;
    check_eq(
        SectionDirectory::decode(&empty_wire, over_file),
        Err(DirectoryError::SizeLimit),
        "MAX_FILE_BYTES plus one was accepted",
    )?;
    check(
        SectionDirectory::build(0, Vec::new(), MAX_FILE_BYTES).is_ok(),
        "builder rejected MAX_FILE_BYTES",
    )?;
    check_eq(
        SectionDirectory::build(0, Vec::new(), over_file),
        Err(DirectoryError::SizeLimit),
        "builder accepted MAX_FILE_BYTES plus one",
    )
}

fn write_selection_file(
    file: &mut [u8],
    kinds: [SectionKind; 3],
    payloads: [&[u8]; 3],
    [first_gap, second_gap]: [u8; 2],
) -> Result<[SectionFrame; 3], FixtureError> {
    let mut offset = 160_u64;
    let mut frames = kinds.map(|kind| frame(kind, 0, 0));
    for ((frame, payload), gap) in frames
        .iter_mut()
        .zip(payloads)
        .zip([first_gap, second_gap, 0])
    {
        *frame = if payload.is_empty() {
            empty_frame(frame.kind, offset)
        } else {
            payload_frame(frame.kind, offset, payload)?
        };
        put(file, usize::try_from(offset)?, payload)?;
        offset = offset
            .checked_add(frame.length)
            .and_then(|end| end.checked_add(u64::from(gap)))
            .ok_or(FixtureError::Integer)?;
    }
    put(file, 0, &wire(7, &frames)?)?;
    Ok(frames)
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7319),
        ..ProptestConfig::default()
    })]

    #[test]
    fn full_file_pair_selection_matches_generated_layout(
        rotation in 0_usize..3,
        reversed in any::<bool>(),
        first_gap in 0_u8..=2,
        second_gap in 0_u8..=2,
        middle_empty in any::<bool>(),
    ) {
        let mut kinds = [SectionKind::Identity, SectionKind::Sweep, SectionKind::History];
        kinds.rotate_left(rotation);
        if reversed {
            kinds.reverse();
        }
        let [first, middle, last] = kinds;
        let requests = [first, middle, last, SectionKind::Records];
        let payloads: [&[u8]; 3] = [b"a", if middle_empty { b"" } else { b"bc" }, b"def"];
        let [a, b, c] = payloads;
        let gaps = [first_gap, second_gap];
        let mut file = [0; 170];
        let [front, center, back] = write_selection_file(&mut file, kinds, payloads, gaps)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        for (left, &first) in requests.iter().enumerate() {
            for (right, &second) in requests.iter().enumerate() {
                let expected = match (left, right) {
                    (left, right) if left == right => Err(DirectoryError::DuplicateKind),
                    (3, _) | (_, 3) => Err(DirectoryError::MissingSection),
                    (0, 1) if first_gap == 0 => Ok(((front, a), (center, b))),
                    (1, 2) if second_gap == 0 => Ok(((center, b), (back, c))),
                    (0, 2) if middle_empty && gaps == [0, 0] => Ok(((front, a), (back, c))),
                    (0, 1 | 2) | (1, 2) => Err(DirectoryError::NotAdjacent),
                    _ => Err(DirectoryError::Overlap),
                };
                let actual = SectionDirectory::decode_file_adjacent(&file, first, second)
                    .map(|(left, right)| ((left.frame(), left.bytes()), (right.frame(), right.bytes())));
                prop_assert_eq!(actual, expected, "request {:?} -> {:?}, gaps {:?}, empty middle: {}",
                    first, second, gaps, middle_empty);
            }
        }
    }

    #[test]
    fn arbitrary_ranges_match_independent_checked_arithmetic_oracle(
        first_offset in prop_oneof![
            8 => 0_u64..=512,
            3 => 0_u64..=MAX_FILE_BYTES,
            1 => Just(u64::MAX),
        ],
        first_length in prop_oneof![
            8 => 0_u64..=1024,
            2 => 0_u64..=MAX_SECTION_BYTES,
            1 => Just(67_108_865_u64),
            1 => Just(u64::MAX),
        ],
        second_offset in prop_oneof![
            8 => 0_u64..=512,
            3 => 0_u64..=MAX_FILE_BYTES,
            1 => Just(u64::MAX),
        ],
        second_length in prop_oneof![
            8 => 0_u64..=1024,
            2 => 0_u64..=MAX_SECTION_BYTES,
            1 => Just(67_108_865_u64),
            1 => Just(u64::MAX),
        ],
        file_length in prop_oneof![
            8 => 0_u64..=1024,
            2 => 0_u64..=MAX_FILE_BYTES,
        ],
        truncation in 0_usize..256,
    ) {
        let frames = [
            frame(SectionKind::Identity, first_offset, first_length),
            frame(SectionKind::Sweep, second_offset, second_length),
        ];
        let encoded = match wire(3, &frames) {
            Ok(encoded) => encoded,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let directory_length = match u64::try_from(encoded.len()) {
            Ok(length) => length,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let expected = range_oracle(&frames, file_length, directory_length);
        let actual = SectionDirectory::decode(&encoded, file_length);
        match (actual, expected) {
            (Ok(directory), Ok(())) => {
                prop_assert_eq!(directory.frames(), &frames);
                prop_assert_eq!(directory.required_bitmap(), 3);
            }
            (Err(actual_error), Err(expected_error)) => {
                prop_assert_eq!(actual_error, expected_error);
            }
            (Ok(_), Err(expected_error)) => {
                return Err(TestCaseError::fail(format!("unexpected success: {expected_error}")));
            }
            (Err(actual_error), Ok(())) => {
                return Err(TestCaseError::fail(format!("unexpected error: {actual_error}")));
            }
        }

        let mut malformed = match wire(3, &frames) {
            Ok(bytes) => bytes,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let version_byte = malformed.get_mut(1).ok_or_else(|| TestCaseError::fail("version byte missing"))?;
        *version_byte = 2;
        prop_assert_eq!(
            SectionDirectory::decode(&malformed, file_length),
            Err(DirectoryError::Version(2))
        );

        let complete_first = wire(3, frames.get(..1).ok_or_else(|| TestCaseError::fail("missing first frame"))?)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let prefix_length = truncation.min(encoded.len());
        let prefix = encoded.get(..prefix_length).ok_or_else(|| TestCaseError::fail("bounded prefix missing"))?;
        if prefix_length < encoded.len() {
            let expected = if prefix_length >= complete_first.len() && first_length > MAX_SECTION_BYTES {
                DirectoryError::SizeLimit
            } else {
                DirectoryError::Malformed
            };
            prop_assert_eq!(SectionDirectory::decode(prefix, file_length), Err(expected));
        }
    }

    #[test]
    fn arbitrary_gap_and_exact_file_end_match_independent_oracle(
        first_length in 0_u64..64,
        gap in 1_u64..64,
        second_length in 0_u64..64,
    ) {
        let (encoded, frames) = match canonical_gapped_wire(first_length, gap, second_length) {
            Ok(layout) => layout,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let second = frames.get(1).ok_or_else(|| TestCaseError::fail("second frame missing"))?;
        let file_length = second.offset.checked_add(second.length)
            .ok_or_else(|| TestCaseError::fail("bounded end overflow"))?;
        let directory_length = u64::try_from(encoded.len())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let expected = range_oracle(&frames, file_length, directory_length);
        let actual = SectionDirectory::decode(&encoded, file_length);
        let directory = actual.map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(directory.frames(), &frames);
        prop_assert_eq!(directory.required_bitmap(), 3);
        prop_assert_eq!(expected, Ok(()));
    }
}

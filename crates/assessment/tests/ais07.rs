use inventory_assessment::snapshot::s01::{
    DirectoryError, MAX_SECTION_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s07::{
    FrameValidationError, ValidatedSnapshot, read_section, validate_frames,
};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

type TestResult = Result<(), Box<dyn Error>>;

fn require(condition: bool, message: &'static str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(IoError::new(ErrorKind::InvalidData, message).into())
    }
}

fn frame(kind: SectionKind, offset: u64, bytes: &[u8]) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: u32::try_from(bytes.len())?,
        offset,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn snapshot(
    required: u8,
    sections: &[(SectionKind, &[u8])],
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let mut offsets = Vec::new();
    offsets.try_reserve_exact(sections.len())?;
    let mut seed = 1024_u64;
    for (_, bytes) in sections {
        offsets.push(seed);
        seed = seed
            .checked_add(u64::try_from(bytes.len())?)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture offset overflow"))?;
    }
    for _ in 0..8 {
        let frames = sections
            .iter()
            .zip(&offsets)
            .map(|((kind, bytes), offset)| frame(*kind, *offset, bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let provisional = SectionDirectory::build(required, frames, 1_000_000)?;
        let encoded_length = u64::try_from(provisional.encode()?.len())?;
        let mut cursor = encoded_length;
        let mut next = Vec::new();
        next.try_reserve_exact(sections.len())?;
        for (_, bytes) in sections {
            next.push(cursor);
            cursor = cursor
                .checked_add(u64::try_from(bytes.len())?)
                .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture length overflow"))?;
        }
        let frames = sections
            .iter()
            .zip(&next)
            .map(|((kind, bytes), offset)| frame(*kind, *offset, bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let directory = SectionDirectory::build(required, frames, cursor)?;
        let mut file = directory.encode()?;
        let actual_length = u64::try_from(file.len())?;
        if next == offsets && actual_length == encoded_length {
            for (_, bytes) in sections {
                file.extend_from_slice(bytes);
            }
            require(
                u64::try_from(file.len())? == cursor,
                "snapshot stream length differs from section layout",
            )?;
            return Ok((directory, file));
        }
        offsets = next;
    }
    Err(IoError::new(ErrorKind::InvalidData, "fixture offsets did not stabilize").into())
}

#[test]
fn verified_record_roundtrips_and_corrupt_reopen_cannot_publish_it() -> TestResult {
    use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
    let identity =
        ResourceIdentity::new("123456789012", "us-east-1", "AWS::EC2::Instance", "i-42")?;
    let hash = [0x5a; 32];
    let original = ObservationHistory::new(identity, &hash, 10, 20, "source")?;
    let mut payload = Vec::new();
    original.encode(&mut payload)?;
    let (directory, mut file) = snapshot(64, &[(SectionKind::Records, &payload)])?;
    let length = directory.encode()?.len();
    let reopen = |stream: &[u8]| -> TestResult {
        let record = read_section(stream, length, SectionKind::Records)?;
        let history = ObservationHistory::decode(record.bytes())?;
        assert_eq!(history, original);
        assert!(
            stream
                .as_ptr_range()
                .contains(&history.content_hash().as_ptr())
        );
        Ok(())
    };
    reopen(&file)?;
    *file.last_mut().ok_or("missing record")? ^= 1;
    assert_eq!(
        read_section(&file, length, SectionKind::Records),
        Err(FrameValidationError::DigestMismatch)
    );
    *file.last_mut().ok_or("missing record")? ^= 1;
    reopen(&file)
}

#[test]
fn encoded_reader_withholds_identity_until_the_last_section_is_verified() -> TestResult {
    let sections = [
        (SectionKind::Identity, b"first".as_slice()),
        (SectionKind::Records, b"last".as_slice()),
    ];
    let (directory, mut file) = snapshot(65, &sections)?;
    let length = directory.encode()?.len();
    let read =
        |stream: &[u8]| read_section(stream, length, SectionKind::Identity).map(|s| s.frame());
    let first = frame(SectionKind::Identity, u64::try_from(length)?, b"first")?;
    assert_eq!(read(&file), Ok(first));
    assert_eq!(
        read_section(&file, length, SectionKind::Identity)?.bytes(),
        b"first"
    );
    assert_eq!(
        read_section(&file, length, SectionKind::Sweep),
        Err(FrameValidationError::MissingRequired)
    );
    assert_eq!(
        read_section(&file, usize::MAX, SectionKind::Identity),
        Err(FrameValidationError::OutOfBounds)
    );
    let last = file
        .last_mut()
        .ok_or_else(|| IoError::other("empty fixture"))?;
    *last ^= 1;
    assert_eq!(read(&file), Err(FrameValidationError::DigestMismatch));
    file.pop();
    assert_eq!(read(&file), Err(FrameValidationError::OutOfBounds));
    Ok(())
}

#[test]
fn corrupt_final_digest_withholds_even_the_intact_first_section() -> TestResult {
    let sections = [
        (SectionKind::Identity, b"first".as_slice()),
        (SectionKind::Records, b"last".as_slice()),
    ];
    let (directory, mut file) = snapshot(65, &sections)?;
    let valid = ValidatedSnapshot::validate(&directory, &file)?;
    assert_eq!(
        valid.section(SectionKind::Identity).map(|s| s.bytes()),
        Some(b"first".as_slice())
    );
    *file.last_mut().ok_or("missing payload")? ^= 1;
    let rejected = ValidatedSnapshot::validate(&directory, &file);
    assert_eq!(rejected, Err(FrameValidationError::DigestMismatch));
    assert!(
        rejected
            .ok()
            .and_then(|v| v.section(SectionKind::Identity))
            .is_none()
    );
    Ok(())
}

#[test]
fn raw_frames_reject_extra_data_overlap_and_excess_count_before_digest() -> TestResult {
    let identity = frame(SectionKind::Identity, 0, b"ab")?;
    let sweep = frame(SectionKind::Sweep, 1, b"bc")?;
    assert_eq!(
        validate_frames(1, &[identity], 2, b"abc"),
        Err(FrameValidationError::LengthMismatch)
    );
    assert_eq!(
        validate_frames(3, &[identity, sweep], 3, b"abc"),
        Err(FrameValidationError::Overlap)
    );
    assert_eq!(
        validate_frames(1, &[identity; 9], 2, b"ab"),
        Err(FrameValidationError::TooManySections)
    );
    assert_eq!(
        FrameValidationError::from(DirectoryError::NotAdjacent),
        FrameValidationError::Overlap
    );
    assert_eq!(
        FrameValidationError::from(DirectoryError::UnknownKind(8)),
        FrameValidationError::InvalidDirectory
    );
    Ok(())
}

#[test]
fn matching_directory_validates_and_preserves_section_bytes() -> TestResult {
    let sections = [
        (SectionKind::Identity, b"identity".as_slice()),
        (SectionKind::Sweep, b"scope".as_slice()),
        (SectionKind::Reserved, b"extension".as_slice()),
    ];
    let (directory, file) = snapshot(3, &sections)?;
    let validated = ValidatedSnapshot::validate(&directory, &file)?;
    require(
        validated.directory() == &directory,
        "validated directory changed",
    )?;
    require(validated.bytes() == file.as_slice(), "stream changed")?;
    require(validated.required_bitmap() == 3, "required bitmap changed")?;
    let identity = validated
        .section(SectionKind::Identity)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "identity section missing"))?;
    require(
        identity.bytes() == b"identity".as_slice(),
        "identity bytes changed",
    )?;
    let sweep = validated
        .section(SectionKind::Sweep)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "sweep section missing"))?;
    require(sweep.bytes() == b"scope".as_slice(), "sweep bytes changed")?;
    let extension = validated
        .section(SectionKind::Reserved)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "extension section missing"))?;
    require(
        extension.bytes() == b"extension".as_slice(),
        "optional extension bytes changed",
    )?;
    require(validated.sections().count() == 3, "section count changed")?;
    validate_frames(
        directory.required_bitmap(),
        directory.frames(),
        u64::try_from(file.len())?,
        &file,
    )?;

    let encoded = directory.encode()?;
    let decoded = SectionDirectory::decode(&encoded, u64::try_from(file.len())?)?;
    let reopened = ValidatedSnapshot::validate(&decoded, &file)?;
    let reopened_identity = reopened
        .section(SectionKind::Identity)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "reopened identity missing"))?;
    require(
        reopened_identity.bytes() == b"identity".as_slice(),
        "reopened identity bytes changed",
    )?;

    let repeated = ValidatedSnapshot::validate(&directory, &file)?;
    let repeated_identity = repeated
        .section(SectionKind::Identity)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "repeated identity missing"))?;
    require(
        repeated_identity.bytes() == b"identity".as_slice(),
        "repeated validation changed identity bytes",
    )
}

#[test]
fn truncated_final_section_fails_closed_after_valid_snapshot() -> TestResult {
    let sections = [
        (SectionKind::Identity, b"identity".as_slice()),
        (SectionKind::Reserved, b"opaque-extension".as_slice()),
    ];
    let (directory, file) = snapshot(1, &sections)?;
    let valid = ValidatedSnapshot::validate(&directory, &file)?;
    let extension = valid
        .section(SectionKind::Reserved)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "valid extension missing"))?;
    require(
        extension.bytes() == b"opaque-extension".as_slice(),
        "valid extension bytes changed",
    )?;

    let truncated_length = file
        .len()
        .checked_sub(1)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "truncated stream length underflow"))?;
    let truncated = file
        .get(..truncated_length)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "truncated stream missing"))?;
    require(
        ValidatedSnapshot::validate(&directory, truncated)
            == Err(FrameValidationError::OutOfBounds),
        "truncated final section did not fail closed",
    )?;
    require(
        validate_frames(
            directory.required_bitmap(),
            directory.frames(),
            u64::try_from(file.len())?,
            truncated,
        ) == Err(FrameValidationError::OutOfBounds),
        "raw frame validation accepted a truncated final section",
    )?;
    let encoded = directory.encode()?;
    require(
        SectionDirectory::decode(&encoded, u64::try_from(truncated.len())?)
            == Err(inventory_assessment::snapshot::s01::DirectoryError::OutOfBounds),
        "directory decode accepted the truncated final section",
    )?;

    let recovered = ValidatedSnapshot::validate(&directory, &file)?;
    let recovered_extension = recovered
        .section(SectionKind::Reserved)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "recovered extension missing"))?;
    require(
        recovered_extension.bytes() == b"opaque-extension".as_slice(),
        "failure changed the accepted snapshot",
    )
}

#[test]
fn optional_extension_is_skipped_by_bounded_length_without_weakening_required_sections()
-> TestResult {
    let empty_extension = [
        (SectionKind::Identity, b"identity".as_slice()),
        (SectionKind::Reserved, b"".as_slice()),
    ];
    let (directory, file) = snapshot(1, &empty_extension)?;
    let validated = ValidatedSnapshot::validate(&directory, &file)?;
    let extension = validated
        .section(SectionKind::Reserved)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "empty extension missing"))?;
    require(
        extension.bytes().is_empty(),
        "empty optional extension was not preserved",
    )?;

    let identity = frame(SectionKind::Identity, 0, b"a")?;
    let extension = frame(SectionKind::Reserved, 1, b"")?;
    let frames = [identity, extension];
    let stream = b"a";
    require(
        validate_frames(1, &frames, 1, stream).is_ok(),
        "adjacent optional extension was not skipped",
    )?;

    let oversized = SectionFrame {
        length: MAX_SECTION_BYTES
            .checked_add(1)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "length overflow"))?,
        ..frame(SectionKind::Reserved, 0, b"")?
    };
    require(
        validate_frames(0, &[oversized], 0, &[]) == Err(FrameValidationError::SizeLimit),
        "oversized optional extension was accepted",
    )?;

    let first = frame(SectionKind::Reserved, 0, b"x")?;
    let second = frame(SectionKind::Reserved, 1, b"")?;
    require(
        validate_frames(0, &[first, second], 1, b"x")
            == Err(FrameValidationError::DuplicateSection),
        "duplicate optional extension was accepted",
    )?;

    let identity = frame(SectionKind::Identity, 0, b"a")?;
    require(
        validate_frames(3, &[identity], 1, b"a") == Err(FrameValidationError::MissingRequired),
        "missing required section was accepted",
    )?;

    let mut wrong_digest = frame(SectionKind::Identity, 0, b"a")?;
    if let Some(first) = wrong_digest.digest.first_mut() {
        *first ^= 0xff;
    }
    require(
        validate_frames(1, &[wrong_digest], 1, b"a") == Err(FrameValidationError::DigestMismatch),
        "digest mismatch was accepted",
    )?;

    let identity = frame(SectionKind::Identity, 0, b"a")?;
    let extension = frame(SectionKind::Reserved, 1, b"")?;
    require(
        validate_frames(1, &[identity, extension], 1, stream).is_ok(),
        "invalid validation poisoned a later valid snapshot",
    )
}

#[test]
fn required_unknown_extension_fails_closed() -> TestResult {
    let (directory, file) = snapshot(128, &[(SectionKind::Reserved, b"extension".as_slice())])?;
    require(
        ValidatedSnapshot::validate(&directory, &file)
            == Err(FrameValidationError::RequiredUnknown),
        "required unknown extension was accepted",
    )?;
    let identity = frame(SectionKind::Identity, 0, b"")?;
    let reserved = frame(SectionKind::Reserved, 0, b"")?;
    require(
        validate_frames(129, &[identity, reserved], 0, &[])
            == Err(FrameValidationError::RequiredUnknown),
        "raw required unknown extension was accepted",
    )?;
    require(
        validate_frames(128, &[], 0, &[]) == Err(FrameValidationError::MissingRequired),
        "missing required unknown extension was accepted",
    )
}

#[test]
fn empty_directory_still_binds_the_declared_file_length() -> TestResult {
    let (directory, file) = snapshot(0, &[])?;
    let accepted = ValidatedSnapshot::validate(&directory, &file)?;
    assert_eq!(accepted.sections().count(), 0);
    assert_eq!(
        ValidatedSnapshot::validate(&directory, &[]),
        Err(FrameValidationError::LengthMismatch)
    );
    Ok(())
}

#[test]
fn truncated_directory_or_mismatched_stream_length_fails_closed() -> TestResult {
    let sections = [
        (SectionKind::Identity, b"identity".as_slice()),
        (SectionKind::Sweep, b"scope".as_slice()),
    ];
    let (directory, file) = snapshot(3, &sections)?;
    require(
        ValidatedSnapshot::validate(&directory, &file).is_ok(),
        "valid baseline snapshot rejected",
    )?;
    let shorter_directory = file
        .get(..file.len().saturating_sub(3))
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "short directory fixture missing"))?;
    require(
        ValidatedSnapshot::validate(&directory, shorter_directory)
            == Err(FrameValidationError::OutOfBounds),
        "stream length shorter than directory was accepted",
    )?;
    let mut longer = file.clone();
    longer.push(0);
    require(
        ValidatedSnapshot::validate(&directory, &longer)
            == Err(FrameValidationError::LengthMismatch),
        "stream length longer than directory was accepted",
    )?;
    require(
        ValidatedSnapshot::validate(&directory, &file).is_ok(),
        "mismatch validation poisoned the baseline snapshot",
    )
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(73107),
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_truncation_is_rejected_after_valid_validation(prefix in 0_usize..512) {
        let sections = [
            (SectionKind::Identity, b"identity".as_slice()),
            (SectionKind::Sweep, b"scope".as_slice()),
            (SectionKind::Reserved, b"extension".as_slice()),
        ];
        let (directory, file) = match snapshot(3, &sections) {
            Ok(fixture) => fixture,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        prop_assert!(ValidatedSnapshot::validate(&directory, &file).is_ok());
        let end = prefix.min(file.len());
        if end < file.len() {
            let truncated = file.get(..end).ok_or_else(|| TestCaseError::fail("prefix missing"))?;
            prop_assert!(ValidatedSnapshot::validate(&directory, truncated).is_err());
        }
        prop_assert!(ValidatedSnapshot::validate(&directory, &file).is_ok());
    }
}

#[test]
fn invalid_version_count_and_offset_fail_before_digest() -> TestResult {
    let frame = SectionFrame {
        kind: SectionKind::Records,
        version: 2,
        codec: SectionCodec::Cbor,
        count: 0,
        offset: 0,
        length: 0,
        digest: [0; 32],
    };
    require(
        validate_frames(0, &[frame], 0, &[]) == Err(FrameValidationError::Version(2)),
        "unsupported frame version was accepted",
    )?;
    let frame = SectionFrame {
        version: 1,
        count: 1_000_001,
        ..frame
    };
    require(
        validate_frames(0, &[frame], 0, &[]) == Err(FrameValidationError::InvalidCount),
        "invalid record count was accepted",
    )?;
    let frame = SectionFrame {
        count: 0,
        offset: u64::MAX,
        length: 1,
        ..frame
    };
    require(
        validate_frames(0, &[frame], 0, &[]) == Err(FrameValidationError::ArithmeticOverflow),
        "frame arithmetic overflow was accepted",
    )
}

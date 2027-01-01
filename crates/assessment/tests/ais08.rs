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
#![cfg(target_os = "linux")]

use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s07::{FrameValidationError, read_section};
use inventory_assessment::snapshot::s08::{PublishError, publish_snapshot};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::io::{Error as IoError, ErrorKind};
use std::path::Path;

#[path = "ais08/profile.rs"]
mod profile;

#[path = "ais08/restart.rs"]
mod restart;

#[cfg(target_os = "linux")]
#[path = "ais08/syscalls.rs"]
mod syscalls;

fn frame(kind: SectionKind, offset: u64, bytes: &[u8]) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: if kind == SectionKind::Identity {
            1
        } else {
            u32::try_from(bytes.len())?
        },
        offset,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn identity_payload(identity: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let digest: [u8; 32] = Sha256::digest(identity).into();
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(3)?.u8(1)?.u8(1)?.bytes(&digest)?;
    Ok(encoder.into_writer())
}

fn snapshot(identity: &[u8], records: &[u8]) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let resolved_identity = identity_payload(identity)?;
    let sections = [
        (SectionKind::Identity, resolved_identity.as_slice()),
        (SectionKind::Records, records),
    ];
    let mut offsets = [1024_u64, 1024_u64 + u64::try_from(resolved_identity.len())?];
    for _ in 0..8 {
        let frames = sections
            .iter()
            .zip(offsets)
            .map(|((kind, bytes), offset)| frame(*kind, offset, bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let provisional_length = offsets[1]
            .checked_add(u64::try_from(records.len())?)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture length overflow"))?;
        let provisional = SectionDirectory::build(65, frames, provisional_length)?;
        let directory_length = u64::try_from(provisional.encode()?.len())?;
        let next = [
            directory_length,
            directory_length
                .checked_add(u64::try_from(resolved_identity.len())?)
                .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture offset overflow"))?,
        ];
        let file_length = next[1]
            .checked_add(u64::try_from(records.len())?)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture length overflow"))?;
        if next == offsets {
            let next_frames = sections
                .iter()
                .zip(next)
                .map(|((kind, bytes), offset)| frame(*kind, offset, bytes))
                .collect::<Result<Vec<_>, _>>()?;
            let directory = SectionDirectory::build(65, next_frames, file_length)?;
            let encoded = directory.encode()?;
            let next_directory_length = encoded.len();
            let mut stream = encoded;
            stream.extend_from_slice(&resolved_identity);
            stream.extend_from_slice(records);
            return Ok((stream, next_directory_length));
        }
        offsets = next;
    }
    Err(IoError::new(ErrorKind::InvalidData, "fixture offsets did not stabilize").into())
}

fn assert_sections(path: &Path, expected: (&[u8], &[u8])) -> Result<(), Box<dyn Error>> {
    let stream = fs::read(path)?;
    let (identity, records) = expected;
    let resolved_identity = identity_payload(identity)?;
    let directory_length = directory_length(&stream)?;
    assert_eq!(
        read_section(&stream, directory_length, SectionKind::Identity)?.bytes,
        resolved_identity.as_slice()
    );
    assert_eq!(
        read_section(&stream, directory_length, SectionKind::Records)?.bytes,
        records
    );
    Ok(())
}

fn directory_length(stream: &[u8]) -> Result<usize, Box<dyn Error>> {
    let mut decoder = minicbor::Decoder::new(stream);
    decoder.array()?;
    decoder.u8()?;
    decoder.u8()?;
    let count = usize::from(decoder.u8()?);
    decoder.array()?;
    for _ in 0..count {
        decoder.array()?;
        decoder.u8()?;
        decoder.u8()?;
        decoder.u8()?;
        decoder.u32()?;
        decoder.u64()?;
        decoder.u64()?;
        decoder.bytes()?;
    }
    Ok(decoder.position())
}

#[test]
fn trailing_bytes_cannot_poison_the_next_publication() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("inventory.snapshot");
    let (baseline, baseline_length) = snapshot(b"previous", b"baseline")?;
    publish_snapshot(&path, &baseline, baseline_length)?;
    let (mut next, length) = snapshot(b"replacement", b"next")?;
    next.push(0);
    assert!(matches!(
        publish_snapshot(&path, &next, length),
        Err(PublishError::Invalid(FrameValidationError::LengthMismatch))
    ));
    assert_eq!(fs::read(&path)?, baseline);
    assert_eq!(next.pop(), Some(0));
    publish_snapshot(&path, &next, length)?;
    publish_snapshot(&path, &next, length)?;
    assert_eq!(fs::read(&path)?, next);
    Ok(())
}

#[test]
fn incomplete_or_corrupt_baseline_requires_explicit_recovery() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("inventory.snapshot");
    let (replacement, length) = snapshot(b"valid", b"records")?;
    let (mut damaged, _) = snapshot(b"previous", &vec![7; 16_385])?;
    *damaged.last_mut().ok_or("missing payload")? ^= 1;
    for invalid in [&[0x84, 1, 0, 0, 0x80][..], damaged.as_slice()] {
        fs::write(&path, invalid)?;
        assert!(matches!(
            publish_snapshot(&path, &replacement, length),
            Err(PublishError::BeforeRename(error)) if error.kind() == ErrorKind::InvalidData
        ));
        assert_eq!(fs::read(&path)?, invalid);
    }
    fs::remove_file(&path)?;
    publish_snapshot(&path, &replacement, length)?;
    assert_eq!(fs::read(&path)?, replacement);
    Ok(())
}

#[test]
fn preexisting_optional_typed_frames_cannot_be_replaced_by_records() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("inventory.snapshot");
    let (mut baseline, _) = restart::typed_fixture(200, [0x43; 32])?;
    let mut header = minicbor::Decoder::new(&baseline);
    header.array()?;
    header.u8()?;
    assert_eq!(header.u8()?, 0x3f);
    let end = header.position();
    *baseline
        .get_mut(..end)
        .and_then(|bytes| bytes.last_mut())
        .ok_or("missing bitmap")? = 1;
    fs::write(&path, &baseline)?;
    let (weak, length) = snapshot(b"weak", b"records")?;
    assert!(matches!(
        publish_snapshot(&path, &weak, length),
        Err(PublishError::BeforeRename(error)) if error.kind() == ErrorKind::InvalidData
    ));
    assert_eq!(fs::read(&path)?, baseline);
    Ok(())
}

#[test]
fn shared_writable_parent_refuses_publication_before_staging() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("inventory.snapshot");
    let (baseline, length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&path, &baseline, length)?;
    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o770))?;
    let (next, resolved_length) = snapshot(b"next", b"records")?;
    assert!(matches!(
        publish_snapshot(&path, &next, resolved_length),
        Err(PublishError::BeforeRename(error)) if error.kind() == ErrorKind::PermissionDenied
    ));
    assert_eq!(fs::read(&path)?, baseline);
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

#[test]
fn replacement_twice_reopens_with_both_verified_sections() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (first, first_length) = snapshot(b"account-a", b"resource-a")?;
    let (second, _) = snapshot(b"account-b", b"resource-b")?;
    let (third, _) = snapshot(b"account-c", b"resource-c")?;

    publish_snapshot(&destination, &first, first_length)?;
    assert_sections(&destination, (b"account-a", b"resource-a"))?;
    publish_snapshot(&destination, &second, directory_length(&second)?)?;
    assert_sections(&destination, (b"account-b", b"resource-b"))?;
    publish_snapshot(&destination, &third, directory_length(&third)?)?;
    assert_sections(&destination, (b"account-c", b"resource-c"))?;
    Ok(())
}

#[test]
fn malformed_directory_after_success_preserves_previous_bytes() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (valid, directory_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &valid, directory_length)?;
    let before = fs::read(&destination)?;

    let malformed = b"not-a-directory";
    let error = publish_snapshot(&destination, malformed, malformed.len());
    assert!(matches!(
        error,
        Err(PublishError::Invalid(
            FrameValidationError::InvalidDirectory
        ))
    ));
    assert_eq!(fs::read(&destination)?, before);
    Ok(())
}

#[test]
fn corrupt_peer_after_success_preserves_previous_bytes() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (valid, directory_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &valid, directory_length)?;
    let before = fs::read(&destination)?;
    let (mut corrupt, corrupt_directory_length) = snapshot(b"peer", b"changed")?;
    let last = corrupt
        .last_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture is empty"))?;
    *last ^= 1;

    assert!(matches!(
        publish_snapshot(&destination, &corrupt, corrupt_directory_length),
        Err(PublishError::Invalid(FrameValidationError::DigestMismatch))
    ));
    assert_eq!(fs::read(&destination)?, before);
    Ok(())
}

#[test]
fn oversized_directory_after_success_preserves_previous_bytes() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (valid, directory_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &valid, directory_length)?;
    let before = fs::read(&destination)?;

    assert!(matches!(
        publish_snapshot(&destination, &valid, usize::MAX),
        Err(PublishError::Invalid(FrameValidationError::OutOfBounds))
    ));
    assert_eq!(fs::read(&destination)?, before);
    Ok(())
}

#[test]
fn directory_length_off_by_one_is_rejected_without_replacing_baseline() -> Result<(), Box<dyn Error>>
{
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (valid, directory_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &valid, directory_length)?;
    let before = fs::read(&destination)?;
    let too_short = directory_length
        .checked_sub(1)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture directory is empty"))?;
    let too_long = directory_length
        .checked_add(1)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture directory length overflow"))?;

    for invalid_length in [too_short, too_long] {
        assert!(matches!(
            publish_snapshot(&destination, &valid, invalid_length),
            Err(PublishError::Invalid(
                FrameValidationError::InvalidDirectory
            ))
        ));
        assert_eq!(fs::read(&destination)?, before);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn replacement_uses_private_mode_even_when_previous_file_is_broadly_readable()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (baseline, baseline_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &baseline, baseline_length)?;
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o644))?;
    let (replacement, replacement_length) = snapshot(b"private", b"replacement")?;

    publish_snapshot(&destination, &replacement, replacement_length)?;
    assert_eq!(fs::metadata(&destination)?.permissions().mode() & 0o077, 0);
    assert_sections(&destination, (b"private", b"replacement"))?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn directory_marked_destinations_never_replace_existing_snapshot() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (baseline, directory_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &baseline, directory_length)?;

    let dot_path = destination.join(".");
    let mut slash_path = destination.as_os_str().to_os_string();
    slash_path.push("/");
    let inner_slash_path = Path::new(&slash_path);
    for marked in [dot_path.as_path(), inner_slash_path] {
        assert!(matches!(
            publish_snapshot(marked, &baseline, directory_length),
            Err(PublishError::BeforeRename(error))
                if error.kind() == ErrorKind::InvalidInput
        ));
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, baseline);
        assert_sections(&destination, (b"baseline", b"records"))?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn directory_marked_destinations_do_not_create_missing_snapshot() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("missing.snapshot");
    let (replacement, directory_length) = snapshot(b"replacement", b"records")?;
    let dot_path = destination.join(".");
    let mut slash_path = destination.as_os_str().to_os_string();
    slash_path.push("/");
    let inner_slash_path = Path::new(&slash_path);

    for marked in [dot_path.as_path(), inner_slash_path] {
        assert!(matches!(
            publish_snapshot(marked, &replacement, directory_length),
            Err(PublishError::BeforeRename(error))
                if error.kind() == ErrorKind::InvalidInput
        ));
        assert!(!destination.exists());
        assert_eq!(fs::read_dir(directory.path())?.count(), 0);
    }
    Ok(())
}

#[test]
fn rejects_directory_destination_before_staging_and_preserves_its_contents()
-> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("snapshot-directory");
    fs::create_dir(&destination)?;
    let sentinel = destination.join("keep");
    fs::write(&sentinel, b"baseline")?;
    let (replacement, directory_length) = snapshot(b"replacement", b"records")?;

    assert!(matches!(
        publish_snapshot(&destination, &replacement, directory_length),
        Err(PublishError::BeforeRename(_))
    ));
    assert_eq!(fs::read(&sentinel)?, b"baseline");
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1508),
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_valid_section_bytes_survive_replace_reject_and_reopen(
        identity in prop::collection::vec(any::<u8>(), 0..128),
        records in prop::collection::vec(any::<u8>(), 0..128),
        replacement_identity in prop::collection::vec(any::<u8>(), 0..128),
        replacement_records in prop::collection::vec(any::<u8>(), 0..128),
    ) {
        let directory = tempfile::tempdir().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let destination = directory.path().join("inventory.snapshot");
        let (stream, directory_length) = snapshot(&identity, &records)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        publish_snapshot(&destination, &stream, directory_length)
            .map_err(|error| TestCaseError::fail(format!("first publish: {error:?}")))?;

        let (replacement, replacement_directory_length) =
            snapshot(&replacement_identity, &replacement_records)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
        publish_snapshot(&destination, &replacement, replacement_directory_length)
            .map_err(|error| TestCaseError::fail(format!("replacement: {error:?}")))?;

        prop_assert!(matches!(
            publish_snapshot(&destination, b"not-a-directory", b"not-a-directory".len()),
            Err(PublishError::Invalid(FrameValidationError::InvalidDirectory))
        ));
        assert_sections(
            &destination,
            (replacement_identity.as_slice(), replacement_records.as_slice()),
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1509),
        ..ProptestConfig::default()
    })]

    #[test]
    fn typed_baseline_rejects_corruption_and_recovers_with_fresh_reader(
        observed_at in 200_i64..10_000,
        digest_byte in any::<u8>(),
    ) {
        let directory = tempfile::tempdir()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let destination = directory.path().join("inventory.snapshot");
        let baseline_digest = [digest_byte; 32];
        let replacement_digest = [digest_byte.wrapping_add(1); 32];
        let replacement_observed_at = observed_at + 1;
        let (baseline, baseline_length) = restart::typed_fixture(observed_at, baseline_digest)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let (mut replacement, replacement_length) =
            restart::typed_fixture(replacement_observed_at, replacement_digest)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;

        publish_snapshot(&destination, &baseline, baseline_length)
            .map_err(|error| TestCaseError::fail(format!("baseline publish: {error:?}")))?;
        let published = fs::read(&destination)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(published.as_slice(), baseline.as_slice());
        restart::verify_restart(&published, baseline_length, &baseline_digest, observed_at)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        let original_byte = replacement
            .last()
            .copied()
            .ok_or_else(|| TestCaseError::fail("typed replacement is empty"))?;
        if let Some(last) = replacement.last_mut() {
            *last ^= 1;
        }
        let rejection = publish_snapshot(&destination, &replacement, replacement_length);
        if let Some(last) = replacement.last_mut() {
            *last = original_byte;
        }
        prop_assert!(matches!(
            rejection,
            Err(PublishError::Invalid(FrameValidationError::DigestMismatch))
        ));

        let reopened = fs::read(&destination)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(reopened.as_slice(), baseline.as_slice());
        restart::verify_restart(&reopened, baseline_length, &baseline_digest, observed_at)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        publish_snapshot(&destination, &replacement, replacement_length)
            .map_err(|error| TestCaseError::fail(format!("replacement publish: {error:?}")))?;
        let recovered = fs::read(&destination)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(recovered.as_slice(), replacement.as_slice());
        restart::verify_restart(
            &recovered,
            replacement_length,
            &replacement_digest,
            replacement_observed_at,
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    }
}

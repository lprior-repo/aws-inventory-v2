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

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

use inventory_assessment::history::h05::{
    FixedOffset, HistoryError, HistoryFileInput, HistoryIndex, HistoryPolicy,
    MAX_HISTORY_INPUT_BYTES, MAX_HISTORY_SNAPSHOTS, SnapshotId,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s01::{
    DirectoryError, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::s05::{EndpointEvidenceSet, ReferenceSection};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_assessment::snapshot::snap::SnapshotError;
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, ResourceId, ScopeOutcome, ServiceId, TagCoverage,
    TagSource,
};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::io::{Error as IoError, ErrorKind};
use std::path::{Path, PathBuf};

const KINDS: [SectionKind; 7] = [
    SectionKind::Identity,
    SectionKind::Sweep,
    SectionKind::History,
    SectionKind::Tags,
    SectionKind::Edges,
    SectionKind::Authority,
    SectionKind::Records,
];

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn record_list(record: &[u8]) -> TestResult<Vec<u8>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(1)?.bytes(record)?;
    Ok(encoder.into_writer())
}

fn payloads(
    catalog_digest: &[u8; 32],
    finished_at_ms: i64,
    name: &str,
) -> TestResult<Vec<Vec<u8>>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog_digest)?;
    let sweep_identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse("123456789012")?],
        regions: vec![inventory_core::inventory::Region::parse("us-east-1")?],
        services: vec![ServiceId::parse("ec2")?],
        operations: vec![OperationId::parse("DescribeInstances")?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(finished_at_ms)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse(name)?,
    })?;
    let sweep = SweepSnapshot::new(
        sweep_identity,
        vec![ScopeCoverage::new(
            AccountId::parse("123456789012")?,
            inventory_core::inventory::Region::parse("us-east-1")?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            ScopeOutcome::Complete,
        )],
    )?
    .to_bytes()?;
    let timestamp = u64::try_from(finished_at_ms)?;
    let observation = ObservationHistory::new(
        ResourceIdentity::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-history",
        )?,
        &[0x13; 32],
        timestamp,
        timestamp,
        "inventory-api",
    )?;
    let mut history_record = Vec::new();
    observation.encode(&mut history_record)?;
    let history = record_list(&history_record)?;
    let tags = TagHistory::new(
        inventory_core::inventory::ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: inventory_core::inventory::Region::parse("us-east-1")?,
            kind: inventory_core::inventory::Kind::parse("aws::ec2::instance")?,
            id: ResourceId::parse("i-history")?,
        },
        TagCoverage::Complete,
        TagSource::Dedicated,
        finished_at_ms,
        Some(finished_at_ms),
        vec![TagPair {
            key: "owner",
            value: "inventory",
        }],
    )?
    .to_bytes()?;
    let resolved_tags = record_list(&tags)?;
    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority = inventory_assessment::snapshot::s06::AuthoritySnapshot {
        resource_count: 0,
        scopes: Vec::new(),
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    }
    .encode()?;
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        &[],
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    Ok(vec![
        identity,
        sweep,
        history,
        resolved_tags,
        edges,
        authority,
        records,
    ])
}

fn snapshot_file(
    catalog_digest: &[u8; 32],
    finished_at_ms: i64,
    name: &str,
) -> TestResult<Vec<u8>> {
    let payloads = payloads(catalog_digest, finished_at_ms, name)?;
    let mut directory_length = 4096_u64;
    for _ in 0..8 {
        let mut offset = directory_length;
        let mut frames = Vec::new();
        for (kind, payload) in KINDS.iter().zip(&payloads) {
            let length = u64::try_from(payload.len())?;
            frames.push(SectionFrame {
                kind: *kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count: match kind {
                    SectionKind::Edges | SectionKind::Authority | SectionKind::Records => 0,
                    _ => 1,
                },
                offset,
                length,
                digest: Sha256::digest(payload).into(),
            });
            offset = offset
                .checked_add(length)
                .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "snapshot length overflow"))?;
        }
        let directory = SectionDirectory::build(0x7f, frames, offset)?;
        let mut file = directory.encode()?;
        let encoded_length = u64::try_from(file.len())?;
        if encoded_length == directory_length {
            for payload in &payloads {
                file.extend_from_slice(payload);
            }
            if u64::try_from(file.len())? != offset {
                return Err(
                    IoError::new(ErrorKind::InvalidData, "snapshot length mismatch").into(),
                );
            }
            return Ok(file);
        }
        directory_length = encoded_length;
    }
    Err(IoError::new(ErrorKind::InvalidData, "directory length did not converge").into())
}

fn write_snapshot(directory: &Path, name: &str, bytes: &[u8]) -> TestResult<PathBuf> {
    let path = directory.join(name);
    fs::write(&path, bytes)?;
    Ok(path)
}

fn file_input(id: u64, path: &Path) -> TestResult<HistoryFileInput<'_>> {
    Ok(HistoryFileInput {
        id: SnapshotId::new(id)?,
        path,
    })
}

fn identity(digest: &[u8; 32]) -> SnapshotIdentity<'_> {
    SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: digest,
    }
}

fn two_equal_timestamp_files(directory: &Path, digest: &[u8; 32]) -> TestResult<[PathBuf; 2]> {
    let first = snapshot_file(digest, 200_000, "first")?;
    let second = snapshot_file(digest, 200_000, "second")?;
    Ok([
        write_snapshot(directory, "first.snap", &first)?,
        write_snapshot(directory, "second.snap", &second)?,
    ])
}

#[test]
fn as_of_uses_timezone_retention_boundary_and_stable_timestamp_id_order() -> TestResult {
    let digest = [0x5a; 32];
    let temp = tempfile::tempdir()?;
    let old_bytes = snapshot_file(&digest, 50_000, "old")?;
    let boundary_bytes = snapshot_file(&digest, 100_000, "boundary")?;
    let old = write_snapshot(temp.path(), "old.snap", &old_bytes)?;
    let boundary = write_snapshot(temp.path(), "boundary.snap", &boundary_bytes)?;
    let [tie_low, tie_high] = two_equal_timestamp_files(temp.path(), &digest)?;
    let inputs = [
        file_input(u64::MAX, &tie_high)?,
        file_input(4, &old)?,
        file_input(u64::MAX - 1, &tie_low)?,
        file_input(1, &boundary)?,
    ];
    let policy = HistoryPolicy::new(FixedOffset::new(3_600)?, 3_700_000)?;
    let index = HistoryIndex::build(&identity(&digest), policy, &inputs)?;

    check_eq!(index.policy(), policy);
    check!(matches!(
        index.as_of(-1),
        Err(HistoryError::InvalidTimestamp)
    ));
    check!(matches!(
        index.as_of(3_699_999),
        Err(HistoryError::BeforeRetentionBoundary),
    ));
    let selected = index
        .as_of(3_700_000)?
        .ok_or("retention boundary had no prior snapshot")?;
    check_eq!(selected.id().value(), 1);
    check_eq!(selected.created_at_ms(), 100_000);
    let between_snapshots = index.with_as_of(&identity(&digest), 3_750_000, |id, snapshot| {
        (id.value(), snapshot.finished_at_ms())
    })?;
    check_eq!(between_snapshots, Some((1, 100_000)));
    let old_only_index = HistoryIndex::build(&identity(&digest), policy, &[file_input(4, &old)?])?;
    check!(old_only_index.as_of(3_750_000)?.is_none());
    let latest_selection = index
        .as_of(3_800_000)?
        .ok_or("latest as-of snapshot missing")?;
    check_eq!(latest_selection.id().value(), u64::MAX);
    check_eq!(latest_selection.created_at_ms(), 200_000);
    let consumed = index.with_as_of(&identity(&digest), 3_800_000, |id, snapshot| {
        (
            id.value(),
            snapshot.finished_at_ms(),
            snapshot.section(SectionKind::Records).is_some(),
        )
    })?;
    check_eq!(consumed, Some((u64::MAX, 200_000, true)));
    let empty_policy = HistoryPolicy::new(FixedOffset::new(0)?, 0)?;
    let empty_index = HistoryIndex::build(&identity(&digest), empty_policy, &[])?;
    check!(empty_index.as_of(0)?.is_none());
    let history = index.snapshots().collect::<Vec<_>>();
    check_eq!(
        history
            .iter()
            .map(|snapshot| snapshot.id().value())
            .collect::<Vec<_>>(),
        [4, 1, u64::MAX - 1, u64::MAX]
    );
    check_eq!(
        history
            .iter()
            .map(|snapshot| snapshot.created_at_ms())
            .collect::<Vec<_>>(),
        [50_000, 100_000, 200_000, 200_000]
    );
    check_eq!(index.snapshots().len(), 4);
    check_eq!(
        index
            .snapshots()
            .next_back()
            .map(|snapshot| snapshot.id().value()),
        Some(u64::MAX)
    );
    let by_id = index.with_snapshot_id(
        &identity(&digest),
        SnapshotId::new(u64::MAX - 1)?,
        |id, snapshot| (id.value(), snapshot.finished_at_ms()),
    )?;
    check_eq!(by_id, Some((u64::MAX - 1, 200_000)));
    let tie_low_bytes = fs::read(&tie_low)?;
    let by_id_bytes = index.with_snapshot_id_bytes(
        &identity(&digest),
        SnapshotId::new(u64::MAX - 1)?,
        |id, snapshot, bytes| {
            (
                id.value(),
                snapshot.finished_at_ms(),
                bytes == tie_low_bytes,
            )
        },
    )?;
    check_eq!(by_id_bytes, Some((u64::MAX - 1, 200_000, true)));
    let tie_high_bytes = fs::read(&tie_high)?;
    let by_as_of_bytes =
        index.with_as_of_bytes(&identity(&digest), 3_800_000, |id, snapshot, bytes| {
            (
                id.value(),
                snapshot.finished_at_ms(),
                bytes == tie_high_bytes,
            )
        })?;
    check_eq!(by_as_of_bytes, Some((u64::MAX, 200_000, true)));
    check!(matches!(
        index.with_snapshot_id(&identity(&digest), SnapshotId::new(99)?, |_, _| ()),
        Ok(None),
    ));
    Ok(())
}

#[test]
fn corrupt_digest_fails_closed_and_the_same_immutable_index_recovers() -> TestResult {
    let digest = [0x31; 32];
    let temp = tempfile::tempdir()?;
    let valid = snapshot_file(&digest, 100_000, "baseline")?;
    let replacement = snapshot_file(&digest, 100_000, "mutated!")?;
    let path = write_snapshot(temp.path(), "chosen.snap", &valid)?;
    let input = [file_input(7, &path)?];
    let policy = HistoryPolicy::new(FixedOffset::new(0)?, 0)?;
    let index = HistoryIndex::build(&identity(&digest), policy, &input)?;
    let wrong_digest = [0x32; 32];
    check!(matches!(
        HistoryIndex::build(&identity(&wrong_digest), policy, &input),
        Err(HistoryError::Snapshot(SnapshotError::Identity(error)))
            if !error.catalog_matches
    ));
    check_eq!(fs::read(&path)?, valid);
    check_eq!(
        index
            .as_of(150_000)?
            .map(|selection| { (selection.id().value(), selection.created_at_ms()) }),
        Some((7, 100_000))
    );
    check_eq!(fs::read(&path)?, valid);
    check_eq!(
        index.with_as_of(&identity(&digest), 150_000, |id, snap| {
            (id.value(), snap.finished_at_ms())
        })?,
        Some((7, 100_000))
    );
    check_eq!(
        index.with_as_of_bytes(&identity(&digest), 150_000, |id, snap, bytes| {
            (id.value(), snap.finished_at_ms(), bytes == valid.as_slice())
        })?,
        Some((7, 100_000, true))
    );
    let mut wrong_identity_consumer_called = false;
    check!(matches!(
        index.with_as_of(&identity(&wrong_digest), 150_000, |id, snap| {
            wrong_identity_consumer_called = true;
            (id.value(), snap.finished_at_ms())
        }),
        Err(HistoryError::Snapshot(SnapshotError::Identity(error)))
            if !error.catalog_matches
    ));
    check!(!wrong_identity_consumer_called);

    let mut corrupted_consumer_called = false;
    fs::write(&path, replacement)?;
    check!(matches!(
        index.as_of(150_000),
        Err(HistoryError::FileDigestMismatch),
    ));
    let mut corrupt_id_consumer_called = false;
    check!(matches!(
        index.with_snapshot_id(&identity(&digest), SnapshotId::new(7)?, |id, snap| {
            corrupt_id_consumer_called = true;
            (id.value(), snap.finished_at_ms())
        }),
        Err(HistoryError::FileDigestMismatch),
    ));
    check!(!corrupt_id_consumer_called);
    check!(matches!(
        index.with_as_of(&identity(&digest), 250_000, |id, snap| {
            corrupted_consumer_called = true;
            (id.value(), snap.finished_at_ms())
        }),
        Err(HistoryError::FileDigestMismatch),
    ));
    check!(!corrupted_consumer_called);
    let mut corrupt_bytes_consumer_called = false;
    check!(matches!(
        index.with_as_of_bytes(&identity(&digest), 250_000, |id, snap, bytes| {
            corrupt_bytes_consumer_called = true;
            (id.value(), snap.finished_at_ms(), bytes.len())
        }),
        Err(HistoryError::FileDigestMismatch),
    ));
    check!(!corrupt_bytes_consumer_called);
    fs::write(&path, valid)?;
    check_eq!(
        index.with_as_of(&identity(&digest), 150_000, |id, snap| {
            (id.value(), snap.finished_at_ms())
        })?,
        Some((7, 100_000))
    );
    let reopened_index = HistoryIndex::build(
        &identity(&digest),
        HistoryPolicy::new(FixedOffset::new(0)?, 0)?,
        &input,
    )?;
    check_eq!(
        reopened_index.with_as_of(&identity(&digest), 150_000, |id, snap| {
            (id.value(), snap.finished_at_ms())
        })?,
        Some((7, 100_000))
    );
    Ok(())
}

#[test]
fn duplicate_ids_and_digest_identity_fail_without_replacing_files() -> TestResult {
    let digest = [0x42; 32];
    let temp = tempfile::tempdir()?;
    let bytes = snapshot_file(&digest, 100_000, "same")?;
    let first = write_snapshot(temp.path(), "first.snap", &bytes)?;
    let second = write_snapshot(temp.path(), "second.snap", &bytes)?;
    let policy = HistoryPolicy::new(FixedOffset::new(0)?, 0)?;
    check!(matches!(
        HistoryIndex::build(&identity(&digest), policy, &[file_input(1, &first)?, file_input(1, &second)?]),
        Err(HistoryError::DuplicateSnapshotId(id)) if id.value() == 1
    ));
    check!(matches!(
        HistoryIndex::build(
            &identity(&digest),
            policy,
            &[file_input(1, &first)?, file_input(2, &second)?]
        ),
        Err(HistoryError::DuplicateSnapshotDigest),
    ));
    check_eq!(fs::read(&first)?, bytes);
    check_eq!(fs::read(&second)?, bytes);
    Ok(())
}

#[test]
fn path_type_and_snapshot_codec_are_validated_before_indexing() -> TestResult {
    let digest = [0x73; 32];
    let temp = tempfile::tempdir()?;
    let valid = snapshot_file(&digest, 100_000, "codec")?;
    let file = write_snapshot(temp.path(), "codec.snap", &valid)?;
    let directory = temp.path().join("not-a-file");
    fs::create_dir(&directory)?;
    let policy = HistoryPolicy::new(FixedOffset::new(0)?, 0)?;
    check!(matches!(
        HistoryIndex::build(&identity(&digest), policy, &[file_input(1, &directory)?]),
        Err(HistoryError::Io(error)) if error.kind() == ErrorKind::InvalidInput
    ));
    let mut invalid_codec = valid;
    let codec_position = codec_position(&invalid_codec)?;
    *invalid_codec
        .get_mut(codec_position)
        .ok_or("missing codec field")? = 2;
    fs::write(&file, invalid_codec)?;
    check!(matches!(
        HistoryIndex::build(&identity(&digest), policy, &[file_input(1, &file)?]),
        Err(HistoryError::Snapshot(SnapshotError::Directory(
            DirectoryError::UnknownCodec(2)
        )))
    ));
    Ok(())
}

fn codec_position(file: &[u8]) -> TestResult<usize> {
    let mut decoder = minicbor::Decoder::new(file);
    if decoder.array()? != Some(4) {
        return Err(IoError::new(ErrorKind::InvalidData, "bad directory shape").into());
    }
    decoder.u8()?;
    decoder.u8()?;
    decoder.u8()?;
    decoder.array()?;
    decoder.array()?;
    decoder.u8()?;
    decoder.u8()?;
    Ok(decoder.position())
}

proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0005),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn adjacent_ids_tie_break_by_id_independent_of_input_order(
        lower_id in 1_u64..u64::MAX,
        timestamp_ms in 100_000_i64..=1_000_000_i64,
    ) {
        let temp = tempfile::tempdir()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let digest = [0x65; 32];
        let lower_bytes = snapshot_file(&digest, timestamp_ms, "tie-lower")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let upper_bytes = snapshot_file(&digest, timestamp_ms, "tie-upper")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let lower_path = write_snapshot(temp.path(), "lower.snap", &lower_bytes)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let upper_path = write_snapshot(temp.path(), "upper.snap", &upper_bytes)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let lower_input = file_input(lower_id, &lower_path)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let upper_id = lower_id.checked_add(1)
            .ok_or_else(|| TestCaseError::fail("adjacent snapshot ID overflowed"))?;
        let upper_input = file_input(upper_id, &upper_path)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let policy = HistoryPolicy::new(FixedOffset::new(0)
            .map_err(|error| TestCaseError::fail(error.to_string()))?, 0)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        for inputs in [[lower_input, upper_input], [upper_input, lower_input]] {
            let index = HistoryIndex::build(&identity(&digest), policy, &inputs)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let selected_id = index.as_of(timestamp_ms)
                .map_err(|error| TestCaseError::fail(error.to_string()))?
                .map(|selection| selection.id().value());
            prop_assert_eq!(selected_id, Some(upper_id));
            let enumerated_ids = index.snapshots()
                .map(|snapshot| snapshot.id().value())
                .collect::<Vec<_>>();
            prop_assert_eq!(enumerated_ids, [lower_id, upper_id]);
        }
    }
}

#[test]
fn history_count_and_byte_bounds_reject_oversized_inputs() -> TestResult {
    let digest = [0x24; 32];
    let temp = tempfile::tempdir()?;
    let policy = HistoryPolicy::new(FixedOffset::new(0)?, 0)?;
    let missing_path = temp.path().join("count-bound-does-not-open.snap");
    let excessive_count = u64::try_from(
        MAX_HISTORY_SNAPSHOTS
            .checked_add(1)
            .ok_or("history count limit overflow")?,
    )?;
    let excessive_inputs = (1..=excessive_count)
        .map(|id| {
            Ok(HistoryFileInput {
                id: SnapshotId::new(id)?,
                path: missing_path.as_path(),
            })
        })
        .collect::<TestResult<Vec<_>>>()?;
    check!(matches!(
        HistoryIndex::build(&identity(&digest), policy, &excessive_inputs),
        Err(HistoryError::TooManySnapshots)
    ));
    let maximum_count_inputs = (1..=u64::try_from(MAX_HISTORY_SNAPSHOTS)?)
        .map(|id| {
            Ok(HistoryFileInput {
                id: SnapshotId::new(id)?,
                path: missing_path.as_path(),
            })
        })
        .collect::<TestResult<Vec<_>>>()?;
    check!(matches!(
        HistoryIndex::build(&identity(&digest), policy, &maximum_count_inputs),
        Err(HistoryError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound
    ));

    let aggregate_size = MAX_HISTORY_INPUT_BYTES
        .checked_add(1)
        .ok_or("history byte limit overflow")?;
    let aggregate_path = temp.path().join("aggregate-limit.snap");
    fs::File::create(&aggregate_path)?.set_len(aggregate_size)?;
    check!(matches!(
        HistoryIndex::build(
            &identity(&digest),
            policy,
            &[file_input(1, &aggregate_path)?]
        ),
        Err(HistoryError::HistoryInputBytesExceeded)
    ));

    let exact_aggregate_path = temp.path().join("aggregate-limit-exact.snap");
    fs::File::create(&exact_aggregate_path)?.set_len(MAX_HISTORY_INPUT_BYTES)?;
    check!(matches!(
        HistoryIndex::build(
            &identity(&digest),
            policy,
            &[file_input(1, &exact_aggregate_path)?]
        ),
        Err(HistoryError::Snapshot(_))
    ));

    let bytes_per_mebibyte = 1_024_u64
        .checked_mul(1_024)
        .ok_or("history mebibyte size overflow")?;
    let per_file_limit = bytes_per_mebibyte
        .checked_mul(256)
        .ok_or("history per-file size limit overflow")?;
    let per_file_overflow = per_file_limit
        .checked_add(1)
        .ok_or("history per-file overflow size overflow")?;
    let per_file_path = temp.path().join("per-file-limit.snap");
    fs::File::create(&per_file_path)?.set_len(per_file_overflow)?;
    check!(matches!(
        HistoryIndex::build(
            &identity(&digest),
            policy,
            &[file_input(1, &per_file_path)?]
        ),
        Err(HistoryError::Snapshot(SnapshotError::FileSize))
    ));

    let exact_per_file_path = temp.path().join("per-file-limit-exact.snap");
    fs::File::create(&exact_per_file_path)?.set_len(per_file_limit)?;
    check!(matches!(
        HistoryIndex::build(
            &identity(&digest),
            policy,
            &[file_input(1, &exact_per_file_path)?]
        ),
        Err(HistoryError::HistoryInputBytesExceeded)
    ));

    let cumulative_file_size = bytes_per_mebibyte
        .checked_mul(32)
        .and_then(|size| size.checked_add(1))
        .ok_or("history aggregate fixture size overflow")?;
    let first_aggregate_path = temp.path().join("aggregate-first.snap");
    let second_aggregate_path = temp.path().join("aggregate-second.snap");
    fs::File::create(&first_aggregate_path)?.set_len(cumulative_file_size)?;
    fs::File::create(&second_aggregate_path)?.set_len(cumulative_file_size)?;
    check!(matches!(
        HistoryIndex::build(
            &identity(&digest),
            policy,
            &[
                file_input(1, &first_aggregate_path)?,
                file_input(2, &second_aggregate_path)?,
            ]
        ),
        Err(HistoryError::HistoryInputBytesExceeded)
    ));
    Ok(())
}

#[test]
fn invalid_id_timezone_and_retention_values_are_typed_errors() -> TestResult {
    let maximum_negative_offset = FixedOffset::new(-50_400)?;
    let maximum_positive_offset = FixedOffset::new(50_400)?;
    let east_offset_policy = HistoryPolicy::new(maximum_positive_offset, 50_400_000)?;
    let east_offset_index = HistoryIndex::build(&identity(&[0_u8; 32]), east_offset_policy, &[])?;
    check!(matches!(
        east_offset_index.as_of(1),
        Err(HistoryError::InvalidTimestamp)
    ));
    let maximum_offset_policy = HistoryPolicy::new(maximum_negative_offset, 50_400_000)?;
    let digest = [0_u8; 32];
    let empty_index = HistoryIndex::build(&identity(&digest), maximum_offset_policy, &[])?;
    check!(matches!(
        empty_index.as_of(i64::MAX),
        Err(HistoryError::TimestampOverflow),
    ));
    check!(matches!(
        SnapshotId::new(0),
        Err(HistoryError::InvalidSnapshotId)
    ));
    check!(matches!(
        FixedOffset::new(50_401),
        Err(HistoryError::InvalidTimeZoneOffset),
    ));
    check!(matches!(
        FixedOffset::new(-50_401),
        Err(HistoryError::InvalidTimeZoneOffset),
    ));
    check!(matches!(
        HistoryPolicy::new(FixedOffset::new(0)?, -1),
        Err(HistoryError::InvalidTimestamp),
    ));
    check!(matches!(
        HistoryPolicy::new(FixedOffset::new(-1)?, i64::MAX),
        Err(HistoryError::TimestampOverflow),
    ));
    Ok(())
}

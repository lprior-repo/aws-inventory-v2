#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::{
    history::h05::{
        FixedOffset, HistoryError, HistoryFileInput, HistoryIndex, HistoryPolicy, SnapshotId,
    },
    snapshot::{
        SnapshotIdentity,
        s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind},
        s02::{
            ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode,
            SweepSnapshot,
        },
        s03::{ObservationHistory, ResourceIdentity},
        s04::{TagHistory, TagPair},
        s05::{EndpointEvidenceSet, ReferenceSection},
        s06::{AuthoritySnapshot, RecordOutcome},
        snap::SnapshotError,
    },
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{
        AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome,
        ServiceId, TagCoverage, TagSource,
    },
};
use inventory_fleet_core::Partition;
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};
use std::{error::Error, fs, io};
use tempfile::tempdir;

const MAX_FUZZ_INPUT: usize = 2;
const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KINDS: [SectionKind; 7] = [
    SectionKind::Identity,
    SectionKind::Sweep,
    SectionKind::History,
    SectionKind::Tags,
    SectionKind::Edges,
    SectionKind::Authority,
    SectionKind::Records,
];

type FixtureResult<T> = Result<T, Box<dyn Error>>;

fn record_list(record: &[u8]) -> FixtureResult<Vec<u8>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(1)?.bytes(record)?;
    Ok(encoder.into_writer())
}

fn payloads(
    catalog_digest: &[u8; 32],
    finished_at_ms: i64,
    name: &str,
) -> FixtureResult<Vec<Vec<u8>>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog_digest)?;
    let sweep_identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse(ACCOUNT)?],
        regions: vec![Region::parse(REGION)?],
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
            AccountId::parse(ACCOUNT)?,
            Region::parse(REGION)?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            ScopeOutcome::Complete,
        )],
    )?
    .to_bytes()?;
    let timestamp = u64::try_from(finished_at_ms)?;
    let observation = ObservationHistory::new(
        ResourceIdentity::new(ACCOUNT, REGION, "aws::ec2::instance", "i-history")?,
        &[0x13; 32],
        timestamp,
        timestamp,
        "inventory-api",
    )?;
    let mut history_record = Vec::new();
    observation.encode(&mut history_record)?;
    let history = record_list(&history_record)?;
    let tags = TagHistory::new(
        ResourceKey {
            account: AccountId::parse(ACCOUNT)?,
            region: Region::parse(REGION)?,
            kind: Kind::parse("aws::ec2::instance")?,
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
    let tags = record_list(&tags)?;
    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority = AuthoritySnapshot {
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
        identity, sweep, history, tags, edges, authority, records,
    ])
}

fn snapshot_file(
    catalog_digest: &[u8; 32],
    finished_at_ms: i64,
    name: &str,
) -> FixtureResult<Vec<u8>> {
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
                .ok_or_else(|| io::Error::other("snapshot length overflow"))?;
        }
        let directory = SectionDirectory::build(0x7f, frames, offset)?;
        let mut file = directory.encode()?;
        let encoded_length = u64::try_from(file.len())?;
        if encoded_length == directory_length {
            for payload in &payloads {
                file.extend_from_slice(payload);
            }
            if u64::try_from(file.len())? != offset {
                return Err(io::Error::other("snapshot length mismatch").into());
            }
            return Ok(file);
        }
        directory_length = encoded_length;
    }
    Err(io::Error::other("directory length did not converge").into())
}

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_FUZZ_INPUT {
        return;
    }
    let Ok(directory) = tempdir() else {
        return;
    };
    static CATALOG: std::sync::OnceLock<RuntimeCatalog<'static>> = std::sync::OnceLock::new();
    let catalog = CATALOG.get_or_init(|| {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../catalog/aws-api.catalog"))
            .expect("reviewed catalog must decode")
    });
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    let finished_at_ms = 100_000 + i64::from(data.first().copied().unwrap_or(0)) * 1_000;
    let Ok(valid) = snapshot_file(identity.catalog_digest, finished_at_ms, "baseline") else {
        return;
    };
    let path = directory.path().join("selected.snap");
    if fs::write(&path, &valid).is_err() {
        return;
    }
    let Ok(timezone) = FixedOffset::new(0) else {
        return;
    };
    let Ok(policy) = HistoryPolicy::new(timezone, 0) else {
        return;
    };
    let Ok(id) = SnapshotId::new(1) else {
        return;
    };
    let inputs = [HistoryFileInput { id, path: &path }];

    let mut wrong_digest = *identity.catalog_digest;
    wrong_digest[0] ^= 0xff;
    let wrong_identity = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &wrong_digest,
    };
    assert!(matches!(
        HistoryIndex::build(&wrong_identity, policy, &inputs),
        Err(HistoryError::Snapshot(SnapshotError::Identity(error))) if !error.catalog_matches
    ));

    let Ok(history) = HistoryIndex::build(&identity, policy, &inputs) else {
        return;
    };
    let Some(selected) = history.snapshots().next() else {
        return;
    };
    let timestamp_ms = selected.created_at_ms();
    let valid_read = history.with_as_of(&identity, timestamp_ms, |_, snapshot| {
        snapshot.finished_at_ms()
    });
    assert!(matches!(valid_read, Ok(Some(observed)) if observed == finished_at_ms));

    let replacement_name = if data.get(1).copied().unwrap_or(0) & 1 == 0 {
        "mutated!"
    } else {
        "changed!"
    };
    let Ok(replacement) = snapshot_file(identity.catalog_digest, finished_at_ms, replacement_name)
    else {
        return;
    };
    assert_eq!(replacement.len(), valid.len());
    if fs::write(&path, replacement).is_err() {
        return;
    }
    let mut consumer_called = false;
    let result = history.with_as_of(&identity, timestamp_ms, |_, _| {
        consumer_called = true;
    });
    assert!(matches!(result, Err(HistoryError::FileDigestMismatch)));
    assert!(!consumer_called);
});

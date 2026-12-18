use inventory_assessment::snapshot::s01::{
    DirectoryError, MAX_SECTION_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome, ReferenceSection,
    ResolutionStatus,
};
use inventory_assessment::snapshot::s06::{self, AuthoritySnapshot, RecordOutcome};
use inventory_assessment::snapshot::s07::FrameValidationError;
use inventory_assessment::snapshot::snap::{SnapshotError, open};
use inventory_assessment::snapshot::{IdentityMismatch, SnapshotIdentity};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, EpochMillis, Kind, Observation, OperationId, Region, ResourceId,
    ResourceKey, ScopeOutcome, ServiceId, TagCoverage, TagSource,
};
use inventory_core::record::{Exclusions, RecordBuilder};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[path = "../test_support/census.rs"]
mod census;

const SECTION_KINDS: [SectionKind; 7] = [
    SectionKind::Identity,
    SectionKind::Sweep,
    SectionKind::History,
    SectionKind::Tags,
    SectionKind::Edges,
    SectionKind::Authority,
    SectionKind::Records,
];

fn fixture_key(id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn sweep_bytes(end: i64) -> TestResult<Vec<u8>> {
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse("123456789012")?],
        regions: vec![Region::parse("us-east-1")?],
        services: vec![ServiceId::parse("ec2")?],
        operations: vec![OperationId::parse("DescribeInstances")?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(end)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse("miss2")?,
    })?;
    let coverage = ScopeCoverage::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        ScopeOutcome::Complete,
    );
    Ok(SweepSnapshot::new(identity, vec![coverage])?.to_bytes()?)
}

fn record_list(record: &[u8]) -> TestResult<Vec<u8>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(1)?.bytes(record)?;
    Ok(encoder.into_writer())
}

fn observation(id: &str) -> TestResult<Observation> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    builder.end()?;
    Ok(Observation::new(
        fixture_key(id)?,
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn typed_payloads(catalog_digest: &[u8; 32], created_at_ms: i64) -> TestResult<Vec<Vec<u8>>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog_digest)?;

    let mut history = Vec::new();
    ObservationHistory::new(
        ResourceIdentity::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-source",
        )?,
        &[0x13; 32],
        0,
        u64::try_from(created_at_ms)?,
        "inventory-api",
    )?
    .encode(&mut history)?;

    let tags = TagHistory::new(
        fixture_key("i-source")?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        created_at_ms,
        Some(created_at_ms),
        vec![TagPair {
            key: "owner",
            value: "inventory",
        }],
    )?
    .to_bytes()?;
    let source = observation("i-source")?;
    let target = observation("i-target")?;
    let entries = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        &entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let reference = Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::CanonicalId,
        &[],
        "i-target",
        &["aws::ec2::instance"],
    )?;
    let edge = ReferenceOutcome::resolved(
        Endpoint::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-source",
        )?,
        "references",
        EdgeSource::ReviewedRule,
        reference,
        Endpoint::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-target",
        )?,
        &["history.content_hash"],
    )?;
    Ok(vec![
        identity,
        sweep_bytes(created_at_ms)?,
        record_list(&history)?,
        record_list(&tags)?,
        ReferenceSection::new(vec![edge])?.encode_to_vec()?,
        census::complete(2, 7).encode()?,
        records,
    ])
}

fn seal_payloads(payloads: Vec<Vec<u8>>) -> TestResult<(Vec<u8>, Vec<Vec<u8>>)> {
    seal_profile(payloads, &SECTION_KINDS, 0x7f, 2)
}

fn seal_profile(
    payloads: Vec<Vec<u8>>,
    kinds: &[SectionKind],
    required: u8,
    records: u32,
) -> TestResult<(Vec<u8>, Vec<Vec<u8>>)> {
    let mut directory_length = 4096_u64;
    for _ in 0..8 {
        let frames = frames_for(&payloads, kinds, records, directory_length)?;
        let file_length = frames
            .last()
            .and_then(|frame| frame.offset.checked_add(frame.length))
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "invalid fixture length"))?;
        let directory = SectionDirectory::build(required, frames, file_length)?;
        let mut file = directory.encode()?;
        let encoded_length = u64::try_from(file.len())?;
        if encoded_length == directory_length {
            for payload in &payloads {
                file.extend_from_slice(payload);
            }
            if u64::try_from(file.len())? != file_length {
                return Err(
                    IoError::new(ErrorKind::InvalidData, "fixture file length changed").into(),
                );
            }
            return Ok((file, payloads));
        }
        directory_length = encoded_length;
    }
    Err(IoError::new(
        ErrorKind::InvalidData,
        "fixture directory length did not converge",
    )
    .into())
}

fn snapshot_fixture(
    catalog_digest: &[u8; 32],
    created_at_ms: i64,
) -> TestResult<(Vec<u8>, Vec<Vec<u8>>)> {
    seal_payloads(typed_payloads(catalog_digest, created_at_ms)?)
}

fn directory_length(file: &[u8]) -> TestResult<usize> {
    let mut decoder = minicbor::Decoder::new(file);
    if decoder.array()? != Some(4) {
        return Err(IoError::new(ErrorKind::InvalidData, "invalid fixture directory").into());
    }
    decoder.u8()?;
    decoder.u8()?;
    let count = usize::from(decoder.u8()?);
    if decoder.array()? != Some(u64::try_from(count)?) {
        return Err(IoError::new(ErrorKind::InvalidData, "invalid fixture frame list").into());
    }
    for _ in 0..count {
        if decoder.array()? != Some(7) {
            return Err(IoError::new(ErrorKind::InvalidData, "invalid fixture frame").into());
        }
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

fn reseal_corrupt_section(file: &[u8], kind: SectionKind) -> TestResult<Vec<u8>> {
    let header_length = directory_length(file)?;
    let file_length = u64::try_from(file.len())?;
    let header = file
        .get(..header_length)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "directory exceeds fixture"))?;
    let directory = SectionDirectory::decode(header, file_length)?;
    let frame = directory
        .frames()
        .iter()
        .find(|frame| frame.kind == kind)
        .copied()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "section is absent"))?;
    let start = usize::try_from(frame.offset)?;
    let end = start
        .checked_add(usize::try_from(frame.length)?)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "section range overflow"))?;
    let mut corrupted = file.to_vec();
    let payload = corrupted
        .get_mut(start..end)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "section exceeds fixture"))?;
    let first = payload
        .first_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "section is empty"))?;
    *first ^= 1;
    let digest = Sha256::digest(payload).into();
    let frames = directory
        .frames()
        .iter()
        .map(|frame| {
            if frame.kind == kind {
                SectionFrame { digest, ..*frame }
            } else {
                *frame
            }
        })
        .collect();
    let resealed =
        SectionDirectory::build(directory.required_bitmap(), frames, file_length)?.encode()?;
    if resealed.len() != header_length {
        return Err(
            IoError::new(ErrorKind::InvalidData, "resealed directory length changed").into(),
        );
    }
    corrupted
        .get_mut(..header_length)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "directory exceeds fixture"))?
        .copy_from_slice(&resealed);
    Ok(corrupted)
}

fn frames_for(
    payloads: &[Vec<u8>],
    kinds: &[SectionKind],
    records: u32,
    mut offset: u64,
) -> TestResult<Vec<SectionFrame>> {
    let mut frames = Vec::with_capacity(kinds.len());
    for (kind, payload) in kinds.iter().zip(payloads) {
        let length = u64::try_from(payload.len())?;
        frames.push(SectionFrame {
            kind: *kind,
            version: 1,
            codec: SectionCodec::Cbor,
            count: if *kind == SectionKind::Records {
                records
            } else {
                1
            },
            offset,
            length,
            digest: Sha256::digest(payload).into(),
        });
        offset = offset
            .checked_add(length)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture offset overflow"))?;
    }
    Ok(frames)
}

#[test]
fn opens_offline_snapshot_and_exposes_every_borrowed_section() -> TestResult {
    let catalog_digest = [0x5a; 32];
    let (file, payloads) = snapshot_fixture(&catalog_digest, 200)?;
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &catalog_digest,
    };

    let temp = tempfile::tempdir()?;
    let path = temp.path().join("inventory.snapshot");
    expected.publish(&path, &file, directory_length(&file)?)?;
    let file = std::fs::read(path)?;
    let snapshot = open(&expected, &file)?;
    let manifest = snapshot.manifest();
    assert_eq!(manifest.major, 1);
    assert_eq!(manifest.identity.partition, Partition::Aws);
    assert_eq!(manifest.identity.catalog_digest, &catalog_digest);
    assert_eq!(manifest.finished_at_ms, 200);
    assert_eq!(manifest.frames.len(), SECTION_KINDS.len());

    for ((kind, payload), frame) in SECTION_KINDS.iter().zip(&payloads).zip(manifest.frames) {
        assert_eq!(frame.kind, *kind);
        let section = snapshot.section(*kind).ok_or("missing required section")?;
        assert_eq!(section.frame, *frame);
        assert_eq!(section.bytes, payload.as_slice());
        let start = usize::try_from(frame.offset)?;
        let end = start
            .checked_add(payload.len())
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "section range overflow"))?;
        let source = file
            .get(start..end)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "section outside source file"))?;
        assert_eq!(section.bytes.as_ptr(), source.as_ptr());
    }
    assert!(snapshot.section(SectionKind::Reserved).is_none());
    assert_eq!(snapshot.identity().catalog_digest, &catalog_digest);
    let bytes = |kind| {
        snapshot
            .section(kind)
            .map(|section| section.bytes)
            .ok_or("missing section")
    };
    let sweep = SweepSnapshot::decode(bytes(SectionKind::Sweep)?)?;
    assert_eq!(
        sweep.identity().finished_at().value(),
        snapshot.finished_at_ms()
    );
    assert_eq!(sweep.identity().completion(), SweepCompletion::Complete);
    let mut history = minicbor::Decoder::new(bytes(SectionKind::History)?);
    assert_eq!(history.array()?, Some(1));
    let observation = ObservationHistory::decode(history.bytes()?)?;
    assert_eq!(observation.identity().id(), "i-source");
    assert_eq!(observation.last_changed(), 200);
    let mut tags = snapshot.tag_histories()?;
    let reopened = tags.next().ok_or("no tag history")??;
    assert_eq!(reopened.resource(), &fixture_key("i-source")?);
    assert_eq!(
        reopened.tags(),
        &[TagPair {
            key: "owner",
            value: "inventory"
        }]
    );
    assert!(tags.next().is_none());
    let references = ReferenceSection::decode(bytes(SectionKind::Edges)?)?;
    let claim = references.entries().first().ok_or("missing reference")?;
    assert_eq!(claim.from().id(), "i-source");
    assert_eq!(claim.target().value(), "i-target");
    assert_eq!(claim.resolution(), ResolutionStatus::UnverifiedClaim);
    let authority = AuthoritySnapshot::decode(bytes(SectionKind::Authority)?)?;
    assert_eq!(authority.resource_count, 2);
    let directory = SectionDirectory::decode(
        file.get(..directory_length(&file)?).ok_or("header")?,
        u64::try_from(file.len())?,
    )?;
    let source = self::observation("i-source")?;
    let target = self::observation("i-target")?;
    let entries = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let verified = ReferenceSection::decode_with_evidence(bytes(SectionKind::Edges)?, &evidence)?;
    assert_eq!(
        verified
            .entries()
            .first()
            .ok_or("missing edge")?
            .resolution(),
        ResolutionStatus::VerifiedResolved
    );
    Ok(())
}

#[test]
fn optional_extensions_survive_publication_but_cannot_be_required() -> TestResult {
    let digest = [0x43; 32];
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &digest,
    };
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("inventory.snapshot");
    for (count, required) in [(6, 0x3f), (7, 0x3f), (7, 0x7f)] {
        let mut kinds = SECTION_KINDS[..count].to_vec();
        let mut payloads = typed_payloads(&digest, 200)?;
        payloads.truncate(count);
        kinds.push(SectionKind::Reserved);
        payloads.push(b"opaque extension".to_vec());
        let (file, payloads) = seal_profile(payloads, &kinds, required, 2)?;
        expected.publish(&path, &file, directory_length(&file)?)?;
        let published = std::fs::read(&path)?;
        let snapshot = open(&expected, &published)?;
        assert_eq!(snapshot.finished_at_ms(), 200);
        assert_eq!(snapshot.section(SectionKind::Records).is_some(), count == 7);
        assert_eq!(
            snapshot
                .section(SectionKind::Reserved)
                .ok_or("missing extension")?
                .bytes,
            b"opaque extension"
        );
        let (unsupported, _) = seal_profile(payloads, &kinds, required | 0x80, 2)?;
        assert!(matches!(
            open(&expected, &unsupported),
            Err(SnapshotError::Incomplete)
        ));
        assert!(matches!(
            expected.publish(&path, &unsupported, directory_length(&unsupported)?),
            Err(inventory_assessment::snapshot::s08::PublishError::Invalid(
                FrameValidationError::RequiredUnknown
            ))
        ));
        assert_eq!(std::fs::read(&path)?, published);
    }
    Ok(())
}

#[test]
fn invalid_records_cannot_replace_a_readable_snapshot() -> TestResult {
    use inventory_assessment::snapshot::s08::{PublishError, publish_snapshot};
    let digest = [0x44; 32];
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &digest,
    };
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("inventory.snapshot");
    let (baseline, _) = snapshot_fixture(&digest, 200)?;
    expected.publish(&path, &baseline, directory_length(&baseline)?)?;
    for required in [0x3f, 0x7f] {
        for count in [0, 1] {
            let mut payloads = typed_payloads(&digest, 300)?;
            if count == 0 {
                *payloads.last_mut().ok_or("missing records")? = vec![0x80];
            }
            let (bad, _) = seal_profile(payloads, &SECTION_KINDS, required, count)?;
            let length = directory_length(&bad)?;
            for result in [
                expected.publish(&path, &bad, length),
                publish_snapshot(&path, &bad, length),
            ] {
                assert!(matches!(
                    result,
                    Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
                ));
            }
            assert!(matches!(
                open(&expected, &bad),
                Err(SnapshotError::Payload(FrameValidationError::InvalidPayload))
            ));
            let unchanged = std::fs::read(&path)?;
            assert_eq!(unchanged, baseline);
            assert_eq!(open(&expected, &unchanged)?.finished_at_ms(), 200);
        }
    }
    Ok(())
}

#[test]
fn catalog_skew_rejects_between_successful_opens_without_stale_success() -> TestResult {
    let catalog_digest = [0x31; 32];
    let skewed_digest = [0x32; 32];
    let (valid_file, valid_payloads) = snapshot_fixture(&catalog_digest, 1_700_000_000_000)?;
    let (skewed_file, _) = snapshot_fixture(&skewed_digest, 1_700_000_000_001)?;
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &catalog_digest,
    };

    let accepted = open(&expected, &valid_file)?;
    assert_eq!(
        accepted
            .section(SectionKind::Records)
            .map(|section| section.bytes),
        valid_payloads.last().map(Vec::as_slice)
    );

    let rejected = open(&expected, &skewed_file);
    assert_eq!(
        rejected.err(),
        Some(SnapshotError::Identity(IdentityMismatch {
            major: 1,
            partition_matches: true,
            catalog_matches: false,
        }))
    );

    let recovered = open(&expected, &valid_file)?;
    assert_eq!(recovered.manifest(), accepted.manifest());
    for kind in SECTION_KINDS {
        assert_eq!(recovered.section(kind), accepted.section(kind));
    }
    Ok(())
}

#[test]
fn resealed_malformed_evidence_is_rejected_without_poisoning_a_valid_reopen() -> TestResult {
    let digest = [0x42; 32];
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &digest,
    };
    let (file, _) = snapshot_fixture(&digest, 300)?;
    let valid = open(&expected, &file)?;
    for kind in SECTION_KINDS {
        let malformed = reseal_corrupt_section(&file, kind)?;
        assert!(
            matches!(open(&expected, &malformed), Err(SnapshotError::Payload(_))),
            "{kind:?}"
        );
        assert_eq!(open(&expected, &file)?.manifest(), valid.manifest());
    }
    let length = directory_length(&file)?;
    let header = file.get(..length).ok_or("missing header")?;
    let size = u64::try_from(file.len())?;
    let directory = SectionDirectory::decode(header, size)?;
    for kind in SECTION_KINDS {
        let mut frames = directory.frames().to_vec();
        let frame = frames
            .iter_mut()
            .find(|f| f.kind == kind)
            .ok_or("missing frame")?;
        frame.count = 0;
        let mut changed = SectionDirectory::build(0x7f, frames, size)?.encode()?;
        changed.extend_from_slice(file.get(length..).ok_or("missing sections")?);
        assert!(
            matches!(open(&expected, &changed), Err(SnapshotError::Payload(_))),
            "{kind:?}"
        );
    }
    let mut trailing = file;
    trailing.push(0);
    assert_eq!(
        open(&expected, &trailing).err(),
        Some(SnapshotError::Payload(FrameValidationError::LengthMismatch))
    );
    Ok(())
}

fn one_frame_directory(length: u64) -> TestResult<Vec<u8>> {
    let mut file = Vec::new();
    minicbor::Encoder::new(&mut file)
        .array(4)?
        .u8(1)?
        .u8(0)?
        .u8(1)?
        .array(1)?
        .array(7)?
        .u8(0)?
        .u8(1)?
        .u8(1)?
        .u32(1)?
        .u64(1024)?
        .u64(length)?
        .bytes(&[0; 32])?;
    Ok(file)
}

#[test]
fn section_length_boundary_is_checked_before_reading_payload() -> TestResult {
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &[0; 32],
    };
    for (length, error) in [
        (
            MAX_SECTION_BYTES - 1,
            SnapshotError::Directory(DirectoryError::OutOfBounds),
        ),
        (
            MAX_SECTION_BYTES,
            SnapshotError::Directory(DirectoryError::OutOfBounds),
        ),
        (MAX_SECTION_BYTES + 1, SnapshotError::SectionSize),
        (u64::MAX, SnapshotError::SectionSize),
    ] {
        assert_eq!(
            open(&expected, &one_frame_directory(length)?).err(),
            Some(error)
        );
    }
    Ok(())
}

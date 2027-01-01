use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceSection, ReferenceTerm, Resolution,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome, ResourceScope, ScopeMember,
    SweepEvidence,
};
use inventory_assessment::snapshot::s07::read_section;
use inventory_assessment::snapshot::s08::{PublishError, publish_snapshot, validate_snapshot};
use inventory_assessment::snapshot::{IdentityMismatch, SnapshotIdentity};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, EpochMillis, Kind, OperationId, Region, Relation, ResourceId,
    ResourceKey, ScopeOutcome, ServiceId, TagCoverage, TagSource,
};
use inventory_fleet_core::Partition;
use minicbor::{Decoder, Encoder};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::io;

#[path = "restart/tags.rs"]
mod tags;

#[path = "restart/sweep.rs"]
mod sweep;

const REQUIRED_BITMAP: u8 = 0b0011_1111;
type TestResult = Result<(), Box<dyn Error>>;

fn resource_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    resource_key_in_region(id, "cn-north-1")
}

fn resource_key_in_region(id: &str, region: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(region)?,
        kind: Kind::parse("aws::s3::bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn payload_list(records: &[impl AsRef<[u8]>; 3]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = Encoder::new(Vec::new());
    encoder.array(3)?;
    for record in records {
        encoder.bytes(record.as_ref())?;
    }
    Ok(encoder.into_writer())
}

fn read_payload_list(input: &[u8]) -> Result<[&[u8]; 3], Box<dyn Error>> {
    let mut decoder = Decoder::new(input);
    if decoder.array()? != Some(3) {
        return Err(io::Error::other("expected three fixture records").into());
    }
    let records = [decoder.bytes()?, decoder.bytes()?, decoder.bytes()?];
    if decoder.position() != input.len() {
        return Err(io::Error::other("trailing fixture record bytes").into());
    }
    Ok(records)
}

fn identity_payload(digest: &[u8; 32]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = Encoder::new(Vec::new());
    encoder.array(3)?.u8(1)?.u8(1)?.bytes(digest)?;
    Ok(encoder.into_writer())
}

fn digest_with_single_bit_difference(digest: &[u8; 32]) -> [u8; 32] {
    let mut different = *digest;
    different[0] ^= 1;
    different
}

fn identity_payload_for_partition(
    digest: &[u8; 32],
    partition: u8,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = Encoder::new(Vec::new());
    encoder.array(3)?.u8(1)?.u8(partition)?.bytes(digest)?;
    Ok(encoder.into_writer())
}

fn observed_identity(input: &[u8]) -> Result<SnapshotIdentity<'_>, Box<dyn Error>> {
    let mut decoder = Decoder::new(input);
    if decoder.array()? != Some(3) || decoder.u8()? != 1 {
        return Err(io::Error::other("invalid fixture identity header").into());
    }
    let partition = match decoder.u8()? {
        0 => Partition::Aws,
        1 => Partition::AwsCn,
        2 => Partition::AwsUsGov,
        _ => return Err(io::Error::other("invalid fixture partition").into()),
    };
    let digest: &[u8; 32] = decoder
        .bytes()?
        .try_into()
        .map_err(|_| io::Error::other("invalid fixture catalog digest"))?;
    if decoder.position() != input.len() {
        return Err(io::Error::other("trailing fixture identity bytes").into());
    }
    Ok(SnapshotIdentity {
        partition,
        catalog_digest: digest,
    })
}

fn sweep_snapshot(observed_at: i64) -> Result<SweepSnapshot, Box<dyn Error>> {
    sweep_snapshot_for_partition(
        observed_at,
        Partition::AwsCn,
        "cn-north-1",
        "cn-northwest-1",
    )
}

fn sweep_snapshot_for_partition(
    observed_at: i64,
    partition: Partition,
    first_region: &str,
    second_region: &str,
) -> Result<SweepSnapshot, Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let parsed_first_region = Region::parse(first_region)?;
    let parsed_second_region = Region::parse(second_region)?;
    let service = ServiceId::parse("s3")?;
    let operation = OperationId::parse("ListBuckets")?;
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition,
        accounts: vec![account.clone()],
        regions: vec![parsed_first_region.clone(), parsed_second_region.clone()],
        services: vec![service.clone()],
        operations: vec![operation.clone()],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(100)?,
        finished_at: EpochMillis::new(observed_at)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("sweep-0001")?,
    })?;
    let coverage = vec![
        ScopeCoverage::new(
            account.clone(),
            parsed_first_region,
            service.clone(),
            operation.clone(),
            ScopeOutcome::Complete,
        ),
        ScopeCoverage::new(
            account,
            parsed_second_region,
            service,
            operation,
            ScopeOutcome::Partial,
        ),
    ];
    Ok(SweepSnapshot::new(identity, coverage)?)
}

fn history_payloads(observed_at: i64) -> Result<Vec<u8>, Box<dyn Error>> {
    history_payloads_for_region(observed_at, "cn-north-1")
}

fn history_payloads_for_region(observed_at: i64, region: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let hash_byte = u8::try_from(observed_at.rem_euclid(251))?;
    let hash = [hash_byte; 32];
    let last_changed = u64::try_from(observed_at)?;
    let encode_history = |id| -> Result<Vec<u8>, Box<dyn Error>> {
        let identity = ResourceIdentity::new("123456789012", region, "aws::s3::bucket", id)?;
        let history = ObservationHistory::new(identity, &hash, 100, last_changed, "inventory-api")?;
        let mut encoded = Vec::new();
        history.encode(&mut encoded)?;
        Ok(encoded)
    };
    payload_list(&[
        encode_history("bucket-1")?,
        encode_history("bucket-2")?,
        encode_history("bucket-3")?,
    ])
}

fn tag_payloads(observed_at: i64) -> Result<Vec<u8>, Box<dyn Error>> {
    tag_payloads_for_region(observed_at, "cn-north-1")
}

fn tag_payloads_for_region(observed_at: i64, region: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let tag_value = format!("ops-{observed_at}");
    let stale_tag_value = format!("known-{observed_at}");
    let populated = TagHistory::new(
        resource_key_in_region("bucket-1", region)?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        observed_at,
        Some(observed_at),
        vec![TagPair {
            key: "owner",
            value: &tag_value,
        }],
    )?;
    let observed_empty = TagHistory::new(
        resource_key_in_region("bucket-2", region)?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        observed_at,
        Some(observed_at),
        Vec::new(),
    )?;
    let partial = TagHistory::new(
        resource_key_in_region("bucket-3", region)?,
        TagCoverage::Partial,
        TagSource::Dedicated,
        observed_at,
        Some(100),
        vec![TagPair {
            key: "owner",
            value: &stale_tag_value,
        }],
    )?;
    payload_list(&[
        populated.to_bytes()?,
        observed_empty.to_bytes()?,
        partial.to_bytes()?,
    ])
}

#[path = "restart/authority.rs"]
mod authority;
#[path = "restart/edges.rs"]
mod edges;

use authority::{authority_snapshot, authority_snapshot_for_scopes, verify_authority};
use edges::{edge_payload, edge_payload_for_region, verify_edges};

fn frame(
    kind: SectionKind,
    count: u32,
    offset: u64,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn sealed_snapshot(
    sections: &[(SectionKind, u32, &[u8])],
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let mut offsets = Vec::new();
    offsets.try_reserve_exact(sections.len())?;
    let mut initial_end = 1024_u64;
    for (_, _, bytes) in sections {
        offsets.push(initial_end);
        initial_end = initial_end
            .checked_add(u64::try_from(bytes.len())?)
            .ok_or_else(|| io::Error::other("fixture length overflow"))?;
    }
    for _ in 0..16 {
        let frames = sections
            .iter()
            .zip(&offsets)
            .map(|((kind, count, bytes), offset)| frame(*kind, *count, *offset, bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let file_length = offsets
            .last()
            .zip(sections.last())
            .and_then(|(offset, (_, _, bytes))| {
                offset.checked_add(u64::try_from(bytes.len()).ok()?)
            })
            .ok_or_else(|| io::Error::other("fixture file length overflow"))?;
        let directory = SectionDirectory::build(REQUIRED_BITMAP, frames, file_length)?;
        let encoded_directory = directory.encode()?;
        let mut next_offsets = Vec::new();
        next_offsets.try_reserve_exact(sections.len())?;
        let mut cursor = u64::try_from(encoded_directory.len())?;
        for (_, _, bytes) in sections {
            next_offsets.push(cursor);
            cursor = cursor
                .checked_add(u64::try_from(bytes.len())?)
                .ok_or_else(|| io::Error::other("fixture offset overflow"))?;
        }
        if next_offsets == offsets {
            let directory_length = encoded_directory.len();
            let mut stream = encoded_directory;
            for (_, _, bytes) in sections {
                stream.extend_from_slice(bytes);
            }
            if u64::try_from(stream.len())? != file_length {
                return Err(io::Error::other("fixture stream length mismatch").into());
            }
            return Ok((stream, directory_length));
        }
        offsets = next_offsets;
    }
    Err(io::Error::other("fixture directory offsets did not stabilize").into())
}

pub(super) fn typed_fixture(
    observed_at: i64,
    digest: [u8; 32],
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    fixture_with_edges(observed_at, digest, 2, edge_payload()?)
}

fn fixture_for_partition(
    observed_at: i64,
    digest: [u8; 32],
    partition: Partition,
    first_region: &str,
    second_region: &str,
    first_prefix: &str,
    second_prefix: &str,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let partition_code = match partition {
        Partition::Aws => 0,
        Partition::AwsCn => 1,
        Partition::AwsUsGov => 2,
    };
    let identity = identity_payload_for_partition(&digest, partition_code)?;
    let sweep = sweep_snapshot_for_partition(observed_at, partition, first_region, second_region)?
        .to_bytes()?;
    let history = history_payloads_for_region(observed_at, first_region)?;
    let tags = tag_payloads_for_region(observed_at, first_region)?;
    let edges = edge_payload_for_region(first_region)?;
    let first_scope = format!("{first_region}/ListBuckets");
    let second_scope = format!("{second_region}/ListBuckets");
    let authority = authority_snapshot_for_scopes(
        observed_at,
        first_scope.as_bytes(),
        second_scope.as_bytes(),
        first_prefix,
        second_prefix,
    )?
    .encode()?;
    sealed_snapshot(&[
        (SectionKind::Identity, 1, &identity),
        (SectionKind::Sweep, 2, &sweep),
        (SectionKind::History, 3, &history),
        (SectionKind::Tags, 3, &tags),
        (SectionKind::Edges, 2, &edges),
        (SectionKind::Authority, 2, &authority),
    ])
}

fn fixture_with_authority(
    observed_at: i64,
    digest: [u8; 32],
    authority: Vec<u8>,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let identity = identity_payload(&digest)?;
    let sweep = sweep_snapshot(observed_at)?.to_bytes()?;
    let history = history_payloads(observed_at)?;
    let tags = tag_payloads(observed_at)?;
    let edges = edge_payload()?;
    sealed_snapshot(&[
        (SectionKind::Identity, 1, &identity),
        (SectionKind::Sweep, 2, &sweep),
        (SectionKind::History, 3, &history),
        (SectionKind::Tags, 3, &tags),
        (SectionKind::Edges, 2, &edges),
        (SectionKind::Authority, 2, &authority),
    ])
}

fn fixture_with_edges(
    observed_at: i64,
    digest: [u8; 32],
    count: u32,
    edges: Vec<u8>,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    fixture_with_history_region_and_edges(observed_at, digest, count, edges, "cn-north-1")
}

fn fixture_with_history_region(
    observed_at: i64,
    digest: [u8; 32],
    region: &str,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    fixture_with_history_region_and_edges(observed_at, digest, 2, edge_payload()?, region)
}

fn fixture_with_history_region_and_edges(
    observed_at: i64,
    digest: [u8; 32],
    count: u32,
    edges: Vec<u8>,
    history_region: &str,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let identity = identity_payload(&digest)?;
    let sweep = sweep_snapshot(observed_at)?.to_bytes()?;
    let history = history_payloads_for_region(observed_at, history_region)?;
    let tags = tag_payloads(observed_at)?;
    let authority = authority_snapshot(observed_at)?.encode()?;
    sealed_snapshot(&[
        (SectionKind::Identity, 1, &identity),
        (SectionKind::Sweep, 2, &sweep),
        (SectionKind::History, 3, &history),
        (SectionKind::Tags, 3, &tags),
        (SectionKind::Edges, count, &edges),
        (SectionKind::Authority, 2, &authority),
    ])
}

fn verify_sweep(bytes: &[u8], observed_at: i64) -> TestResult {
    let expected_identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::AwsCn,
        accounts: vec![AccountId::parse("123456789012")?],
        regions: vec![
            Region::parse("cn-north-1")?,
            Region::parse("cn-northwest-1")?,
        ],
        services: vec![ServiceId::parse("s3")?],
        operations: vec![OperationId::parse("ListBuckets")?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(100)?,
        finished_at: EpochMillis::new(observed_at)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("sweep-0001")?,
    })?;
    let decoded = SweepSnapshot::decode_for_identity(bytes, &expected_identity)?;
    assert_eq!(decoded.identity().partition(), Partition::AwsCn);
    assert_eq!(decoded.identity().accounts()[0].as_str(), "123456789012");
    assert_eq!(
        decoded.identity().regions(),
        &[
            Region::parse("cn-north-1")?,
            Region::parse("cn-northwest-1")?
        ]
    );
    assert_eq!(decoded.identity().services()[0].as_str(), "s3");
    assert_eq!(decoded.identity().operations()[0].as_str(), "ListBuckets");
    assert_eq!(decoded.identity().mode(), SweepMode::Full);
    assert_eq!(decoded.identity().started_at().value(), 100);
    assert_eq!(decoded.identity().finished_at().value(), observed_at);
    assert_eq!(decoded.identity().completion(), SweepCompletion::Incomplete);
    assert_eq!(decoded.identity().sweep_id().as_str(), "sweep-0001");
    assert_eq!(decoded.coverage().len(), 2);
    assert_eq!(
        decoded.coverage()[0].region(),
        &Region::parse("cn-north-1")?
    );
    assert_eq!(decoded.coverage()[0].outcome(), ScopeOutcome::Complete);
    assert_eq!(
        decoded.coverage()[1].region(),
        &Region::parse("cn-northwest-1")?
    );
    assert_eq!(decoded.coverage()[1].outcome(), ScopeOutcome::Partial);
    Ok(())
}

fn verify_histories(bytes: &[u8], observed_at: i64) -> TestResult {
    let encoded = read_payload_list(bytes)?;
    let hash_byte = u8::try_from(observed_at.rem_euclid(251))?;
    for (record, expected_id) in encoded.iter().zip(["bucket-1", "bucket-2", "bucket-3"]) {
        let history = ObservationHistory::decode(record)?;
        assert_eq!(history.identity().account(), "123456789012");
        assert_eq!(history.identity().region(), "cn-north-1");
        assert_eq!(history.identity().kind(), "aws::s3::bucket");
        assert_eq!(history.identity().id(), expected_id);
        assert_eq!(history.content_hash(), &[hash_byte; 32]);
        assert_eq!(history.first_seen(), 100);
        assert_eq!(history.last_changed(), u64::try_from(observed_at)?);
        assert_eq!(history.provenance(), "inventory-api");
        assert_eq!(
            resource_key(history.identity().id())?,
            resource_key(expected_id)?
        );
    }
    Ok(())
}

fn verify_tags(bytes: &[u8], observed_at: i64) -> TestResult {
    let encoded = read_payload_list(bytes)?;
    let histories = encoded
        .iter()
        .map(|record| TagHistory::decode(record))
        .collect::<Result<Vec<_>, _>>()?;
    let populated = histories
        .iter()
        .find(|history| history.resource().id.as_str() == "bucket-1")
        .ok_or_else(|| io::Error::other("populated tag history is absent"))?;
    assert_eq!(populated.coverage(), TagCoverage::Complete);
    assert_eq!(populated.source(), TagSource::Dedicated);
    assert_eq!(populated.observed_at_ms(), observed_at);
    assert_eq!(populated.last_complete_at_ms(), Some(observed_at));
    assert_eq!(
        populated.tags(),
        &[TagPair {
            key: "owner",
            value: &format!("ops-{observed_at}"),
        }]
    );
    let populated_observation = populated.observation()?;
    assert_eq!(populated_observation.coverage(), TagCoverage::Complete);
    assert_eq!(populated_observation.source(), TagSource::Dedicated);
    assert_eq!(populated_observation.tags().len(), 1);
    assert_eq!(populated_observation.tags()[0].key(), "owner");
    assert_eq!(
        populated_observation.tags()[0].value(),
        format!("ops-{observed_at}")
    );

    let observed_empty = histories
        .iter()
        .find(|history| history.resource().id.as_str() == "bucket-2")
        .ok_or_else(|| io::Error::other("observed-empty tag history is absent"))?;
    assert_eq!(observed_empty.coverage(), TagCoverage::Complete);
    assert_eq!(observed_empty.last_complete_at_ms(), Some(observed_at));
    assert!(observed_empty.tags().is_empty());
    let empty_observation = observed_empty.observation()?;
    assert_eq!(empty_observation.coverage(), TagCoverage::Complete);
    assert!(empty_observation.tags().is_empty());

    let partial = histories
        .iter()
        .find(|history| history.resource().id.as_str() == "bucket-3")
        .ok_or_else(|| io::Error::other("partial tag history is absent"))?;
    assert_eq!(partial.coverage(), TagCoverage::Partial);
    assert_eq!(partial.source(), TagSource::Dedicated);
    assert_eq!(partial.observed_at_ms(), observed_at);
    assert_eq!(partial.last_complete_at_ms(), Some(100));
    assert_eq!(
        partial.tags(),
        &[TagPair {
            key: "owner",
            value: &format!("known-{observed_at}"),
        }]
    );
    let partial_observation = partial.observation()?;
    assert_eq!(partial_observation.coverage(), TagCoverage::Partial);
    assert_eq!(partial_observation.tags().len(), 1);
    assert_eq!(partial_observation.tags()[0].key(), "owner");
    assert_eq!(
        partial_observation.tags()[0].value(),
        format!("known-{observed_at}")
    );

    assert!(
        histories
            .iter()
            .all(|history| history.resource().id.as_str() != "bucket-4")
    );
    Ok(())
}

fn verify_typed_sections(stream: &[u8], directory_length: usize, observed_at: i64) -> TestResult {
    let stream_length = u64::try_from(stream.len())?;
    let encoded_directory = stream
        .get(..directory_length)
        .ok_or_else(|| io::Error::other("snapshot directory exceeds stream"))?;
    let directory = SectionDirectory::decode(encoded_directory, stream_length)?;
    assert_eq!(directory.required_bitmap(), REQUIRED_BITMAP);
    assert_eq!(directory.frames().len(), 6);

    verify_sweep(
        read_section(stream, directory_length, SectionKind::Sweep)?.bytes,
        observed_at,
    )?;
    verify_histories(
        read_section(stream, directory_length, SectionKind::History)?.bytes,
        observed_at,
    )?;
    verify_tags(
        read_section(stream, directory_length, SectionKind::Tags)?.bytes,
        observed_at,
    )?;
    verify_edges(read_section(stream, directory_length, SectionKind::Edges)?.bytes)?;
    verify_authority(
        read_section(stream, directory_length, SectionKind::Authority)?.bytes,
        observed_at,
    )?;
    Ok(())
}

pub(super) fn verify_restart(
    stream: &[u8],
    directory_length: usize,
    digest: &[u8; 32],
    observed_at: i64,
) -> TestResult {
    let identity_bytes = read_section(stream, directory_length, SectionKind::Identity)?.bytes;
    let observed = observed_identity(identity_bytes)?;
    let expected = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: digest,
    };
    let mut payload_opened = false;
    expected.open(1, &observed, || {
        payload_opened = true;
        verify_typed_sections(stream, directory_length, observed_at)
    })??;
    assert!(payload_opened);

    let wrong_partition = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: observed.catalog_digest,
    };
    let mut rejected_payload_opened = false;
    assert_eq!(
        expected.open(1, &wrong_partition, || rejected_payload_opened = true),
        Err(IdentityMismatch {
            major: 1,
            partition_matches: false,
            catalog_matches: true,
        })
    );
    assert!(!rejected_payload_opened);

    let wrong_digest = digest_with_single_bit_difference(digest);
    let wrong_catalog = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &wrong_digest,
    };
    assert_eq!(
        expected.open(1, &wrong_catalog, || rejected_payload_opened = true),
        Err(IdentityMismatch {
            major: 1,
            partition_matches: true,
            catalog_matches: false,
        })
    );
    assert!(!rejected_payload_opened);
    for major in [0, 2, u16::MAX] {
        assert_eq!(
            expected.open(major, &observed, || rejected_payload_opened = true),
            Err(IdentityMismatch {
                major,
                partition_matches: true,
                catalog_matches: true,
            })
        );
        assert!(!rejected_payload_opened);
    }
    Ok(())
}

#[test]
fn sealed_replacement_reopens_with_typed_inventory_parity_and_identity() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let baseline_digest = [0x31; 32];
    let expected = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &baseline_digest,
    };
    let (baseline, baseline_directory_length) = typed_fixture(200, baseline_digest)?;
    let wrong_digest = digest_with_single_bit_difference(&baseline_digest);
    let (wrong, wrong_length) = typed_fixture(300, wrong_digest)?;
    let (replacement, replacement_directory_length) = typed_fixture(300, baseline_digest)?;

    publish_snapshot(&destination, &baseline, baseline_directory_length)?;
    verify_restart(
        &fs::read(&destination)?,
        baseline_directory_length,
        &baseline_digest,
        200,
    )?;
    assert!(matches!(
        expected.publish(&destination, &wrong, wrong_length),
        Err(PublishError::Invalid(
            super::FrameValidationError::InvalidPayload
        ))
    ));
    assert_eq!(fs::read(&destination)?, baseline);
    expected.publish(&destination, &replacement, replacement_directory_length)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, replacement);
    let offline = inventory_assessment::snapshot::snap::open(&expected, &reopened)?;
    assert_eq!(offline.finished_at_ms(), 300);
    assert!(offline.section(SectionKind::Records).is_none());
    let tags = offline.tag_histories()?.collect::<Result<Vec<_>, _>>()?;
    let [populated, empty, partial] = tags.as_slice() else {
        return Err("offline reader did not preserve the three tag histories".into());
    };
    assert_eq!(
        populated.tags(),
        &[TagPair {
            key: "owner",
            value: "ops-300"
        }]
    );
    assert!(empty.tags().is_empty());
    assert_eq!(empty.coverage(), TagCoverage::Complete);
    assert_eq!(partial.coverage(), TagCoverage::Partial);
    assert_eq!(partial.last_complete_at_ms(), Some(100));
    verify_restart(
        &reopened,
        replacement_directory_length,
        &baseline_digest,
        300,
    )
}

#[test]
fn all_ff_catalog_digest_mismatch_is_rejected_and_valid_generation_recovers() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0xff; 32];
    let mismatched_digest = digest_with_single_bit_difference(&digest);
    let expected = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &digest,
    };
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    let (mismatched, mismatched_length) = typed_fixture(250, mismatched_digest)?;
    let (replacement, replacement_length) = typed_fixture(300, digest)?;

    expected.publish(&destination, &baseline, baseline_length)?;
    verify_restart(&fs::read(&destination)?, baseline_length, &digest, 200)?;

    let identity_bytes = read_section(&mismatched, mismatched_length, SectionKind::Identity)?.bytes;
    let observed = observed_identity(identity_bytes)?;
    let mut payload_opened = false;
    assert_eq!(
        expected.open(1, &observed, || payload_opened = true),
        Err(IdentityMismatch {
            major: 1,
            partition_matches: true,
            catalog_matches: false,
        })
    );
    assert!(!payload_opened);
    assert!(matches!(
        expected.publish(&destination, &mismatched, mismatched_length),
        Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
    ));
    assert_eq!(fs::read(&destination)?, baseline);
    verify_restart(&fs::read(&destination)?, baseline_length, &digest, 200)?;

    expected.publish(&destination, &replacement, replacement_length)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, replacement);
    verify_restart(&reopened, replacement_length, &digest, 300)
}

#[test]
fn resealed_broken_endpoint_or_false_count_cannot_replace_repeated_success() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x31; 32];
    let (baseline, length) = typed_fixture(200, digest)?;
    for _ in 0..2 {
        publish_snapshot(&destination, &baseline, length)?;
        verify_restart(&fs::read(&destination)?, length, &digest, 200)?;
    }
    let mut broken = edge_payload()?;
    let target = broken
        .windows(8)
        .position(|candidate| candidate == b"bucket-2")
        .ok_or("missing canonical target")?;
    *broken.get_mut(target).ok_or("short target")? = b'x';
    for (count, payload, expected) in [
        (2, broken, FrameValidationError::InvalidReferences),
        (1, edge_payload()?, FrameValidationError::InvalidCount),
    ] {
        let (stream, header) = fixture_with_edges(300, [0x77; 32], count, payload)?;
        assert!(read_section(&stream, header, SectionKind::Edges).is_ok());
        assert!(
            matches!(publish_snapshot(&destination, &stream, header), Err(PublishError::Invalid(error)) if error == expected)
        );
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, baseline);
        verify_restart(&reopened, length, &digest, 200)?;
    }
    Ok(())
}

#[test]
fn cross_partition_edge_cannot_replace_published_snapshot_and_valid_recovery_opens() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x35; 32];
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    let (cross_partition, cross_partition_length) =
        fixture_with_edges(250, [0x81; 32], 2, edge_payload_for_region("us-east-1")?)?;
    let (replacement, replacement_length) = typed_fixture(300, digest)?;

    publish_snapshot(&destination, &baseline, baseline_length)?;
    verify_restart(&fs::read(&destination)?, baseline_length, &digest, 200)?;

    let edge_frame = read_section(&cross_partition, cross_partition_length, SectionKind::Edges)?;
    let edges = ReferenceSection::decode(edge_frame.bytes)?;
    let edge = edges
        .entries()
        .first()
        .ok_or_else(|| io::Error::other("cross-partition edge is absent"))?;
    assert_eq!(edge.from().region(), "us-east-1");
    assert_eq!(edge.target().region(), "us-east-1");
    let Resolution::Resolved(endpoint) = edge.claimed_resolution() else {
        return Err("cross-partition edge is not resolved".into());
    };
    assert_eq!(endpoint.region(), "us-east-1");

    assert!(matches!(
        publish_snapshot(&destination, &cross_partition, cross_partition_length),
        Err(PublishError::Invalid(
            FrameValidationError::InvalidReferences
        ))
    ));
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    verify_restart(&reopened, baseline_length, &digest, 200)?;

    publish_snapshot(&destination, &replacement, replacement_length)?;
    let resolved_reopened = fs::read(&destination)?;
    assert_eq!(resolved_reopened, replacement);
    verify_restart(&resolved_reopened, replacement_length, &digest, 300)
}

#[test]
fn typed_partition_mismatch_cannot_replace_published_snapshot() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x35; 32];
    let expected = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &digest,
    };
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    let (mismatched, mismatched_length) = fixture_for_partition(
        250,
        digest,
        Partition::Aws,
        "us-east-1",
        "us-west-2",
        "arn:aws:s3:::bucket/",
        "arn:aws:s3:::bucket/child/",
    )?;
    let identity_bytes = read_section(&mismatched, mismatched_length, SectionKind::Identity)?.bytes;
    let observed = observed_identity(identity_bytes)?;
    assert_eq!(observed.partition, Partition::Aws);
    assert_eq!(observed.catalog_digest, &digest);

    let internally_consistent = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &digest,
    };
    let candidate_destination = directory.path().join("aws.snapshot");
    internally_consistent.publish(&candidate_destination, &mismatched, mismatched_length)?;
    assert_eq!(fs::read(&candidate_destination)?, mismatched);

    expected.publish(&destination, &baseline, baseline_length)?;
    let opened = fs::read(&destination)?;
    assert_eq!(opened, baseline);
    verify_restart(&opened, baseline_length, &digest, 200)?;

    assert!(matches!(
        expected.publish(&destination, &mismatched, mismatched_length),
        Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
    ));
    for replacement in [
        publish_snapshot(&destination, &mismatched, mismatched_length),
        internally_consistent.publish(&destination, &mismatched, mismatched_length),
    ] {
        assert!(matches!(replacement,
            Err(PublishError::BeforeRename(error)) if error.kind() == std::io::ErrorKind::InvalidData
        ));
        assert_eq!(fs::read(&destination)?, baseline);
    }
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    verify_restart(&reopened, baseline_length, &digest, 200)?;

    let (replacement, replacement_length) = typed_fixture(300, digest)?;
    expected.publish(&destination, &replacement, replacement_length)?;
    let resolved_reopened = fs::read(&destination)?;
    assert_eq!(resolved_reopened, replacement);
    verify_restart(&resolved_reopened, replacement_length, &digest, 300)
}

#[test]
fn resealed_malformed_authority_cannot_replace_reopened_typed_baseline() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x35; 32];
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    let (invalid_cbor, invalid_cbor_length) = fixture_with_authority(300, [0x81; 32], vec![0xf6])?;
    let mut trailing_authority = authority_snapshot(300)?.encode()?;
    trailing_authority.push(0);
    let (trailing, trailing_length) = fixture_with_authority(300, [0x81; 32], trailing_authority)?;

    publish_snapshot(&destination, &baseline, baseline_length)?;
    let reopened = fs::read(&destination)?;
    verify_restart(&reopened, super::directory_length(&reopened)?, &digest, 200)?;

    for (malformed, malformed_length) in [
        (invalid_cbor, invalid_cbor_length),
        (trailing, trailing_length),
    ] {
        assert!(matches!(
            publish_snapshot(&destination, &malformed, malformed_length),
            Err(PublishError::Invalid(
                inventory_assessment::snapshot::s07::FrameValidationError::InvalidPayload
            ))
        ));
        let resolved_reopened = fs::read(&destination)?;
        assert_eq!(resolved_reopened, baseline);
        verify_restart(
            &resolved_reopened,
            super::directory_length(&resolved_reopened)?,
            &digest,
            200,
        )?;
    }
    Ok(())
}

#[test]
fn resealed_malformed_authority_baseline_is_rejected_until_removed() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x35; 32];
    let (malformed_baseline, _) = fixture_with_authority(200, digest, vec![0xf6])?;
    let (replacement, replacement_length) = typed_fixture(300, digest)?;
    fs::write(&destination, &malformed_baseline)?;

    assert!(matches!(
        publish_snapshot(&destination, &replacement, replacement_length),
        Err(PublishError::BeforeRename(error))
            if error.kind() == io::ErrorKind::InvalidData
    ));
    assert_eq!(fs::read(&destination)?, malformed_baseline);

    fs::remove_file(&destination)?;
    publish_snapshot(&destination, &replacement, replacement_length)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, replacement);
    verify_restart(&reopened, replacement_length, &digest, 300)
}

#[test]
fn us_east_history_cannot_replace_aws_china_snapshot_and_valid_recovery_opens() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x35; 32];
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    let (wrong_region, wrong_region_length) =
        fixture_with_history_region(250, [0x81; 32], "us-east-1")?;
    let (replacement, replacement_length) = typed_fixture(300, digest)?;

    publish_snapshot(&destination, &baseline, baseline_length)?;
    verify_restart(&fs::read(&destination)?, baseline_length, &digest, 200)?;
    assert!(matches!(
        publish_snapshot(&destination, &wrong_region, wrong_region_length),
        Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
    ));
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    verify_restart(&reopened, baseline_length, &digest, 200)?;

    publish_snapshot(&destination, &replacement, replacement_length)?;
    let resolved_reopened = fs::read(&destination)?;
    assert_eq!(resolved_reopened, replacement);
    verify_restart(&resolved_reopened, replacement_length, &digest, 300)
}

#[test]
fn header_only_replacement_is_rejected_without_changing_typed_baseline() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x63; 32];
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    publish_snapshot(&destination, &baseline, baseline_length)?;
    let reopened = fs::read(&destination)?;
    verify_restart(&reopened, baseline_length, &digest, 200)?;

    let header_only = [0x84, 0x01, 0x00, 0x00, 0x80];
    assert_eq!(
        read_section(&header_only, header_only.len(), SectionKind::Identity),
        Err(FrameValidationError::MissingRequired)
    );
    assert!(matches!(
        publish_snapshot(&destination, &header_only, header_only.len()),
        Err(PublishError::Invalid(FrameValidationError::MissingRequired))
    ));
    let resolved_reopened = fs::read(&destination)?;
    assert_eq!(resolved_reopened, baseline);
    verify_restart(&resolved_reopened, baseline_length, &digest, 200)
}

#[test]
fn invalid_replacement_after_success_preserves_typed_baseline() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let baseline_digest = [0x4a; 32];
    let replacement_digest = [0x91; 32];
    let (baseline, baseline_directory_length) = typed_fixture(200, baseline_digest)?;
    let (mut corrupt_replacement, replacement_directory_length) =
        typed_fixture(300, replacement_digest)?;
    publish_snapshot(&destination, &baseline, baseline_directory_length)?;
    verify_restart(
        &fs::read(&destination)?,
        baseline_directory_length,
        &baseline_digest,
        200,
    )?;

    let last_byte = corrupt_replacement
        .last_mut()
        .ok_or_else(|| io::Error::other("replacement fixture is empty"))?;
    *last_byte ^= 1;
    assert!(matches!(
        publish_snapshot(
            &destination,
            &corrupt_replacement,
            replacement_directory_length,
        ),
        Err(PublishError::Invalid(
            inventory_assessment::snapshot::s07::FrameValidationError::DigestMismatch
        ))
    ));
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    verify_restart(&reopened, baseline_directory_length, &baseline_digest, 200)
}

#[test]
fn resealed_unsorted_or_duplicate_sweep_data_cannot_replace_baseline() -> TestResult {
    use inventory_assessment::snapshot::s07::FrameValidationError;

    let digest = [0x64; 32];
    let (baseline, baseline_length) = typed_fixture(200, digest)?;
    let (valid, valid_length) = fixture_for_partition(
        300,
        digest,
        Partition::Aws,
        "us-east-1",
        "us-west-2",
        "arn:aws:s3:::bucket/",
        "arn:aws:s3:::bucket/child/",
    )?;
    let identity = read_section(&valid, valid_length, SectionKind::Identity)?;
    let history = read_section(&valid, valid_length, SectionKind::History)?;
    let tags = read_section(&valid, valid_length, SectionKind::Tags)?;
    let edges = read_section(&valid, valid_length, SectionKind::Edges)?;
    let authority = read_section(&valid, valid_length, SectionKind::Authority)?;
    assert!(validate_snapshot(&valid, valid_length).is_ok());
    let valid_sweep = read_section(&valid, valid_length, SectionKind::Sweep)?.bytes;
    let mut decoder = Decoder::new(valid_sweep);
    assert_eq!(decoder.array()?, Some(12));
    assert_eq!(decoder.u32()?, 1);
    assert_eq!(decoder.u8()?, 0);
    assert_eq!(decoder.array()?, Some(1));
    assert_eq!(decoder.str()?, "123456789012");
    assert_eq!(decoder.array()?, Some(2));
    let axis_first_start = decoder.position();
    assert_eq!(decoder.str()?, "us-east-1");
    let axis_first = (axis_first_start, decoder.position());
    let axis_second_start = decoder.position();
    assert_eq!(decoder.str()?, "us-west-2");
    let axis_second = (axis_second_start, decoder.position());
    assert_eq!(decoder.array()?, Some(1));
    assert_eq!(decoder.str()?, "s3");
    assert_eq!(decoder.array()?, Some(1));
    assert_eq!(decoder.str()?, "ListBuckets");
    assert_eq!(decoder.u8()?, 0);
    assert_eq!(decoder.i64()?, 100);
    assert_eq!(decoder.i64()?, 300);
    assert_eq!(decoder.u8()?, 1);
    assert_eq!(decoder.str()?, "sweep-0001");
    assert_eq!(decoder.array()?, Some(2));
    let mut coverage_offsets = [(0, 0); 2];
    for (offset, region) in coverage_offsets.iter_mut().zip(["us-east-1", "us-west-2"]) {
        assert_eq!(decoder.array()?, Some(5));
        assert_eq!(decoder.str()?, "123456789012");
        let start = decoder.position();
        assert_eq!(decoder.str()?, region);
        *offset = (start, decoder.position());
        assert_eq!(decoder.str()?, "s3");
        assert_eq!(decoder.str()?, "ListBuckets");
        let _ = decoder.u8()?;
    }

    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    publish_snapshot(&destination, &baseline, baseline_length)?;
    verify_restart(&fs::read(&destination)?, baseline_length, &digest, 200)?;

    for (coverage, duplicate) in [(false, false), (false, true), (true, false), (true, true)] {
        let (first, second) = if coverage {
            (coverage_offsets[0], coverage_offsets[1])
        } else {
            (axis_first, axis_second)
        };
        assert_eq!(first.1 - first.0, second.1 - second.0);
        let mut sweep = valid_sweep.to_vec();
        if duplicate {
            sweep.copy_within(first.0..first.1, second.0);
        } else {
            for index in 0..first.1 - first.0 {
                sweep.swap(first.0 + index, second.0 + index);
            }
        }
        let (candidate, candidate_length) = sealed_snapshot(&[
            (SectionKind::Identity, identity.frame.count, identity.bytes),
            (SectionKind::Sweep, 2, &sweep),
            (SectionKind::History, history.frame.count, history.bytes),
            (SectionKind::Tags, tags.frame.count, tags.bytes),
            (SectionKind::Edges, edges.frame.count, edges.bytes),
            (
                SectionKind::Authority,
                authority.frame.count,
                authority.bytes,
            ),
        ])?;
        assert!(read_section(&candidate, candidate_length, SectionKind::Sweep).is_ok());
        assert_eq!(
            validate_snapshot(&candidate, candidate_length),
            Err(FrameValidationError::InvalidPayload)
        );
        assert!(matches!(
            publish_snapshot(&destination, &candidate, candidate_length),
            Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
        ));
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, baseline);
        verify_restart(&reopened, baseline_length, &digest, 200)?;
    }

    let (recovery, recovery_length) = typed_fixture(400, digest)?;
    publish_snapshot(&destination, &recovery, recovery_length)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, recovery);
    verify_restart(&reopened, recovery_length, &digest, 400)
}

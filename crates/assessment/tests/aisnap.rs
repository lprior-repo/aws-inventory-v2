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

use inventory_assessment::ownership::app::{
    ApplicationId, ApplicationMatch, ApplicationMembershipEvidence, ApplicationMembershipInput,
    CatalogCoverage, CatalogEntry, EvidenceCoverage, ServiceCatalogId, ServiceCatalogRef,
    ServiceId, SourceRef,
};
use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::snapshot::s01::{
    DirectoryError, MAX_SECTION_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, ReferenceSection, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::{self, AuthoritySnapshot, RecordOutcome};
use inventory_assessment::snapshot::s07::FrameValidationError;
use inventory_assessment::snapshot::snap::{SnapshotError, open};
use inventory_assessment::snapshot::{IdentityMismatch, SnapshotIdentity};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    AccountId, EdgeSource, EpochMillis, Kind, Observation, OperationId, Region, ResourceId,
    ResourceKey, ScopeOutcome, ServiceId as InventoryServiceId, TagCoverage, TagSource,
};
use inventory_core::record::{Exclusions, RecordBuilder};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[path = "aisnap/scoped_membership.rs"]
pub(crate) mod scoped_membership;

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

pub(crate) fn fixture_key(id: &str) -> TestResult<ResourceKey> {
    fixture_key_in_region(id, "us-east-1")
}

fn fixture_key_in_region(id: &str, region: &str) -> TestResult<ResourceKey> {
    inventory_fixture_key_in_region(id, region, "aws::ec2::instance")
}

fn catalog_fixture_key_in_region(id: &str, region: &str) -> TestResult<ResourceKey> {
    inventory_fixture_key_in_region(id, region, "AWS::EC2::Instance")
}

fn inventory_fixture_key_in_region(id: &str, region: &str, kind: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn sweep_bytes_with_completion(end: i64, completion: SweepCompletion) -> TestResult<Vec<u8>> {
    scoped_membership::scoped_sweep_bytes(
        end,
        completion,
        SweepMode::Full,
        "DescribeInstances",
        ScopeOutcome::Complete,
    )
}

fn record_list(record: &[u8]) -> TestResult<Vec<u8>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(1)?.bytes(record)?;
    Ok(encoder.into_writer())
}

pub(crate) fn observation(id: &str) -> TestResult<Observation> {
    observation_in_region(id, "us-east-1")
}

fn observation_in_region(id: &str, region: &str) -> TestResult<Observation> {
    observation_for_key(fixture_key_in_region(id, region)?)
}

fn catalog_observation_in_region(id: &str, region: &str) -> TestResult<Observation> {
    observation_for_key(catalog_fixture_key_in_region(id, region)?)
}

fn observation_for_key(key: ResourceKey) -> TestResult<Observation> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    builder.end()?;
    Ok(Observation::new(
        key,
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn typed_payloads(catalog_digest: &[u8; 32], created_at_ms: i64) -> TestResult<Vec<Vec<u8>>> {
    typed_payloads_with_inventory_state(
        catalog_digest,
        created_at_ms,
        SweepCompletion::Complete,
        None,
    )
}

fn typed_payloads_for_regions(
    catalog_digest: &[u8; 32],
    created_at_ms: i64,
    catalog: &RuntimeCatalog<'_>,
    regions: &[&str; 2],
) -> TestResult<Vec<Vec<u8>>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog_digest)?;
    let source_region = regions[0];
    let target_region = regions[1];
    let history = record_list(&catalog_history_payload_for_region(
        created_at_ms,
        source_region,
    )?)?;
    let tags = TagHistory::new(
        catalog_fixture_key_in_region("i-source", source_region)?,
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
    let (authority, records) = census_payloads_for_regions(None, regions, "AWS::EC2::Instance")?;
    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let scope_regions = [Region::parse(source_region)?, Region::parse(target_region)?];
    Ok(vec![
        identity,
        scoped_membership::catalog_scope_sweep_bytes_for_regions(
            created_at_ms,
            catalog,
            &Kind::parse("AWS::EC2::Instance")?,
            &scope_regions,
        )?,
        history,
        record_list(&tags)?,
        edges,
        authority,
        records,
    ])
}

fn catalog_typed_payloads(
    catalog: &RuntimeCatalog<'_>,
    created_at_ms: i64,
    completion: SweepCompletion,
    retired_resource: Option<usize>,
) -> TestResult<Vec<Vec<u8>>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog.source_digest())?;
    let history = record_list(&catalog_history_payload_for_region(
        created_at_ms,
        "us-east-1",
    )?)?;
    let tags = TagHistory::new(
        catalog_fixture_key_in_region("i-source", "us-east-1")?,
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
    let (authority, records) = census_payloads_for_regions(
        retired_resource,
        &["us-east-1", "us-east-1"],
        "AWS::EC2::Instance",
    )?;
    Ok(vec![
        identity,
        scoped_membership::catalog_scope_sweep_bytes_with_completion(
            created_at_ms,
            completion,
            catalog,
            &Kind::parse("AWS::EC2::Instance")?,
            &[Region::parse("us-east-1")?],
        )?,
        history,
        record_list(&tags)?,
        ReferenceSection::new(Vec::new())?.encode_to_vec()?,
        authority,
        records,
    ])
}

fn typed_payloads_with_inventory_state(
    catalog_digest: &[u8; 32],
    created_at_ms: i64,
    completion: SweepCompletion,
    retired_resource: Option<usize>,
) -> TestResult<Vec<Vec<u8>>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog_digest)?;

    let history = history_payload(created_at_ms)?;
    let tags = tag_payload(created_at_ms)?;
    let (authority, records) = census_payloads(retired_resource)?;
    Ok(vec![
        identity,
        sweep_bytes_with_completion(created_at_ms, completion)?,
        record_list(&history)?,
        record_list(&tags)?,
        edge_payload()?,
        authority,
        records,
    ])
}

fn history_payload(created_at_ms: i64) -> TestResult<Vec<u8>> {
    history_payload_for_region(created_at_ms, "us-east-1")
}

fn history_payload_for_region(created_at_ms: i64, region: &str) -> TestResult<Vec<u8>> {
    history_payload_for_kind(created_at_ms, region, "aws::ec2::instance")
}

fn catalog_history_payload_for_region(created_at_ms: i64, region: &str) -> TestResult<Vec<u8>> {
    history_payload_for_kind(created_at_ms, region, "AWS::EC2::Instance")
}

fn history_payload_for_kind(created_at_ms: i64, region: &str, kind: &str) -> TestResult<Vec<u8>> {
    let mut history = Vec::new();
    ObservationHistory::new(
        ResourceIdentity::new("123456789012", region, kind, "i-source")?,
        &[0x13; 32],
        0,
        u64::try_from(created_at_ms)?,
        "inventory-api",
    )?
    .encode(&mut history)?;
    Ok(history)
}

fn tag_payload(created_at_ms: i64) -> TestResult<Vec<u8>> {
    Ok(TagHistory::new(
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
    .to_bytes()?)
}

fn census_payloads(retired_resource: Option<usize>) -> TestResult<(Vec<u8>, Vec<u8>)> {
    census_payloads_for_regions(
        retired_resource,
        &["us-east-1", "us-east-1"],
        "aws::ec2::instance",
    )
}

fn append_scope_component(encoded: &mut Vec<u8>, value: &str) -> TestResult {
    let length = u32::try_from(value.len())?;
    encoded.extend_from_slice(&length.to_be_bytes());
    encoded.extend_from_slice(value.as_bytes());
    Ok(())
}

fn encode_scope_key(region: &str) -> TestResult<Vec<u8>> {
    let mut scope_key = Vec::new();
    append_scope_component(&mut scope_key, "123456789012")?;
    append_scope_component(&mut scope_key, region)?;
    append_scope_component(&mut scope_key, "ec2")?;
    append_scope_component(&mut scope_key, "DescribeInstances")?;
    scope_key.push(0);
    Ok(scope_key)
}

fn complete_region_census<'a>(scope_keys: &'a [Vec<u8>]) -> TestResult<AuthoritySnapshot<'a>> {
    let complete = census::complete(2, 7);
    let sweeps = complete
        .scopes
        .first()
        .ok_or("missing complete source census scope")?
        .sweeps
        .clone();
    let scopes = scope_keys
        .iter()
        .map(|key| s06::AuthorityScope {
            key,
            sweeps: sweeps.clone(),
            members: Vec::new(),
            retired_members: Vec::new(),
        })
        .collect();
    let mut retirement_members = complete.retirement_members;
    for (ordinal, member) in retirement_members.iter_mut().enumerate() {
        let scope = if scope_keys.len() == 1 { 0 } else { ordinal };
        member.scope = u32::try_from(scope)?;
    }
    Ok(AuthoritySnapshot {
        resource_count: complete.resource_count,
        scopes,
        parent_links: complete.parent_links,
        retirement_members,
    })
}

fn census_payloads_for_regions(
    retired_resource: Option<usize>,
    regions: &[&str; 2],
    kind: &str,
) -> TestResult<(Vec<u8>, Vec<u8>)> {
    let source_region = regions[0];
    let target_region = regions[1];
    let source = observation_for_key(inventory_fixture_key_in_region(
        "i-source",
        source_region,
        kind,
    )?)?;
    let target = observation_for_key(inventory_fixture_key_in_region(
        "i-target",
        target_region,
        kind,
    )?)?;
    let entries = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let scope_keys = [
        encode_scope_key(source_region)?,
        encode_scope_key(target_region)?,
    ];
    if source_region != target_region && source_region >= target_region {
        return Err("two-region census requires canonical region order".into());
    }
    let scope_count = if source_region == target_region { 1 } else { 2 };
    let mut authority = complete_region_census(&scope_keys[..scope_count])?;
    if let Some(resource) = retired_resource {
        let member = authority
            .retirement_members
            .get_mut(resource)
            .ok_or_else(|| {
                IoError::new(ErrorKind::InvalidInput, "retired fixture member is absent")
            })?;
        member.evidence.observed_sweep = "seen";
        member.evidence.completed_sweeps = vec!["miss1", "miss2"];
        member.evidence.missing_complete = 2;
    }
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        &entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    Ok((authority.encode()?, records))
}

fn validate_cross_region_payload_stages(
    identity: &SnapshotIdentity<'_>,
    file: &[u8],
    evidence: &[EndpointEvidence<'_>; 2],
    resources: &[ResourceKey; 2],
    regions: &[&str; 2],
) -> TestResult {
    let snapshot = inventory_assessment::snapshot::snap::open(identity, file)
        .map_err(|error| format!("validating cross-region snapshot frames: {error:?}"))?;
    let authority_bytes = snapshot
        .section(SectionKind::Authority)
        .ok_or("cross-region snapshot is missing authority section")?
        .bytes;
    let authority = AuthoritySnapshot::decode(authority_bytes)
        .map_err(|error| format!("decoding cross-region authority census: {error:?}"))?;
    let expected_scope_keys = [encode_scope_key(regions[0])?, encode_scope_key(regions[1])?];
    for ordinal in 0..2 {
        let row = authority
            .retirement_members
            .get(ordinal)
            .ok_or("cross-region authority census is missing a resource row")?;
        assert_eq!(row.resource, u32::try_from(ordinal)?);
        assert_eq!(row.scope, u32::try_from(ordinal)?);
        let scope = authority
            .scopes
            .get(ordinal)
            .ok_or("cross-region authority census is missing a regional source")?;
        assert_eq!(scope.key, expected_scope_keys[ordinal]);
    }
    let sources = authority
        .retirement_members
        .iter()
        .map(|row| {
            let scope = usize::try_from(row.scope)?;
            Ok((
                row.resource,
                authority
                    .scopes
                    .get(scope)
                    .ok_or("invalid regional source")?
                    .key,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    authority
        .validate_native(resources, &sources)
        .map_err(|error| format!("validating cross-region native census: {error:?}"))?;
    let directory = SectionDirectory::decode(
        file.get(..directory_length(file)?)
            .ok_or("cross-region directory prefix exceeds file")?,
        u64::try_from(file.len())?,
    )
    .map_err(|error| format!("parsing cross-region section directory: {error:?}"))?;
    EndpointEvidenceSet::new(evidence, &directory, file)
        .map_err(|error| format!("validating cross-region record census: {error:?}"))?;
    let sweep_bytes = snapshot
        .section(SectionKind::Sweep)
        .ok_or("cross-region snapshot is missing sweep section")?
        .bytes;
    let sweep = SweepSnapshot::decode(sweep_bytes)
        .map_err(|error| format!("decoding cross-region complete sweep: {error:?}"))?;
    assert_eq!(sweep.completion(), SweepCompletion::Complete);
    assert_eq!(sweep.identity().mode(), SweepMode::Full);
    for resource in resources {
        assert!(sweep.identity().regions().contains(&resource.region));
    }
    Ok(())
}

fn edge_payload() -> TestResult<Vec<u8>> {
    edge_payload_for_regions(["us-east-1", "us-east-1"])
}

fn edge_payload_for_regions(regions: [&str; 2]) -> TestResult<Vec<u8>> {
    let reference = Reference::new(
        &ReferenceScope::new("123456789012", regions[0], "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        "i-target",
        &["aws::ec2::instance"],
    )?;
    let edge = ReferenceOutcome::resolved(
        Endpoint::new("123456789012", regions[0], "aws::ec2::instance", "i-source")?,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        reference,
        Endpoint::new("123456789012", regions[1], "aws::ec2::instance", "i-target")?,
        &["history.content_hash"],
    )?;
    Ok(ReferenceSection::new(vec![edge])?.encode_to_vec()?)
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

pub(crate) fn snapshot_fixture(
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
        .map(|item_frame| {
            if item_frame.kind == kind {
                SectionFrame {
                    digest,
                    ..*item_frame
                }
            } else {
                *item_frame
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
            count: match kind {
                SectionKind::Records => records,
                SectionKind::Sweep => {
                    u32::try_from(SweepSnapshot::decode(payload)?.coverage().len())?
                }
                SectionKind::Edges => {
                    u32::try_from(ReferenceSection::decode(payload)?.entries().len())?
                }
                SectionKind::Authority => {
                    u32::try_from(AuthoritySnapshot::decode(payload)?.scopes.len())?
                }
                _ => 1,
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
    let resolved_file = std::fs::read(path)?;
    let snapshot = open(&expected, &resolved_file)?;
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
        let source = resolved_file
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
        resolved_file
            .get(..directory_length(&resolved_file)?)
            .ok_or("header")?,
        u64::try_from(resolved_file.len())?,
    )?;
    let source = self::observation("i-source")?;
    let target = self::observation("i-target")?;
    let entries = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &resolved_file)?;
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
        let (file, resolved_payloads) = seal_profile(payloads, &kinds, required, 2)?;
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
        let (unsupported, _) = seal_profile(resolved_payloads, &kinds, required | 0x80, 2)?;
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

fn application_policy() -> Result<OwnershipPolicy, Box<dyn Error>> {
    let configured = [
        ("ExplicitOverride", 0),
        ("Directory", 1),
        ("Iac", 2),
        ("Tags", 3),
        ("Stack", 4),
        ("Application", 5),
        ("DedicatedAccount", 6),
        ("OptInNaming", 7),
    ]
    .into_iter()
    .map(|(strategy, priority)| ConfiguredStrategy {
        strategy: strategy.to_owned(),
        priority,
    })
    .collect::<Vec<_>>();
    Ok(OwnershipPolicy::parse(&configured, "owner")?)
}

fn application_membership_inputs(
    source: ResourceKey,
    target: ResourceKey,
) -> Result<
    (
        ServiceCatalogRef,
        [ApplicationMembershipInput; 2],
        OwnershipPolicy,
    ),
    Box<dyn Error>,
> {
    let catalog_id = ServiceCatalogId::parse("catalog:compute")?;
    let entry = CatalogEntry::new(
        catalog_id.clone(),
        ServiceId::parse("compute")?,
        ApplicationId::parse("app:compute")?,
        None,
        SourceRef::parse("doc://catalog/compute")?,
    );
    let catalog =
        ServiceCatalogRef::new(catalog_id, vec![entry.clone()], CatalogCoverage::Complete)?;
    let make_input = |resource| {
        ApplicationMembershipInput::new(
            resource,
            "compute-service".to_owned(),
            ApplicationMembershipEvidence::new(
                vec![entry.clone()],
                Vec::new(),
                Vec::new(),
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )
    };
    Ok((
        catalog,
        [make_input(source)?, make_input(target)?],
        application_policy()?,
    ))
}

fn assert_inventory_app_grouping_and_recovery(
    inventory: &inventory_assessment::snapshot::s18::CompleteInventory<'_>,
    source_key: &ResourceKey,
    target_key: &ResourceKey,
    catalog: &ServiceCatalogRef,
    accepted_inputs: &[ApplicationMembershipInput; 2],
    policy: &OwnershipPolicy,
) -> TestResult {
    use inventory_assessment::ownership::app::group_applications_with_inventory;

    let accepted =
        group_applications_with_inventory(accepted_inputs, catalog, &[], &[], policy, inventory)?;
    let accepted_group = match accepted.outcome().classify_members(source_key, target_key) {
        ApplicationMatch::ProvenanceBackedGroup(group) => group,
        _ => return Err("complete catalog evidence did not group inventory members".into()),
    };
    assert_eq!(accepted.outcome().groups().len(), 1);
    assert_eq!(accepted_group.application_id().as_str(), "app:compute");
    assert_eq!(accepted_group.service_id().as_str(), "compute");
    assert_eq!(
        accepted_group
            .members()
            .iter()
            .map(|member| member.resource().clone())
            .collect::<Vec<_>>(),
        vec![source_key.clone(), target_key.clone()],
    );
    assert_eq!(
        accepted_group
            .members()
            .iter()
            .map(|member| member.region())
            .collect::<Vec<_>>(),
        vec!["eu-west-1", "us-east-1"],
    );

    let names_only_inputs = [
        ApplicationMembershipInput::new(
            source_key.clone(),
            "compute-api".to_owned(),
            ApplicationMembershipEvidence::new(
                vec![],
                vec![],
                vec![],
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
        ApplicationMembershipInput::new(
            target_key.clone(),
            "compute_api".to_owned(),
            ApplicationMembershipEvidence::new(
                vec![],
                vec![],
                vec![],
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
    ];
    let rejected = group_applications_with_inventory(
        &names_only_inputs,
        catalog,
        &[],
        &[],
        policy,
        inventory,
    )?;
    assert_eq!(rejected.generation(), inventory.generation());
    assert!(rejected.outcome().groups().is_empty());
    assert_eq!(rejected.outcome().unknown().len(), 2);
    assert!(matches!(
        rejected.outcome().classify_members(source_key, target_key),
        ApplicationMatch::SimilarNameOnly
    ));

    let recovered =
        group_applications_with_inventory(accepted_inputs, catalog, &[], &[], policy, inventory)?;
    assert_eq!(recovered.generation(), accepted.generation());
    assert_eq!(recovered, accepted);
    assert_eq!(
        recovered.evaluated_resources(),
        &[source_key.clone(), target_key.clone()]
    );
    let recovered_group = recovered
        .outcome()
        .groups()
        .first()
        .ok_or("recovered cross-region application group is missing")?;
    assert_eq!(recovered_group.application_id().as_str(), "app:compute");
    assert_eq!(recovered_group.service_id().as_str(), "compute");
    assert_eq!(
        recovered_group
            .members()
            .iter()
            .map(|member| member.resource().clone())
            .collect::<Vec<_>>(),
        vec![source_key.clone(), target_key.clone()],
    );
    assert_eq!(
        recovered_group
            .members()
            .iter()
            .map(|member| member.region())
            .collect::<Vec<_>>(),
        vec!["eu-west-1", "us-east-1"],
    );
    Ok(())
}

#[test]
fn application_grouping_rejects_similar_names_then_recovers_through_inventory() -> TestResult {
    use inventory_assessment::snapshot::s18::{CompleteInventory, InventoryMembership};
    use inventory_core::catalog::runtime::RuntimeCatalog;

    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &runtime_catalog);
    let regions = ["eu-west-1", "us-east-1"];
    assert_ne!(regions[0], regions[1]);
    let payloads = typed_payloads_for_regions(
        runtime_catalog.source_digest(),
        200,
        &runtime_catalog,
        &regions,
    )
    .map_err(|error| format!("building cross-region payloads: {error}"))?;
    let (file, _) = seal_payloads(payloads)
        .map_err(|error| format!("sealing cross-region payloads: {error}"))?;
    let source = catalog_observation_in_region("i-source", regions[0])?;
    let target = catalog_observation_in_region("i-target", regions[1])?;
    let evidence = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let source_key = catalog_fixture_key_in_region("i-source", regions[0])?;
    let target_key = catalog_fixture_key_in_region("i-target", regions[1])?;
    validate_cross_region_payload_stages(
        &identity,
        &file,
        &evidence,
        &[source_key.clone(), target_key.clone()],
        &regions,
    )?;
    let inventory = CompleteInventory::open(&identity, &runtime_catalog, &file, &evidence)
        .map_err(|error| format!("opening cross-region inventory: {error:?}"))?;
    assert_eq!(
        inventory.membership(&source_key),
        InventoryMembership::Present
    );
    assert_eq!(
        inventory.membership(&target_key),
        InventoryMembership::Present
    );
    assert_eq!(
        inventory.generation(),
        <[u8; 32]>::from(Sha256::digest(&file))
    );
    let (catalog, accepted_inputs, policy) =
        application_membership_inputs(source_key.clone(), target_key.clone())?;
    let unknown = scoped_membership::catalog_instance_key("i-absent", "210987654321", regions[1])?;
    let (_, unknown_inputs, unknown_policy) =
        application_membership_inputs(unknown.clone(), target_key.clone())?;
    assert!(matches!(
        inventory_assessment::ownership::app::group_applications_with_inventory(
            &unknown_inputs, &catalog, &[], &[], &unknown_policy, &inventory,
        ),
        Err(inventory_assessment::ownership::app::InventoryBoundGroupingError::ResourceMembership {
            resource,
            membership: InventoryMembership::Unobserved,
        }) if resource == unknown
    ));
    assert_inventory_app_grouping_and_recovery(
        &inventory,
        &source_key,
        &target_key,
        &catalog,
        &accepted_inputs,
        &policy,
    )
}

#[test]
fn inventory_bound_grouping_preserves_retired_membership() -> TestResult {
    use inventory_assessment::ownership::app::{
        InventoryBoundGroupingError, group_applications_with_inventory,
    };
    use inventory_assessment::snapshot::s18::{CompleteInventory, InventoryMembership};
    use inventory_core::catalog::runtime::RuntimeCatalog;

    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &runtime_catalog);
    let (file, _) = seal_payloads(catalog_typed_payloads(
        &runtime_catalog,
        201,
        SweepCompletion::Complete,
        Some(0),
    )?)?;
    let source = catalog_observation_in_region("i-source", "us-east-1")?;
    let target = catalog_observation_in_region("i-target", "us-east-1")?;
    let evidence = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let inventory = CompleteInventory::open(&identity, &runtime_catalog, &file, &evidence)?;
    let source_key = catalog_fixture_key_in_region("i-source", "us-east-1")?;
    let target_key = catalog_fixture_key_in_region("i-target", "us-east-1")?;
    assert_eq!(
        inventory.membership(&source_key),
        InventoryMembership::Retired
    );
    let (catalog, inputs, policy) =
        application_membership_inputs(source_key.clone(), target_key.clone())?;
    assert!(matches!(
        group_applications_with_inventory(&inputs, &catalog, &[], &[], &policy, &inventory),
        Err(InventoryBoundGroupingError::ResourceMembership {
            resource,
            membership: InventoryMembership::Retired,
        }) if resource == source_key
    ));
    let recovered_input = inputs
        .get(1)
        .cloned()
        .ok_or("missing live recovery input")?;
    let recovered = group_applications_with_inventory(
        &[recovered_input],
        &catalog,
        &[],
        &[],
        &policy,
        &inventory,
    )?;
    assert_eq!(recovered.evaluated_resources(), &[target_key]);
    Ok(())
}

#[test]
fn inventory_bound_grouping_preserves_unobserved_membership() -> TestResult {
    use inventory_assessment::ownership::app::{
        InventoryBoundGroupingError, group_applications_with_inventory,
    };
    use inventory_assessment::snapshot::s18::{CompleteInventory, InventoryMembership};
    use inventory_core::catalog::runtime::RuntimeCatalog;

    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &runtime_catalog);
    let (file, _) = seal_payloads(catalog_typed_payloads(
        &runtime_catalog,
        202,
        SweepCompletion::Incomplete,
        None,
    )?)?;
    let source = catalog_observation_in_region("i-source", "us-east-1")?;
    let target = catalog_observation_in_region("i-target", "us-east-1")?;
    let evidence = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let inventory = CompleteInventory::open(&identity, &runtime_catalog, &file, &evidence)?;
    let unknown_key = catalog_fixture_key_in_region("i-absent", "us-east-1")?;
    assert_eq!(
        inventory.membership(&unknown_key),
        InventoryMembership::Unobserved
    );
    let source_kind_unknown =
        scoped_membership::catalog_instance_key("i-absent", "123456789012", "us-east-1")?;
    assert!(!inventory.has_complete_enumeration(
        &source_kind_unknown.account,
        &source_kind_unknown.region,
        &source_kind_unknown.kind,
    ));
    assert_eq!(
        inventory.membership(&source_kind_unknown),
        InventoryMembership::Unobserved,
    );
    let target_key = catalog_fixture_key_in_region("i-target", "us-east-1")?;
    let (catalog, inputs, policy) =
        application_membership_inputs(unknown_key.clone(), target_key.clone())?;
    assert!(matches!(
        group_applications_with_inventory(&inputs, &catalog, &[], &[], &policy, &inventory),
        Err(InventoryBoundGroupingError::ResourceMembership {
            resource,
            membership: InventoryMembership::Unobserved,
        }) if resource == unknown_key
    ));
    let recovered_input = inputs
        .get(1)
        .cloned()
        .ok_or("missing live recovery input")?;
    let recovered = group_applications_with_inventory(
        &[recovered_input],
        &catalog,
        &[],
        &[],
        &policy,
        &inventory,
    )?;
    assert_eq!(recovered.evaluated_resources(), &[target_key]);
    Ok(())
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

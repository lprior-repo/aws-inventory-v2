use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence, ScopeState};
use inventory_assessment::ops::capacity_inventory::{
    CapacityCoverageState, CapacityDirection, CapacityMeasure, CapacityReportState,
    CapacityTotalState, CapacityUnit, CapacityUnknownReason, RelationshipCoverageState,
    derive_capacity_inventory, derive_capacity_inventory_for_inventory,
    derive_capacity_inventory_with_census,
};
use inventory_assessment::snapshot::s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, RecordOutcome, ResourceScope, SweepEvidence, SweepOutcome,
};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    AccountId, EdgeSource, EpochMillis, Kind, Observation, OperationId, Region, ResourceId,
    ResourceKey, ScopeOutcome, ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s18::CompleteInventory;
use sha2::{Digest, Sha256};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const EC2_KIND: &str = "AWS::EC2::CapacityReservation";
const ATHENA_KIND: &str = "AWS::Athena::CapacityReservation";
const TARGET_KIND: &str = "aws::ec2::vpc";
const EVIDENCE_KEYS: &[&str] = &["model-key", "reviewed-key"];
const TOTAL_INSTANCES: u32 = 28_151;
const AVAILABLE_INSTANCES: u32 = 2_434;
const TARGET_FIELDS: &[u32] = &[101];

fn key(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn endpoint<'a>(kind: &'a str, id: &'a str) -> Result<Endpoint<'a>, Box<dyn Error>> {
    Ok(Endpoint::new(ACCOUNT, REGION, kind, id)?)
}

fn record(fields: &[(u32, ValueRef<'_>)]) -> Result<inventory_core::record::Record, Box<dyn Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 16)?;
    builder.begin_map(None)?;
    for (field, value) in fields {
        builder.scalar(Some(KeyRef::Field(FieldId::new(*field)?)), *value)?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn observation(
    resource: ResourceKey,
    fields: &[(u32, ValueRef<'_>)],
) -> Result<Observation, Box<dyn Error>> {
    Ok(Observation::new(resource, record(fields)?, &Exclusions::none(), None)?)
}

fn capacity_observation(id: &str, total: i64, available: i64) -> Result<Observation, Box<dyn Error>> {
    observation(
        key(EC2_KIND, id)?,
        &[
            (TOTAL_INSTANCES, ValueRef::Int(total)),
            (AVAILABLE_INSTANCES, ValueRef::Int(available)),
        ],
    )
}

fn sweep_snapshot(
    completion: SweepCompletion,
    ec2_outcome: ScopeOutcome,
) -> Result<SweepSnapshot, Box<dyn Error>> {
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse(ACCOUNT)?],
        regions: vec![Region::parse(REGION)?],
        services: vec![ServiceId::parse("ec2")?],
        operations: vec![OperationId::parse("DescribeCapacityReservations")?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion,
        sweep_id: ResourceId::parse("capacity-sweep")?,
    })?;
    let coverage = vec![
        ScopeCoverage::new(
            AccountId::parse(ACCOUNT)?,
            Region::parse(REGION)?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeCapacityReservations")?,
            ec2_outcome,
        ),
    ];
    Ok(SweepSnapshot::new(identity, coverage)?)
}

fn scope_key(service: &str, operation: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::new();
    for part in [ACCOUNT, REGION, service, operation] {
        bytes.extend_from_slice(&u32::try_from(part.len())?.to_be_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    bytes.push(0);
    Ok(bytes)
}

fn native_authority<'a>(
    scopes: &[(&'a [u8], Vec<ResourceKey>)],
    entries: &[EndpointEvidence<'_>],
) -> Result<AuthoritySnapshot<'a>, Box<dyn Error>> {
    let sweep = SweepOutcome {
        sweep_id: "capacity-sweep",
        sequence: 1,
        outcome: RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: vec!["arn:aws:"],
        generation: 1,
        authority_generation: 1,
    };
    let mut authority_scopes = Vec::new();
    let mut retirement_members = Vec::new();
    for (scope_index, (key, members)) in scopes.iter().enumerate() {
        let scope_index = u32::try_from(scope_index)?;
        authority_scopes.push(AuthorityScope {
            key,
            sweeps: vec![sweep.clone()],
            members: Vec::new(),
            retired_members: Vec::new(),
        });
        for member in members {
            let position = entries.iter().position(|entry| entry.endpoint().resource_key().ok().as_ref() == Some(member))
                .ok_or("native scope member is absent from census entries")?;
            retirement_members.push(ResourceScope {
                scope: scope_index,
                resource: u32::try_from(position)?,
                last_seen: 1,
                evidence: SweepEvidence {
                    observed_sweep: "capacity-sweep",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: None,
            });
        }
    }
    Ok(AuthoritySnapshot {
        resource_count: u32::try_from(entries.len())?,
        scopes: authority_scopes,
        parent_links: Vec::new(),
        retirement_members,
    })
}

fn native_file(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = frame(SectionKind::Records, u32::try_from(entries.len())?, records_offset, &records)?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = frame(
        SectionKind::Authority,
        u32::try_from(authority.scopes.len())?,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << (SectionKind::Records as u8)) | (1_u8 << (SectionKind::Authority as u8)),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn inventory_file(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
    references: &ReferenceSection<'_>,
    sweep: &SweepSnapshot,
    catalog_digest: &[u8; 32],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog_digest)?;
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let payloads = vec![
        identity,
        sweep.to_bytes()?,
        vec![0x80],
        vec![0x80],
        references.encode_to_vec()?,
        authority.encode()?,
        records,
    ];
    let kinds = [
        SectionKind::Identity,
        SectionKind::Sweep,
        SectionKind::History,
        SectionKind::Tags,
        SectionKind::Edges,
        SectionKind::Authority,
        SectionKind::Records,
    ];
    let counts = [
        1,
        u32::try_from(sweep.coverage().len())?,
        0,
        0,
        u32::try_from(references.entries().len())?,
        u32::try_from(authority.scopes.len())?,
        u32::try_from(entries.len())?,
    ];
    let mut directory_length = 4096_usize;
    for _ in 0..8 {
        let mut offset = directory_length;
        let mut frames = Vec::new();
        for ((kind, payload), count) in kinds.iter().zip(&payloads).zip(counts) {
            frames.push(frame(*kind, count, offset, payload)?);
            offset = offset.checked_add(payload.len()).ok_or("inventory fixture overflow")?;
        }
        let directory = SectionDirectory::build(0x7f, frames, u64::try_from(offset)?)?;
        let header = directory.encode()?;
        if header.len() == directory_length {
            let mut file = header;
            for payload in &payloads {
                file.extend_from_slice(payload);
            }
            return Ok(file);
        }
        directory_length = header.len();
    }
    Err("inventory fixture directory did not converge".into())
}

fn target_reference<'a>(
    target: Endpoint<'a>,
    value: &'a str,
) -> Result<Reference<'a>, Box<dyn Error>> {
    Ok(Reference::new(
        target.account(),
        target.region(),
        target.kind(),
        RelationTargetMode::SelectedFields,
        TARGET_FIELDS,
        value,
        &[target.kind()],
    )?)
}

fn ambiguous_target_reference<'a>(
    target: Endpoint<'a>,
    value: &'a str,
) -> Result<Reference<'a>, Box<dyn Error>> {
    Ok(Reference::new(
        target.account(),
        target.region(),
        target.kind(),
        RelationTargetMode::SelectedFields,
        &[102],
        value,
        &[target.kind()],
    )?)
}

#[test]
fn complete_inventory_boundary_uses_live_evidence_for_capacity_totals() -> Result<(), Box<dyn Error>> {
    let observations = [capacity_observation("cr-boundary", 3, 1)?];
    let entries = [EndpointEvidence::new(observations.first().ok_or("missing capacity observation")?, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-boundary")?])],
        &entries,
    )?;
    let references = ReferenceSection::new(Vec::new())?;
    let sweep = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let file = inventory_file(
        &entries,
        &authority,
        &references,
        &sweep,
        catalog.source_digest(),
    )?;
    let complete = CompleteInventory::open(&identity, &catalog, &file, &entries)?;
    let inventory = derive_capacity_inventory_for_inventory(&complete)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = inventory
        .total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("missing inventory-bound EC2 total")?;
    assert_eq!(inventory.resources().len(), 1);
    assert_eq!(inventory.resources().first().map(|resource| resource.key()), Some(&key(EC2_KIND, "cr-boundary")?));
    assert_eq!(total.observed(), Some(3));
    assert_eq!(total.known_resources(), 1);
    assert_eq!(total.state(), CapacityTotalState::Complete);
    assert!(inventory.is_capacity_complete());
    assert_eq!(inventory.unresolved().len(), 0);
    Ok(())
}

#[test]
fn ec2_native_census_deduplicates_supported_capacity_and_ignores_other_kinds() -> Result<(), Box<dyn Error>> {
    let instances = capacity_observation("cr-1", 3, 1)?;
    assert_eq!(instances.key().kind.as_str(), EC2_KIND);
    let duplicate = capacity_observation("cr-1", 3, 1)?;
    let unrelated = observation(key(TARGET_KIND, "vpc-unrelated")?, &[(101, ValueRef::Text("vpc-unrelated"))])?;
    let observations = [instances, duplicate, unrelated];
    let instances = observations.first().ok_or("missing EC2 observation")?;
    let mut entries = vec![EndpointEvidence::new(instances, &[])];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let ec2_scope = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(ec2_scope.as_slice(), vec![key(EC2_KIND, "cr-1")?])],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let instance_endpoint = endpoint(EC2_KIND, "cr-1")?;
    let instance_scope = ScopeEvidence::for_empty_target_from_native_census(instance_endpoint, &native, 0)?;
    assert_eq!(instance_scope.state(), ScopeState::Complete);
    let scopes = [instance_scope];
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory = derive_capacity_inventory_with_census(&observations, &[], &scopes, &census, &snapshot)?;
    assert!(!inventory.is_complete());
    assert!(inventory.is_capacity_complete());
    assert!(inventory.are_relationships_complete());
    assert!(inventory.has_unsupported_scope());
    assert_eq!(inventory.resources().len(), 1);
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total_instances = inventory.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("missing EC2 capacity total")?;
    assert_eq!(total_instances.state(), CapacityTotalState::Complete);
    assert_eq!(total_instances.observed(), Some(3));
    assert_eq!(total_instances.known_resources(), 1);
    let target_dpus = inventory.total(&account, &region, CapacityUnit::Dpus, CapacityMeasure::TargetDpus)
        .ok_or("missing unsupported DPU scope total")?;
    assert_eq!(target_dpus.state(), CapacityTotalState::Unsupported);
    assert_eq!(target_dpus.observed(), None);
    assert_eq!(target_dpus.known_resources(), 0);
    assert_eq!(inventory.coverage().iter().find(|row| row.unit() == CapacityUnit::Dpus).map(|row| row.state()), Some(CapacityCoverageState::Unsupported));
    assert_eq!(inventory.total(&account, &region, CapacityUnit::Dpus, CapacityMeasure::TargetDpus).map(|total| total.state()), Some(CapacityTotalState::Unsupported));
    assert_eq!(inventory.relationships().len(), 0);
    let report = inventory.report()?;
    assert!(!report.is_complete());
    assert!(report.is_capacity_complete());
    assert!(report.are_relationships_complete());
    assert!(report.has_unsupported_scope());
    assert_eq!(report.rows().len(), 4);
    assert_eq!(report.resources().len(), 1);
    assert!(report.unresolved().is_empty());
    assert_eq!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Instances).count(), 2);
    assert!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Instances).all(|row| row.state() == CapacityReportState::Complete));
    assert!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Dpus).all(|row| row.state() == CapacityReportState::Unsupported && row.scope() == CapacityCoverageState::Unsupported && row.observed().is_none()));
    assert!(report.rows().iter().find(|row| row.unit() == CapacityUnit::Instances).is_some_and(|row| row.semantics().contains("not interchangeable compute capacity")));
    assert_eq!(report.rows().iter().find(|row| row.unit() == CapacityUnit::Instances && row.measure() == CapacityMeasure::TotalInstances).map(|row| (row.observed(), row.known_resources())), Some((Some(3), 1)));
    assert_eq!(report.rows().iter().find(|row| row.unit() == CapacityUnit::Dpus && row.measure() == CapacityMeasure::TargetDpus).map(|row| (row.observed(), row.known_resources())), Some((None, 0)));
    assert_eq!(report.rows().iter().find(|row| row.unit() == CapacityUnit::Dpus && row.measure() == CapacityMeasure::TargetDpus).map(|row| row.state()), Some(CapacityReportState::Unsupported));
    assert!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Instances).all(|row| row.resource_count() == 1 && row.unresolved_count() == 0));
    assert!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Dpus).all(|row| row.resource_count() == 0 && row.unresolved_count() == 0));
    assert_eq!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Dpus).count(), 2);
    Ok(())
}

#[test]
fn native_census_prevents_omitted_capacity_member_from_publishing_complete_totals() -> Result<(), Box<dyn Error>> {
    let first = capacity_observation("cr-census-a", 7, 4)?;
    let omitted = capacity_observation("cr-census-b", 9, 6)?;
    let observations = [capacity_observation("cr-census-a", 7, 4)?, capacity_observation("cr-census-b", 9, 6)?];
    let entries = [
        EndpointEvidence::new(&first, &[]),
        EndpointEvidence::new(&omitted, &[]),
    ];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-census-a")?, key(EC2_KIND, "cr-census-b")?])],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let partial = derive_capacity_inventory_with_census(
        std::slice::from_ref(&first), &[], &[], &census, &snapshot,
    )?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let partial_total = partial.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("missing partial census total")?;
    assert_eq!(partial_total.state(), CapacityTotalState::Partial);
    assert_eq!(partial_total.observed(), Some(7));
    assert!(!partial.is_capacity_complete());
    let partial_report = partial.report()?;
    assert!(!partial_report.is_capacity_complete());
    assert!(partial_report.rows().iter().filter(|row| row.unit() == CapacityUnit::Instances)
        .all(|row| row.state() == CapacityReportState::Partial));
    assert!(partial.unresolved().iter().any(|row| {
        row.resource() == omitted.key() && row.reason() == CapacityUnknownReason::IncompleteCapacityCensus
    }));
    let recovered = derive_capacity_inventory_with_census(&observations, &[], &[], &census, &snapshot)?;
    assert_eq!(recovered.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .map(|total| (total.state(), total.observed())), Some((CapacityTotalState::Complete, Some(16))));
    assert!(recovered.is_capacity_complete());
    let recovered_report = recovered.report()?;
    assert!(recovered_report.is_capacity_complete());
    assert_eq!(recovered_report.rows().iter()
        .find(|row| row.unit() == CapacityUnit::Instances && row.measure() == CapacityMeasure::TotalInstances)
        .map(|row| (row.state(), row.observed(), row.known_resources())),
        Some((CapacityReportState::Complete, Some(16), 2)));
    Ok(())
}

#[test]
fn native_census_requires_the_projected_payload_to_match_and_recovers_after_rejection() -> Result<(), Box<dyn Error>> {
    let authoritative = capacity_observation("cr-payload-bound", 7, 4)?;
    let substituted = capacity_observation("cr-payload-bound", 99, 4)?;
    let entries = [EndpointEvidence::new(&authoritative, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![authoritative.key().clone()])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let rejected = derive_capacity_inventory_with_census(
        std::slice::from_ref(&substituted), &[], &[], &census, &snapshot,
    )?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = rejected.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("missing payload-mismatch total")?;
    assert_eq!(total.state(), CapacityTotalState::Partial);
    assert_eq!(total.observed(), Some(99));
    assert!(rejected.unresolved().iter().any(|row| {
        row.resource() == authoritative.key() && row.reason() == CapacityUnknownReason::IncompleteCapacityCensus
    }));
    let recovered = derive_capacity_inventory_with_census(
        std::slice::from_ref(&authoritative), &[], &[], &census, &snapshot,
    )?;
    assert_eq!(recovered.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .map(|total| (total.state(), total.observed())), Some((CapacityTotalState::Complete, Some(7))));
    assert!(recovered.is_capacity_complete());
    Ok(())
}

#[test]
fn native_operation_census_rejects_a_stale_sweep_identity() -> Result<(), Box<dyn Error>> {
    let resource = capacity_observation("cr-stale-sweep", 5, 2)?;
    let entries = [EndpointEvidence::new(&resource, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![resource.key().clone()])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    assert!(native.operation_scope_is_complete(
        ACCOUNT, REGION, "ec2", "DescribeCapacityReservations", "capacity-sweep",
    ));
    assert!(!native.operation_scope_is_complete(
        ACCOUNT, REGION, "ec2", "DescribeCapacityReservations", "different-sweep",
    ));
    assert!(native.operation_census(
        ACCOUNT, REGION, "ec2", "DescribeCapacityReservations", "different-sweep",
    ).is_none());
    Ok(())
}

#[test]
fn complete_empty_native_census_is_distinct_from_an_unbound_empty_subset() -> Result<(), Box<dyn Error>> {
    let entries: [EndpointEvidence<'_>; 0] = [];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), Vec::new())];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let complete_empty = derive_capacity_inventory_with_census(&[], &[], &[], &census, &snapshot)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    assert_eq!(complete_empty.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .map(|total| (total.state(), total.observed(), total.known_resources())),
        Some((CapacityTotalState::Complete, Some(0), 0)));
    assert!(complete_empty.is_capacity_complete());
    let unbound_empty = derive_capacity_inventory(&[], &[], &[], &snapshot)?;
    assert_eq!(unbound_empty.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .map(|total| (total.state(), total.observed(), total.known_resources())),
        Some((CapacityTotalState::Partial, None, 0)));
    assert!(!unbound_empty.is_capacity_complete());
    assert!(!unbound_empty.is_complete());
    Ok(())
}

#[test]
fn unrelated_snapshot_operation_does_not_authorize_ec2_capacity_measurements() -> Result<(), Box<dyn Error>> {
    let observation = capacity_observation("cr-unselected", 11, 6)?;
    let snapshot = SweepSnapshot::new(
        SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![AccountId::parse(ACCOUNT)?],
            regions: vec![Region::parse(REGION)?],
            services: vec![ServiceId::parse("ec2")?],
            operations: vec![OperationId::parse("DescribeInstances")?],
            mode: SweepMode::Full,
            started_at: EpochMillis::new(0)?,
            finished_at: EpochMillis::new(1)?,
            completion: SweepCompletion::Complete,
            sweep_id: ResourceId::parse("other-sweep")?,
        })?,
        vec![ScopeCoverage::new(
            AccountId::parse(ACCOUNT)?,
            Region::parse(REGION)?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            ScopeOutcome::Complete,
        )],
    )?;
    let inventory = derive_capacity_inventory(std::slice::from_ref(&observation), &[], &[], &snapshot)?;
    assert!(inventory.resources().is_empty());
    assert!(inventory.unresolved().iter().any(|row| {
        row.resource() == observation.key() && row.reason() == CapacityUnknownReason::UnselectedCapacityScope
    }));
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = inventory.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("unobserved EC2 total missing")?;
    assert_eq!(total.state(), CapacityTotalState::Unobserved);
    assert_eq!(total.observed(), None);
    assert!(!inventory.is_complete());
    Ok(())
}

#[test]
fn unsupported_athena_observation_remains_unknown_and_blocks_full_completion() -> Result<(), Box<dyn Error>> {
    let athena = observation(key(ATHENA_KIND, "athena-capacity")?, &[])?;
    let entries: [EndpointEvidence<'_>; 0] = [];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), Vec::new())];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory = derive_capacity_inventory_with_census(std::slice::from_ref(&athena), &[], &[], &census, &snapshot)?;
    assert!(!inventory.is_complete());
    assert!(inventory.is_capacity_complete());
    let unresolved = inventory.unresolved().first().ok_or("unsupported DPU observation was dropped")?;
    assert_eq!(unresolved.reason(), CapacityUnknownReason::UnsupportedCapacityKind);
    assert_eq!(unresolved.unit(), Some(CapacityUnit::Dpus));
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let dpu_total = inventory.total(&account, &region, CapacityUnit::Dpus, CapacityMeasure::TargetDpus)
        .ok_or("unsupported DPU total was dropped")?;
    assert_eq!(dpu_total.state(), CapacityTotalState::Unsupported);
    assert_eq!(dpu_total.observed(), None);
    let report = inventory.report()?;
    assert!(!report.is_complete());
    assert!(report.has_unsupported_scope());
    assert!(report.rows().iter().filter(|row| row.unit() == CapacityUnit::Dpus)
        .all(|row| row.observed().is_none() && row.state() == CapacityReportState::Unsupported && row.unresolved_count() == 1));
    Ok(())
}

#[test]
fn ec2_reservation_count_overflow_is_not_published_as_a_number() -> Result<(), Box<dyn Error>> {
    let first = capacity_observation("cr-large-a", i64::MAX, 2)?;
    let second = capacity_observation("cr-large-b", i64::MAX, 3)?;
    let third = capacity_observation("cr-next", 2, 4)?;
    let observations = [
        capacity_observation("cr-large-a", i64::MAX, 2)?,
        capacity_observation("cr-large-b", i64::MAX, 3)?,
        capacity_observation("cr-next", 2, 4)?,
    ];
    let mut entries = vec![
        EndpointEvidence::new(&first, &[]),
        EndpointEvidence::new(&second, &[]),
        EndpointEvidence::new(&third, &[]),
    ];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(scope_bytes.as_slice(), vec![
            key(EC2_KIND, "cr-large-a")?,
            key(EC2_KIND, "cr-large-b")?,
            key(EC2_KIND, "cr-next")?,
        ])],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let scopes = [
        ScopeEvidence::for_empty_target_from_native_census(endpoint(EC2_KIND, "cr-large-a")?, &native, 0)?,
        ScopeEvidence::for_empty_target_from_native_census(endpoint(EC2_KIND, "cr-large-b")?, &native, 0)?,
        ScopeEvidence::for_empty_target_from_native_census(endpoint(EC2_KIND, "cr-next")?, &native, 0)?,
    ];
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory = derive_capacity_inventory_with_census(&observations, &[], &scopes, &census, &snapshot)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = inventory.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("overflowing EC2 total missing")?;
    assert_eq!(total.state(), CapacityTotalState::Overflow);
    assert_eq!(total.observed(), None);
    let available = inventory.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::AvailableInstances)
        .ok_or("non-overflowing EC2 total missing")?;
    assert_eq!(available.state(), CapacityTotalState::Complete);
    assert_eq!(available.observed(), Some(9));
    Ok(())
}

#[test]
fn incomplete_and_missing_capacity_coverage_never_publish_complete_totals() -> Result<(), Box<dyn Error>> {
    let resource = capacity_observation("cr-partial", 7, 3)?;
    let observations = [capacity_observation("cr-partial", 7, 3)?];
    let entries = [EndpointEvidence::new(&resource, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-partial")?])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let scoped = ScopeEvidence::for_empty_target_from_native_census(endpoint(EC2_KIND, "cr-partial")?, &native, 0)?;
    let edge_scopes = [scoped];
    let partial_snapshot = sweep_snapshot(SweepCompletion::Incomplete, ScopeOutcome::Partial)?;
    let partial = derive_capacity_inventory_with_census(&observations, &[], &edge_scopes, &census, &partial_snapshot)?;
    assert!(!partial.is_complete());
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let partial_total = partial.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("missing partial instance total")?;
    assert_eq!(partial_total.state(), CapacityTotalState::Partial);
    assert_eq!(partial_total.observed(), Some(7));
    assert_eq!(partial.coverage().iter().find(|row| row.unit() == CapacityUnit::Instances).map(|row| row.state()), Some(CapacityCoverageState::Partial));
    let unobserved_snapshot = sweep_snapshot(SweepCompletion::Incomplete, ScopeOutcome::Unobserved)?;
    let unobserved = derive_capacity_inventory_with_census(&observations, &[], &edge_scopes, &census, &unobserved_snapshot)?;
    assert!(!unobserved.is_complete());
    let unobserved_total = unobserved.total(&account, &region, CapacityUnit::Instances, CapacityMeasure::TotalInstances)
        .ok_or("missing unobserved instance total")?;
    assert_eq!(unobserved_total.state(), CapacityTotalState::Unobserved);
    assert_eq!(unobserved_total.observed(), None);
    assert_eq!(unobserved.coverage().iter().find(|row| row.unit() == CapacityUnit::Instances).map(|row| row.state()), Some(CapacityCoverageState::Unobserved));
    let report = partial.report()?;
    assert!(!report.is_complete());
    let partial_row = report.rows().iter().find(|row| row.unit() == CapacityUnit::Instances && row.measure() == CapacityMeasure::TotalInstances).ok_or("missing partial report row")?;
    assert_eq!(partial_row.state(), CapacityReportState::Partial);
    assert_eq!(partial_row.observed(), Some(7));
    let unobserved_report = unobserved.report()?;
    assert!(!unobserved_report.is_complete());
    assert!(unobserved_report.rows().iter().filter(|row| row.unit() == CapacityUnit::Instances).all(|row| row.observed().is_none() && row.state() == CapacityReportState::Unobserved));
    Ok(())
}

#[test]
fn invalid_capacity_measure_does_not_contaminate_its_sibling_measure() -> Result<(), Box<dyn Error>> {
    let negative = capacity_observation("cr-invalid-total", -1, 3)?;
    let entries = [EndpointEvidence::new(&negative, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-invalid-total")?])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory = derive_capacity_inventory_with_census(std::slice::from_ref(&negative), &[], &[], &census, &snapshot)?;
    assert_eq!(inventory.total(&AccountId::parse(ACCOUNT)?, &Region::parse(REGION)?, CapacityUnit::Instances, CapacityMeasure::TotalInstances).map(|total| total.state()), Some(CapacityTotalState::Partial));
    assert_eq!(inventory.total(&AccountId::parse(ACCOUNT)?, &Region::parse(REGION)?, CapacityUnit::Instances, CapacityMeasure::AvailableInstances).map(|total| (total.state(), total.observed())), Some((CapacityTotalState::Complete, Some(3))));
    Ok(())
}

#[test]
fn invalid_measures_and_conflicting_identifiers_remain_unknown() -> Result<(), Box<dyn Error>> {
    let negative = capacity_observation("cr-negative", -1, 3)?;
    let duplicate_first = capacity_observation("cr-conflict", 5, 2)?;
    let duplicate_second = capacity_observation("cr-conflict", 8, 4)?;
    let observations = [negative, duplicate_first, duplicate_second];
    let mut entries = vec![
        EndpointEvidence::new(observations.get(0).ok_or("missing negative observation")?, &[]),
        EndpointEvidence::new(observations.get(1).ok_or("missing conflict observation")?, &[]),
    ];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-negative")?, key(EC2_KIND, "cr-conflict")?])],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let scopes = [
        ScopeEvidence::for_empty_target_from_native_census(endpoint(EC2_KIND, "cr-negative")?, &native, 0)?,
        ScopeEvidence::for_empty_target_from_native_census(endpoint(EC2_KIND, "cr-conflict")?, &native, 0)?,
    ];
    let snapshot = sweep_snapshot(SweepCompletion::Incomplete, ScopeOutcome::Partial)?;
    let inventory = derive_capacity_inventory_with_census(&observations, &[], &scopes, &census, &snapshot)?;
    assert!(!inventory.is_complete());
    let retained = inventory.resources().first().ok_or("missing retained negative resource")?;
    assert_eq!(retained.unknown_reason(CapacityMeasure::TotalInstances), Some(CapacityUnknownReason::NegativeMeasurement(CapacityMeasure::TotalInstances)));
    assert!(inventory.unresolved().iter().any(|row| row.reason() == CapacityUnknownReason::ConflictingResourceKey));
    assert_eq!(inventory.total(&AccountId::parse(ACCOUNT)?, &Region::parse(REGION)?, CapacityUnit::Instances, CapacityMeasure::TotalInstances).map(|total| total.state()), Some(CapacityTotalState::Partial));
    assert_eq!(inventory.total(&AccountId::parse(ACCOUNT)?, &Region::parse(REGION)?, CapacityUnit::Instances, CapacityMeasure::AvailableInstances).map(|total| (total.observed(), total.state())), Some((Some(3), CapacityTotalState::Partial)));
    Ok(())
}

#[test]
fn verified_typed_relationships_retain_provenance_and_ambiguous_claims_stay_unresolved() -> Result<(), Box<dyn Error>> {
    let observations = [
        capacity_observation("cr-related", 9, 4)?,
        observation(
            key(TARGET_KIND, "vpc-target")?,
            &[(101, ValueRef::Text("vpc-target")), (102, ValueRef::Text("vpc-shared"))],
        )?,
        observation(
            key(TARGET_KIND, "vpc-target-alt")?,
            &[(101, ValueRef::Text("vpc-target-alt")), (102, ValueRef::Text("vpc-shared"))],
        )?,
    ];
    let mut entries = vec![
        EndpointEvidence::new(observations.get(0).ok_or("missing capacity observation")?, &[]),
        EndpointEvidence::new(observations.get(1).ok_or("missing target observation")?, &[]),
        EndpointEvidence::new(observations.get(2).ok_or("missing alternate target observation")?, &[]),
    ];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let target_scope_bytes = scope_key("ec2", "DescribeVpcs")?;
    let authority = native_authority(
        &[
            (scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-related")?]),
            (
                target_scope_bytes.as_slice(),
                vec![key(TARGET_KIND, "vpc-target")?, key(TARGET_KIND, "vpc-target-alt")?],
            ),
        ],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let source_endpoint = endpoint(EC2_KIND, "cr-related")?;
    let target_endpoint = endpoint(TARGET_KIND, "vpc-target")?;
    let alternate_endpoint = endpoint(TARGET_KIND, "vpc-target-alt")?;
    let target_ref = target_reference(target_endpoint, "vpc-target")?;
    let relationship = ReferenceOutcome::resolved_with_evidence(
        source_endpoint,
        "uses",
        EdgeSource::ReviewedRule,
        target_ref,
        target_endpoint,
        &census,
        EVIDENCE_KEYS,
    )?;
    let relationships = [relationship];
    let complete_outcome = [ScopeOutcome::Complete];
    let linked_scope = ScopeEvidence::new(source_endpoint, 1, &complete_outcome, &relationships[0])?
        .with_native_authority(&native, 0)?;
    assert_eq!(linked_scope.state(), ScopeState::Complete);
    let target_scope = ScopeEvidence::for_empty_target_from_native_census(target_endpoint, &native, 1)?;
    let alternate_scope = ScopeEvidence::for_empty_target_from_native_census(alternate_endpoint, &native, 1)?;
    let scopes = [linked_scope, target_scope, alternate_scope];
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let source_key = key(EC2_KIND, "cr-related")?;
    let inventory = derive_capacity_inventory_with_census(std::slice::from_ref(observations.first().ok_or("missing capacity observation")?), &relationships, &scopes, &census, &snapshot)?;
    assert_eq!(inventory.relationships().len(), 1);
    let grouped = inventory.relationships().first().ok_or("missing typed relationship group")?;
    assert_eq!(grouped.relationship().as_str(), "uses");
    assert_eq!(grouped.direction(), CapacityDirection::Outgoing);
    assert_eq!(grouped.related(), &key(TARGET_KIND, "vpc-target")?);
    assert_eq!(grouped.provenance(), &[EdgeSource::ReviewedRule]);
    let first_measure = grouped.measures().first().ok_or("missing relationship total measure")?;
    assert_eq!(first_measure.observed(), Some(9));
    assert_eq!(first_measure.state(), CapacityTotalState::Complete);
    assert!(inventory.unresolved().is_empty());

    let unresolved = ReferenceOutcome::unresolved(
        source_endpoint,
        "uses",
        EdgeSource::Model,
        target_reference(target_endpoint, "vpc-target")?,
        EVIDENCE_KEYS,
    )?;
    let adverse = derive_capacity_inventory_with_census(std::slice::from_ref(observations.first().ok_or("missing capacity observation")?), &[unresolved], &[], &census, &snapshot)?;
    assert!(!adverse.is_complete());
    assert!(adverse.is_capacity_complete());
    assert!(!adverse.are_relationships_complete());
    assert_eq!(adverse.total(&AccountId::parse(ACCOUNT)?, &Region::parse(REGION)?, CapacityUnit::Instances, CapacityMeasure::TotalInstances).map(|total| (total.observed(), total.state())), Some((Some(9), CapacityTotalState::Complete)));
    assert_eq!(adverse.relationship_coverage().first().map(|row| row.state()), Some(RelationshipCoverageState::Missing));
    let unresolved_resource = adverse.unresolved().iter().find(|row| row.resource() == &source_key)
        .ok_or("unresolved capacity resource was dropped")?;
    assert_eq!(unresolved_resource.reason(), CapacityUnknownReason::UnresolvedRelationship);
    let adverse_report = adverse.report()?;
    assert!(!adverse_report.is_complete());
    assert_eq!(adverse_report.resources().len(), 1);
    assert_eq!(adverse_report.unresolved().len(), 1);
    assert!(adverse_report.rows().iter().filter(|row| row.unit() == CapacityUnit::Instances).all(|row| row.resource_count() == 1 && row.unresolved_count() == 1 && row.state() == CapacityReportState::Complete));
    assert!(adverse_report.is_capacity_complete());
    assert!(!adverse_report.are_relationships_complete());
    assert!(adverse_report.rows().iter().filter(|row| row.unit() == CapacityUnit::Dpus).all(|row| row.resource_count() == 0 && row.unresolved_count() == 0));

    let ambiguous = ReferenceOutcome::ambiguous_with_evidence(
        source_endpoint,
        "uses",
        EdgeSource::ReviewedRule,
        ambiguous_target_reference(target_endpoint, "vpc-shared")?,
        &[target_endpoint, alternate_endpoint],
        &census,
        EVIDENCE_KEYS,
    )?;
    let ambiguous_result = derive_capacity_inventory_with_census(std::slice::from_ref(observations.first().ok_or("missing capacity observation")?), &[ambiguous], &[], &census, &snapshot)?;
    assert!(!ambiguous_result.is_complete());
    assert!(ambiguous_result.unresolved().iter().any(|row| row.reason() == CapacityUnknownReason::AmbiguousRelationship));
    Ok(())
}

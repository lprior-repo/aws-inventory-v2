use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceScope, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, RecordOutcome, ResourceScope, SweepEvidence, SweepOutcome,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, Observation, OperationId, Region, ResourceId, ResourceKey,
    ScopeOutcome, ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::error::Error;

pub(super) const ACCOUNT: &str = "123456789012";
pub(super) const REGION: &str = "us-east-1";
pub(super) const EC2_KIND: &str = "AWS::EC2::CapacityReservation";
pub(super) const ATHENA_KIND: &str = "AWS::Athena::CapacityReservation";
pub(super) const TARGET_KIND: &str = "aws::ec2::vpc";
pub(super) const EVIDENCE_KEYS: &[&str] = &["model-key", "reviewed-key"];
pub(super) const TOTAL_INSTANCES: u32 = 28_151;
pub(super) const AVAILABLE_INSTANCES: u32 = 2_434;
pub(super) const TARGET_FIELDS: &[u32] = &[101];
pub(super) const RECORDS_REQUIRED: u8 = 1 << 6;
pub(super) const AUTHORITY_REQUIRED: u8 = 1 << 5;

pub(super) fn key(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

pub(super) fn endpoint<'a>(kind: &'a str, id: &'a str) -> Result<Endpoint<'a>, Box<dyn Error>> {
    Ok(Endpoint::new(ACCOUNT, REGION, kind, id)?)
}

pub(super) fn record(
    fields: &[(u32, ValueRef<'_>)],
) -> Result<inventory_core::record::Record, Box<dyn Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 16)?;
    builder.begin_map(None)?;
    for (field, value) in fields {
        builder.scalar(Some(KeyRef::Field(FieldId::new(*field)?)), *value)?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

pub(super) fn observation(
    resource: ResourceKey,
    fields: &[(u32, ValueRef<'_>)],
) -> Result<Observation, Box<dyn Error>> {
    Ok(Observation::new(
        resource,
        record(fields)?,
        &Exclusions::none(),
        None,
    )?)
}

pub(super) fn capacity_observation(
    id: &str,
    total: i64,
    available: i64,
) -> Result<Observation, Box<dyn Error>> {
    observation(
        key(EC2_KIND, id)?,
        &[
            (TOTAL_INSTANCES, ValueRef::Int(total)),
            (AVAILABLE_INSTANCES, ValueRef::Int(available)),
        ],
    )
}

pub(super) fn sweep_snapshot(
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
    let coverage = vec![ScopeCoverage::new(
        AccountId::parse(ACCOUNT)?,
        Region::parse(REGION)?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeCapacityReservations")?,
        ec2_outcome,
    )];
    Ok(SweepSnapshot::new(identity, coverage)?)
}

pub(super) fn scope_key(service: &str, operation: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::new();
    for part in [ACCOUNT, REGION, service, operation] {
        bytes.extend_from_slice(&u32::try_from(part.len())?.to_be_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    bytes.push(0);
    Ok(bytes)
}

pub(super) fn native_authority<'a>(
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
        let converted_scope_index = u32::try_from(scope_index)?;
        authority_scopes.push(AuthorityScope {
            key,
            sweeps: vec![sweep.clone()],
            members: Vec::new(),
            retired_members: Vec::new(),
        });
        for member in members {
            let position = entries
                .iter()
                .position(|entry| entry.endpoint().resource_key().ok().as_ref() == Some(member))
                .ok_or("native scope member is absent from census entries")?;
            retirement_members.push(ResourceScope {
                scope: converted_scope_index,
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

pub(super) fn native_file(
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
    let records_frame = frame(
        SectionKind::Records,
        u32::try_from(entries.len())?,
        records_offset,
        &records,
    )?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = frame(
        SectionKind::Authority,
        u32::try_from(authority.scopes.len())?,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        RECORDS_REQUIRED | AUTHORITY_REQUIRED,
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

pub(super) fn frame(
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

pub(super) fn inventory_file(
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
            offset = offset
                .checked_add(payload.len())
                .ok_or("inventory fixture overflow")?;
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

pub(super) fn target_reference<'a>(
    target: Endpoint<'a>,
    value: &'a str,
) -> Result<Reference<'a>, Box<dyn Error>> {
    Ok(Reference::new(
        &ReferenceScope::new(target.account(), target.region(), target.kind()),
        RelationTargetMode::SelectedFields,
        TARGET_FIELDS,
        value,
        &[target.kind()],
    )?)
}

pub(super) fn ambiguous_target_reference<'a>(
    target: Endpoint<'a>,
    value: &'a str,
) -> Result<Reference<'a>, Box<dyn Error>> {
    Ok(Reference::new(
        &ReferenceScope::new(target.account(), target.region(), target.kind()),
        RelationTargetMode::SelectedFields,
        &[102],
        value,
        &[target.kind()],
    )?)
}

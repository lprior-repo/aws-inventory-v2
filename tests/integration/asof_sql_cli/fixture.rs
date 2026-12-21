use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::ReferenceSection;
use inventory_assessment::snapshot::s06::AuthoritySnapshot;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_core::record::{KeyRef, Record, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::{error::Error, io};

pub(super) const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
pub(super) const KNOWN_KIND: &str = "AWS::ApiOnly::CloudFormationStack";

const ACCOUNT: &str = "123456789012";
const REGION: &str = "global";
const REQUIRED_BITMAP: u8 = 0x7f;

pub(super) struct InventoryRow<'a> {
    pub(super) kind: &'a str,
    pub(super) id: &'a str,
    pub(super) record: &'a Record,
}

pub(super) fn record_with_name(
    catalog: &RuntimeCatalog<'_>,
    kind: &str,
    name: &str,
) -> Result<Record, Box<dyn Error>> {
    let kind = Kind::parse(kind)?;
    let path = catalog
        .name_path(&kind)
        .ok_or_else(|| io::Error::other("catalog kind has no display-name path"))?;
    let (last, parents) = path
        .path
        .split_last()
        .ok_or_else(|| io::Error::other("catalog display-name path is empty"))?;
    let mut builder = RecordBuilder::new(4096, 64, 10)?;
    builder.begin_map(None)?;
    for field in parents {
        builder.begin_map(Some(KeyRef::Field(*field)))?;
    }
    builder.scalar(Some(KeyRef::Field(*last)), ValueRef::Text(name))?;
    for _ in 0..=parents.len() {
        builder.end()?;
    }
    Ok(builder.finish()?)
}

pub(super) fn snapshot(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog.source_digest())?;

    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let service = ServiceId::parse("ec2")?;
    let operation = OperationId::parse("DescribeInstances")?;
    let sweep_identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: vec![region.clone()],
        services: vec![service.clone()],
        operations: vec![operation.clone()],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(as_of_ms)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse("aiq01-sweep")?,
    })?;
    let sweep_coverage = ScopeCoverage::new(
        account,
        region,
        service,
        operation,
        ScopeOutcome::Complete,
    );
    let sweep = SweepSnapshot::new(sweep_identity, vec![sweep_coverage])?.to_bytes()?;

    let mut history = Vec::new();
    minicbor::Encoder::new(&mut history).array(0)?;
    let mut tags = Vec::new();
    minicbor::Encoder::new(&mut tags).array(0)?;
    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority = AuthoritySnapshot {
        resource_count: 0,
        scopes: Vec::new(),
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    }
    .encode()?;

    let mut records = Vec::new();
    let mut records_encoder = minicbor::Encoder::new(&mut records);
    records_encoder
        .array(2)?
        .bool(true)?
        .array(u64::try_from(rows.len())?)?;
    for row in rows {
        records_encoder
            .array(3)?
            .array(4)?
            .str(ACCOUNT)?
            .str(REGION)?
            .str(row.kind)?
            .str(row.id)?
            .bytes(row.record.as_bytes())?
            .null()?;
    }

    let sections = vec![
        (SectionKind::Identity, 1, identity),
        (SectionKind::Sweep, 1, sweep),
        (SectionKind::History, 0, history),
        (SectionKind::Tags, 0, tags),
        (SectionKind::Edges, 0, edges),
        (SectionKind::Authority, 0, authority),
        (
            SectionKind::Records,
            u32::try_from(rows.len())?,
            records,
        ),
    ];
    seal(sections)
}

fn seal(sections: Vec<(SectionKind, u32, Vec<u8>)>) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut offsets = Vec::new();
    offsets.try_reserve_exact(sections.len())?;
    let mut offset = 4096_u64;
    for (_, _, bytes) in &sections {
        offsets.push(offset);
        offset = offset
            .checked_add(u64::try_from(bytes.len())?)
            .ok_or_else(|| io::Error::other("snapshot fixture length overflow"))?;
    }

    for _ in 0..16 {
        let frames = sections
            .iter()
            .zip(&offsets)
            .map(|((kind, count, bytes), offset)| {
                Ok(SectionFrame {
                    kind: *kind,
                    version: 1,
                    codec: SectionCodec::Cbor,
                    count: *count,
                    offset: *offset,
                    length: u64::try_from(bytes.len())?,
                    digest: Sha256::digest(bytes).into(),
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        let file_length = sections
            .iter()
            .zip(&offsets)
            .try_fold(0_u64, |_, ((_, _, bytes), offset)| {
                offset.checked_add(u64::try_from(bytes.len()).ok()?)
            })
            .ok_or_else(|| io::Error::other("snapshot fixture length overflow"))?;
        let directory = SectionDirectory::build(REQUIRED_BITMAP, frames, file_length)?;
        let encoded_directory = directory.encode()?;
        let mut next_offsets = Vec::new();
        next_offsets.try_reserve_exact(sections.len())?;
        let mut cursor = u64::try_from(encoded_directory.len())?;
        for (_, _, bytes) in &sections {
            next_offsets.push(cursor);
            cursor = cursor
                .checked_add(u64::try_from(bytes.len())?)
                .ok_or_else(|| io::Error::other("snapshot fixture offset overflow"))?;
        }
        if next_offsets == offsets {
            let mut stream = encoded_directory;
            for (_, _, bytes) in &sections {
                stream.extend_from_slice(bytes);
            }
            if u64::try_from(stream.len())? != file_length {
                return Err(io::Error::other("snapshot fixture length changed").into());
            }
            return Ok(stream);
        }
        offsets = next_offsets;
    }
    Err(io::Error::other("snapshot fixture directory did not stabilize").into())
}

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

use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::{
    EndpointEvidence, EndpointEvidenceSet, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{self, AuthoritySnapshot};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::error::Error;

#[path = "../test_support/census.rs"]
mod census;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const LAMBDA_FUNCTION_OPERATIONS: [&str; 3] = [
    "GetFunctionConfiguration",
    "ListFunctions",
    "ListFunctionsByCodeSigningConfig",
];

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(crate) fn authority(
    entry_count: usize,
    generation: u64,
) -> TestResult<AuthoritySnapshot<'static>> {
    let count = u32::try_from(entry_count)?;
    Ok(census::complete(count, generation))
}

pub(crate) fn committed_snapshot(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
) -> TestResult<Vec<u8>> {
    let authority = authority(entries.len(), 7)?;
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        s06::RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let edge_bytes = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority_bytes = authority.encode()?;
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;
    let payloads = vec![
        identity,
        complete_sweep_bytes()?,
        empty_record_list()?,
        empty_record_list()?,
        edge_bytes,
        authority_bytes,
        records,
    ];
    let counts = [
        1,
        u32::try_from(LAMBDA_FUNCTION_OPERATIONS.len())?,
        0,
        0,
        0,
        u32::try_from(authority.scopes.len())?,
        u32::try_from(entries.len())?,
    ];
    seal_snapshot(&payloads, &counts)
}

fn complete_sweep_bytes() -> TestResult<Vec<u8>> {
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse(ACCOUNT)?],
        regions: vec![Region::parse(REGION)?],
        services: vec![ServiceId::parse("lambda")?],
        operations: LAMBDA_FUNCTION_OPERATIONS
            .iter()
            .map(|operation| OperationId::parse(operation))
            .collect::<Result<Vec<_>, _>>()?,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse("miss2")?,
    })?;
    let coverage = LAMBDA_FUNCTION_OPERATIONS
        .iter()
        .map(|operation| {
            Ok(ScopeCoverage::new(
                AccountId::parse(ACCOUNT)?,
                Region::parse(REGION)?,
                ServiceId::parse("lambda")?,
                OperationId::parse(operation)?,
                ScopeOutcome::Complete,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(SweepSnapshot::new(identity, coverage)?.to_bytes()?)
}

fn empty_record_list() -> TestResult<Vec<u8>> {
    let mut bytes = Vec::new();
    minicbor::Encoder::new(&mut bytes).array(0)?;
    Ok(bytes)
}

fn seal_snapshot(payloads: &[Vec<u8>], counts: &[u32; 7]) -> TestResult<Vec<u8>> {
    let kinds = [
        SectionKind::Identity,
        SectionKind::Sweep,
        SectionKind::History,
        SectionKind::Tags,
        SectionKind::Edges,
        SectionKind::Authority,
        SectionKind::Records,
    ];
    let mut directory_length = 4096_u64;
    for _ in 0..8 {
        let mut offset = directory_length;
        let mut frames = Vec::new();
        frames.try_reserve_exact(kinds.len())?;
        for ((kind, payload), count) in kinds.iter().zip(payloads).zip(counts) {
            let length = u64::try_from(payload.len())?;
            frames.push(frame(*kind, *count, usize::try_from(offset)?, payload)?);
            offset = offset.checked_add(length).ok_or("snapshot size overflow")?;
        }
        let directory = SectionDirectory::build(0x7f, frames, offset)?;
        let header = directory.encode()?;
        if u64::try_from(header.len())? == directory_length {
            let mut file = header;
            for payload in payloads {
                file.try_reserve(payload.len())?;
                file.extend_from_slice(payload);
            }
            return Ok(file);
        }
        directory_length = u64::try_from(header.len())?;
    }
    Err("snapshot directory size did not converge".into())
}

pub(crate) fn census_image(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
) -> TestResult<(SectionDirectory, Vec<u8>)> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        s06::RecordOutcome::Complete,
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
    let record_section_bit = 1_u8 << 6;
    let authority_section_bit = 1_u8 << 5;
    let directory = SectionDirectory::build(
        record_section_bit | authority_section_bit,
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("header exceeds fixture prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn frame(kind: SectionKind, count: u32, offset: usize, bytes: &[u8]) -> TestResult<SectionFrame> {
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

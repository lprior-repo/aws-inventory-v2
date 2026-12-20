use inventory_assessment::snapshot::s01::{
    MAX_SECTION_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference,
    ReferenceGrantKey, ReferenceGrants,
};
use inventory_assessment::snapshot::s06::{
    self, AuthoritySnapshot, MAX_SCOPE_MEMBERS, MAX_SCOPE_SWEEPS, RecordOutcome,
};

/// Baseline sweep id that miss-tracker tests can never claim, so a seeded
/// decode-survivable authority row never collides with a caller's sweep.
pub(crate) const BASELINE_SWEEP_ID: &str = "baseline-seed";

pub(crate) fn baseline_sweep_id() -> &'static str {
    BASELINE_SWEEP_ID
}

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;
use inventory_core::inventory::Observation;
use inventory_core::record::{Exclusions, FieldId, Record, RecordBuilder, ValueRef};
use sha2::{Digest, Sha256};

#[path = "census.rs"]
mod census;

pub(crate) const ACCOUNT: &str = "123456789012";

pub(crate) fn record_for_term(
    mode: RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<Record, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    if mode == RelationTargetMode::SelectedRootText || path.is_empty() {
        builder.scalar(
            Some(inventory_core::record::KeyRef::Name("$")),
            ValueRef::Text(value),
        )?;
    } else {
        for field in path.iter().take(path.len().saturating_sub(1)) {
            builder.begin_map(Some(inventory_core::record::KeyRef::Field(FieldId::new(
                *field,
            )?)))?;
        }
        if let Some(field) = path.last() {
            builder.scalar(
                Some(inventory_core::record::KeyRef::Field(FieldId::new(*field)?)),
                ValueRef::Text(value),
            )?;
            for _ in 0..path.len().saturating_sub(1) {
                builder.end()?;
            }
        }
    }
    builder.end()?;
    Ok(builder.finish()?)
}

pub(crate) fn observation_for_endpoint(
    endpoint: Endpoint<'_>,
    target: &Reference<'_>,
) -> Result<Observation, Box<dyn std::error::Error>> {
    let term = target.components().first();
    let (mode, path, value) = term.map_or((target.mode(), target.path(), target.value()), |term| {
        (term.mode(), term.path(), term.value())
    });
    let record = record_for_term(mode, path, value)?;
    Ok(Observation::new(
        endpoint.resource_key()?,
        record,
        &Exclusions::none(),
        None,
    )?)
}

pub(crate) fn complete_authority(
    entry_count: usize,
) -> Result<AuthoritySnapshot<'static>, CodecError> {
    if entry_count > MAX_SCOPE_MEMBERS {
        return Err(CodecError::Bound);
    }
    let count = u32::try_from(entry_count).map_err(|_| CodecError::Bound)?;
    Ok(census::complete(count, 7))
}

pub(crate) fn authority_with_blank_baseline(
    entries: &[EndpointEvidence<'_>],
) -> Result<AuthoritySnapshot<'static>, CodecError> {
    let mut authority = authority_for(entries)?;
    let scope = authority.scopes.first_mut().ok_or(CodecError::Resolution)?;
    scope.sweeps.clear();
    scope.sweeps.push(census_baseline_sweep(None, 1));
    Ok(authority)
}

fn census_baseline_sweep(generation: Option<u64>, sequence: u64) -> s06::SweepOutcome<'static> {
    let generation = generation.unwrap_or(7);
    s06::SweepOutcome {
        sweep_id: BASELINE_SWEEP_ID,
        sequence,
        outcome: s06::RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: vec!["arn:aws:"],
        generation,
        authority_generation: generation,
    }
}

/// Guarantee the authority survives persisted decode: every scope's
/// highest-sequence sweep must be Complete and authority_complete. The
/// baseline row always carries the strictly-highest sequence, so a claim row
/// that fails the bar stays below it — never dropped or upgraded — and
/// observe_miss_tracker rejects it on its own gates.
pub(crate) fn ensure_decode_survivable(authority: &mut AuthoritySnapshot<'_>) -> TestResult<()> {
    for scope in &mut authority.scopes {
        let highest_other = scope
            .sweeps
            .iter()
            .filter(|sweep| sweep.sweep_id != BASELINE_SWEEP_ID)
            .map(|sweep| sweep.sequence)
            .max()
            .unwrap_or(0);
        let baseline = scope
            .sweeps
            .iter_mut()
            .find(|sweep| sweep.sweep_id == BASELINE_SWEEP_ID);
        if let Some(baseline) = baseline {
            if baseline.sequence <= highest_other {
                baseline.sequence = highest_other
                    .checked_add(1)
                    .ok_or("authority sweep sequence overflow")?;
            }
            continue;
        }
        let generation = scope
            .sweeps
            .iter()
            .map(|sweep| sweep.generation)
            .find(|generation| *generation != 0)
            .unwrap_or(7);
        let next_sequence = scope
            .sweeps
            .iter()
            .map(|sweep| sweep.sequence)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("authority sweep sequence overflow")?;
        if scope.sweeps.len() >= MAX_SCOPE_SWEEPS {
            return Err("authority sweep capacity exhausted".into());
        }
        scope
            .sweeps
            .push(census_baseline_sweep(Some(generation), next_sequence));
    }
    Ok(())
}

pub(crate) fn authority_for(
    entries: &[EndpointEvidence<'_>],
) -> Result<AuthoritySnapshot<'static>, CodecError> {
    let mut authority = complete_authority(entries.len())?;
    let mut previous = None;
    let mut scope_index = 0;
    for (row, entry) in authority.retirement_members.iter_mut().zip(entries) {
        let account = entry.endpoint().account();
        if previous != Some(account) {
            let key: &[u8] = match account {
                ACCOUNT => b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0",
                "210987654321" => b"\0\0\0\x0c210987654321\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0",
                "000000000000" => b"\0\0\0\x0c000000000000\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0",
                _ => return Err(CodecError::Resolution),
            };
            if previous.is_some() {
                let mut scope = authority
                    .scopes
                    .first()
                    .ok_or(CodecError::Resolution)?
                    .clone();
                scope.key = key;
                scope_index =
                    u32::try_from(authority.scopes.len()).map_err(|_| CodecError::Bound)?;
                authority.scopes.push(scope);
            } else {
                authority
                    .scopes
                    .first_mut()
                    .ok_or(CodecError::Resolution)?
                    .key = key;
            }
            previous = Some(account);
        }
        row.scope = scope_index;
    }
    Ok(authority)
}

pub(crate) fn wildcard_grant(
    from: Endpoint<'_>,
    relation: &str,
    provenance: EdgeSource,
    target: &Reference<'_>,
) -> Result<ReferenceGrants<'static>, CodecError> {
    let count = u32::try_from(target.candidate_kinds().len()).map_err(|_| CodecError::Bound)?;
    let kind_mask = 1_u64
        .checked_shl(count)
        .map_or(u64::MAX, |next| next.saturating_sub(1));
    Ok(ReferenceGrants {
        key: ReferenceGrantKey::new(from, relation, provenance, target)?,
        kind_mask,
        expected: &[None],
    })
}

pub(crate) fn census_digests(directory: &SectionDirectory) -> Result<[[u8; 32]; 2], CodecError> {
    Ok([
        frame_digest(directory, SectionKind::Records)?,
        frame_digest(directory, SectionKind::Authority)?,
    ])
}

pub(crate) fn frame_digest(
    directory: &SectionDirectory,
    kind: SectionKind,
) -> Result<[u8; 32], CodecError> {
    directory
        .frames()
        .iter()
        .find(|frame| frame.kind == kind)
        .map(|frame| frame.digest)
        .ok_or(CodecError::Resolution)
}

pub(crate) fn committed_file(
    entries: &[EndpointEvidence<'_>],
    coverage: RecordOutcome,
    grants: Option<&[ReferenceGrants<'_>]>,
    edges: Option<(u32, &[u8])>,
    authority: Option<&AuthoritySnapshot>,
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    const SECTION_OFFSET: usize = 256;
    const RECORDS_REQUIRED: u8 = 1 << 6;
    const EDGES_REQUIRED: u8 = 1 << 4;
    const AUTHORITY_REQUIRED: u8 = 1 << 5;
    let mut file = vec![0; SECTION_OFFSET];
    let mut encoder = minicbor::Encoder::new(&mut file);
    if let Some(grants) = grants {
        EndpointEvidenceSet::encode_records_with_grants(entries, coverage, grants, &mut encoder)?;
    } else {
        EndpointEvidenceSet::encode_records(entries, coverage, &mut encoder)?;
    }
    let count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    let mut frames = Vec::with_capacity(3);
    frames.push(section_frame(
        SectionKind::Records,
        count,
        SECTION_OFFSET,
        &file,
    )?);
    let mut required = RECORDS_REQUIRED;
    if let Some((count, bytes)) = edges {
        frames.push(append_section(&mut file, SectionKind::Edges, count, bytes)?);
        required |= EDGES_REQUIRED;
    }
    if let Some(authority) = authority {
        let count = u32::try_from(authority.scopes.len()).map_err(|_| CodecError::Bound)?;
        let bytes = authority.encode().map_err(|_| CodecError::Encode)?;
        frames.push(append_section(
            &mut file,
            SectionKind::Authority,
            count,
            &bytes,
        )?);
        required |= AUTHORITY_REQUIRED;
    }
    let length = u64::try_from(file.len()).map_err(|_| CodecError::Bound)?;
    let directory =
        SectionDirectory::build(required, frames, length).map_err(|_| CodecError::Resolution)?;
    write_directory_header(&directory, &mut file)?;
    Ok((directory, file))
}

fn append_section(
    file: &mut Vec<u8>,
    kind: SectionKind,
    count: u32,
    bytes: &[u8],
) -> Result<SectionFrame, CodecError> {
    if u64::try_from(bytes.len()).map_err(|_| CodecError::Bound)? > MAX_SECTION_BYTES {
        return Err(CodecError::Bound);
    }
    let start = file.len();
    file.try_reserve(bytes.len())
        .map_err(|_| CodecError::Bound)?;
    file.extend_from_slice(bytes);
    section_frame(kind, count, start, file)
}

fn section_frame(
    kind: SectionKind,
    count: u32,
    start: usize,
    file: &[u8],
) -> Result<SectionFrame, CodecError> {
    let bytes = file.get(start..).ok_or(CodecError::Bound)?;
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(start).map_err(|_| CodecError::Bound)?,
        length: u64::try_from(bytes.len()).map_err(|_| CodecError::Bound)?,
        digest: Sha256::digest(bytes).into(),
    })
}

pub(crate) fn write_directory_header(
    directory: &SectionDirectory,
    file: &mut [u8],
) -> Result<(), CodecError> {
    let header = directory.encode().map_err(|_| CodecError::Encode)?;
    file.get_mut(..header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&header);
    Ok(())
}

pub(crate) fn endpoint_evidence<'a>(
    observation: &'a Observation,
    contexts: &'a [BoundContext<'a>],
) -> EndpointEvidence<'a> {
    EndpointEvidence::new(observation, contexts)
}

use super::super::super::{
    s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind},
    s06::{AuthorityScope, AuthoritySnapshot, RecordOutcome},
};
use super::{CodecError, EndpointEvidence, EndpointEvidenceSet, ReferenceSection, VERSION};
use minicbor::Encoder;
use sha2::{Digest, Sha256};

const RECORDS: u8 = 1 << 6;
const AUTHORITY: u8 = 1 << 5;
const EDGES: u8 = 1 << 4;
const PAYLOAD_OFFSET: usize = 144;

pub(super) fn current_authority(
    entries: &[EndpointEvidence<'_>],
) -> Result<AuthoritySnapshot, CodecError> {
    let resource_count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    let sweep = [1; 16];
    Ok(AuthoritySnapshot {
        resource_count,
        scopes: vec![AuthorityScope {
            outcome: RecordOutcome::Complete,
            members: (0..resource_count).collect(),
            selected_prefixes: Vec::new(),
            generation: 1,
            authority_generation: 1,
            observed_sweep_ids: vec![sweep],
            completed_sweep_ids: vec![sweep],
            missing_complete: 0,
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    })
}

pub(super) fn committed_records(
    entries: &[EndpointEvidence<'_>],
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    committed_snapshot(entries, &current_authority(entries)?, None)
}

pub(super) fn committed_snapshot(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot,
    edges: Option<&ReferenceSection<'_>>,
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    let mut file = vec![0; PAYLOAD_OFFSET];
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut Encoder::new(&mut file),
    )?;
    let records = frame(SectionKind::Records, entries.len(), PAYLOAD_OFFSET, &file)?;
    let mut required = RECORDS | AUTHORITY;
    let mut frames = Vec::with_capacity(3);
    frames.push(records);
    if let Some(edges) = edges {
        let offset = file.len();
        edges.encode(&mut Encoder::new(&mut file))?;
        frames.push(frame(
            SectionKind::Edges,
            edges.entries().len(),
            offset,
            &file,
        )?);
        required |= EDGES;
    }
    let offset = file.len();
    file.append(&mut authority.encode().map_err(|_| CodecError::Encode)?);
    frames.push(frame(
        SectionKind::Authority,
        authority.scopes.len(),
        offset,
        &file,
    )?);
    let directory = SectionDirectory::build(required, frames, to_u64(file.len())?)
        .map_err(|_| CodecError::Resolution)?;
    let header = directory.encode().map_err(|_| CodecError::Encode)?;
    file.get_mut(..header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn frame(
    kind: SectionKind,
    count: usize,
    offset: usize,
    file: &[u8],
) -> Result<SectionFrame, CodecError> {
    let payload = file.get(offset..).ok_or(CodecError::Bound)?;
    Ok(SectionFrame {
        kind,
        version: VERSION,
        codec: SectionCodec::Cbor,
        count: u32::try_from(count).map_err(|_| CodecError::Bound)?,
        offset: to_u64(offset)?,
        length: to_u64(payload.len())?,
        digest: Sha256::digest(payload).into(),
    })
}

fn to_u64(value: usize) -> Result<u64, CodecError> {
    u64::try_from(value).map_err(|_| CodecError::Bound)
}

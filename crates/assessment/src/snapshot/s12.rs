use super::SnapshotIdentity;
use super::s01::{DirectoryError, SectionCodec, SectionDirectory, SectionFrame, SectionKind};
use super::s08::PublishError;
use sha2::{Digest, Sha256};
use std::path::Path;

#[cfg(test)]
mod tests;

#[path = "s12/decision.rs"]
mod decision;

pub use decision::{
    PublishDecision, Refusal, Section, SectionOutcome, SnapshotSections, decide_publication,
};

const ALL_SECTIONS: [Section; 7] = [
    Section::InventoryKeys,
    Section::TagCoverage,
    Section::Authority,
    Section::Scope,
    Section::Edge,
    Section::Retirement,
    Section::Durability,
];

impl Section {
    #[must_use]
    pub const fn kind(self) -> SectionKind {
        match self {
            Self::InventoryKeys => SectionKind::Records,
            Self::TagCoverage => SectionKind::Tags,
            Self::Authority => SectionKind::Authority,
            Self::Scope => SectionKind::Sweep,
            Self::Edge => SectionKind::Edges,
            Self::Retirement => SectionKind::History,
            Self::Durability => SectionKind::Identity,
        }
    }
}

#[derive(Debug)]
pub enum SectionRead {
    Read {
        payload: Vec<u8>,
        sql_rows: u64,
        reopened_rows: u64,
    },
    Failed,
    Unknown,
}

pub trait SectionSource {
    fn read(&mut self, section: Section) -> SectionRead;
}

#[derive(Debug)]
pub enum ComposeError {
    Refused(Refusal),
    Layout(DirectoryError),
    Publish(PublishError),
}

pub fn compose_and_publish<S: SectionSource>(
    identity: &SnapshotIdentity<'_>,
    destination: &Path,
    source: &mut S,
) -> Result<(), ComposeError> {
    let mut outcomes = [SectionOutcome::Unknown; 7];
    let mut payloads: Vec<(SectionKind, u32, Vec<u8>)> = Vec::with_capacity(7);
    for (slot, section) in outcomes.iter_mut().zip(ALL_SECTIONS) {
        match source.read(section) {
            SectionRead::Read {
                payload,
                sql_rows,
                reopened_rows,
            } => {
                *slot = SectionOutcome::Verified {
                    sql_rows,
                    reopened_rows,
                };
                let count = u32::try_from(reopened_rows)
                    .map_err(|_| ComposeError::Layout(DirectoryError::InvalidCount))?;
                payloads.push((section.kind(), count, payload));
            }
            SectionRead::Failed => *slot = SectionOutcome::Failed,
            SectionRead::Unknown => *slot = SectionOutcome::Unknown,
        }
    }
    let sections = SnapshotSections {
        inventory_keys: outcomes[0],
        tag_coverage: outcomes[1],
        authority: outcomes[2],
        scope: outcomes[3],
        edge: outcomes[4],
        retirement: outcomes[5],
        durability: outcomes[6],
    };
    match decide_publication(&sections) {
        PublishDecision::ReplaceFile => {}
        PublishDecision::KeepPreviousFile(refusal) => {
            return Err(ComposeError::Refused(refusal));
        }
    }
    let (stream, directory_length) = seal(&payloads).map_err(ComposeError::Layout)?;
    identity
        .publish(destination, &stream, directory_length)
        .map_err(ComposeError::Publish)?;
    Ok(())
}

const SEAL_HEADER_BOUND: u64 = 128;
const SEAL_FRAME_BOUND: u64 = 64;
const SEAL_MAX_PASSES: usize = 4;

fn seal(payloads: &[(SectionKind, u32, Vec<u8>)]) -> Result<(Vec<u8>, usize), DirectoryError> {
    seal_with_budget(payloads, SEAL_MAX_PASSES)
}

fn seal_with_budget(
    payloads: &[(SectionKind, u32, Vec<u8>)],
    passes: usize,
) -> Result<(Vec<u8>, usize), DirectoryError> {
    let frames_len = u64::try_from(payloads.len()).map_err(|_| DirectoryError::SizeLimit)?;
    let mut offset = SEAL_FRAME_BOUND
        .checked_mul(frames_len)
        .and_then(|bound| bound.checked_add(SEAL_HEADER_BOUND))
        .ok_or(DirectoryError::SizeLimit)?;
    for _ in 0..passes {
        let mut end = offset;
        let mut required = 0_u8;
        let mut frames = Vec::with_capacity(payloads.len());
        for (kind, count, payload) in payloads {
            let length = u64::try_from(payload.len()).map_err(|_| DirectoryError::SizeLimit)?;
            frames.push(SectionFrame {
                kind: *kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count: *count,
                offset: end,
                length,
                digest: Sha256::digest(payload).into(),
            });
            end = end.checked_add(length).ok_or(DirectoryError::SizeLimit)?;
            required |= kind.bit();
        }
        let directory = SectionDirectory::build(required, frames, end)?;
        let bytes = directory.encode()?;
        let header = u64::try_from(bytes.len()).map_err(|_| DirectoryError::SizeLimit)?;
        if let Some(sealed) = assemble_sealed(bytes, header, offset, payloads)? {
            return Ok(sealed);
        }
        offset = header;
    }
    Err(DirectoryError::Encode)
}

fn assemble_sealed(
    mut bytes: Vec<u8>,
    header: u64,
    offset: u64,
    payloads: &[(SectionKind, u32, Vec<u8>)],
) -> Result<Option<(Vec<u8>, usize)>, DirectoryError> {
    if header != offset {
        return Ok(None);
    }
    for (_, _, payload) in payloads {
        bytes.extend_from_slice(payload);
    }
    let length = usize::try_from(header).map_err(|_| DirectoryError::SizeLimit)?;
    Ok(Some((bytes, length)))
}

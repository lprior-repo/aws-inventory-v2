use super::SnapshotIdentity;
use super::s01::{DirectoryError, SectionCodec, SectionDirectory, SectionFrame, SectionKind};
use super::s08::{Admission, PublishError};
use sha2::{Digest, Sha256};
use std::path::Path;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    InventoryKeys,
    TagCoverage,
    Authority,
    Scope,
    Edge,
    Retirement,
    Durability,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionOutcome {
    Verified { sql_rows: u64, reopened_rows: u64 },
    Failed,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotSections {
    pub inventory_keys: SectionOutcome,
    pub tag_coverage: SectionOutcome,
    pub authority: SectionOutcome,
    pub scope: SectionOutcome,
    pub edge: SectionOutcome,
    pub retirement: SectionOutcome,
    pub durability: SectionOutcome,
}

impl SnapshotSections {
    pub fn ordered(&self) -> [(Section, SectionOutcome); 7] {
        [
            (Section::InventoryKeys, self.inventory_keys),
            (Section::TagCoverage, self.tag_coverage),
            (Section::Authority, self.authority),
            (Section::Scope, self.scope),
            (Section::Edge, self.edge),
            (Section::Retirement, self.retirement),
            (Section::Durability, self.durability),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    SectionFailed(Section),
    SectionUnverified(Section),
    ReopenMismatch {
        section: Section,
        sql_rows: u64,
        reopened_rows: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishDecision {
    ReplaceFile,
    KeepPreviousFile(Refusal),
}

pub fn decide_publication(sections: &SnapshotSections) -> PublishDecision {
    match sections
        .ordered()
        .into_iter()
        .find_map(|(section, outcome)| refusal(section, outcome))
    {
        None => PublishDecision::ReplaceFile,
        Some(refusal) => PublishDecision::KeepPreviousFile(refusal),
    }
}

fn refusal(section: Section, outcome: SectionOutcome) -> Option<Refusal> {
    match outcome {
        SectionOutcome::Failed => Some(Refusal::SectionFailed(section)),
        SectionOutcome::Unknown => Some(Refusal::SectionUnverified(section)),
        SectionOutcome::Verified {
            sql_rows,
            reopened_rows,
        } if sql_rows != reopened_rows => Some(Refusal::ReopenMismatch {
            section,
            sql_rows,
            reopened_rows,
        }),
        SectionOutcome::Verified { .. } => None,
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
        .publish_new(destination, &stream, directory_length, |_| {
            Admission::<()>::Publish
        })
        .map_err(ComposeError::Publish)?;
    Ok(())
}

const SEAL_HEADER_BOUND: u64 = 128;
const SEAL_FRAME_BOUND: u64 = 64;
const SEAL_MAX_PASSES: usize = 4;

fn seal(payloads: &[(SectionKind, u32, Vec<u8>)]) -> Result<(Vec<u8>, usize), DirectoryError> {
    let frames_len = u64::try_from(payloads.len()).map_err(|_| DirectoryError::SizeLimit)?;
    let mut offset = SEAL_FRAME_BOUND
        .checked_mul(frames_len)
        .and_then(|bound| bound.checked_add(SEAL_HEADER_BOUND))
        .ok_or(DirectoryError::SizeLimit)?;
    for _ in 0..SEAL_MAX_PASSES {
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
        let mut bytes = directory.encode()?;
        let header = u64::try_from(bytes.len()).map_err(|_| DirectoryError::SizeLimit)?;
        if header == offset {
            for (_, _, payload) in payloads {
                bytes.extend_from_slice(payload);
            }
            let length = usize::try_from(header).map_err(|_| DirectoryError::SizeLimit)?;
            return Ok((bytes, length));
        }
        offset = header;
    }
    Err(DirectoryError::InvalidBitmap)
}

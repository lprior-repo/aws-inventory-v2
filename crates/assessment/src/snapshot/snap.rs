use super::{
    SnapshotIdentity, s01, s01::VerifiedSection, s04::TagHistory, s05, s07::FrameValidationError,
    s08,
};

mod decision;
#[cfg(kani)]
mod proofs;

const SNAPSHOT_MAJOR: u16 = 1;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error("snapshot file exceeds the size limit")]
    FileSize,
    #[error("snapshot section exceeds the size limit")]
    SectionSize,
    #[error("snapshot section range is invalid")]
    SectionRange,
    #[error("snapshot does not contain the complete required section set")]
    Incomplete,
    #[error(transparent)]
    Payload(#[from] FrameValidationError),
    #[error(transparent)]
    Directory(#[from] s01::DirectoryError),
    #[error(transparent)]
    Identity(#[from] super::IdentityMismatch),
    #[error(transparent)]
    Tags(#[from] super::s04::TagCodecError),
}

#[derive(Debug, PartialEq, Eq)]
pub struct SnapshotManifest<'snapshot, 'file> {
    pub major: u16,
    pub identity: SnapshotIdentity<'file>,
    pub finished_at_ms: i64,
    pub frames: &'snapshot [s01::SectionFrame],
}

#[derive(Debug)]
pub struct Snapshot<'a> {
    directory: s01::SectionDirectory,
    identity: SnapshotIdentity<'a>,
    finished_at_ms: i64,
    sections: [Option<VerifiedSection<'a>>; 7],
}

impl<'a> Snapshot<'a> {
    pub fn manifest(&self) -> SnapshotManifest<'_, 'a> {
        SnapshotManifest {
            major: SNAPSHOT_MAJOR,
            identity: SnapshotIdentity {
                partition: self.identity.partition,
                catalog_digest: self.identity.catalog_digest,
            },
            finished_at_ms: self.finished_at_ms,
            frames: self.directory.frames(),
        }
    }

    pub fn identity(&self) -> &SnapshotIdentity<'a> {
        &self.identity
    }

    pub fn finished_at_ms(&self) -> i64 {
        self.finished_at_ms
    }

    pub fn section(&self, kind: s01::SectionKind) -> Option<VerifiedSection<'a>> {
        self.sections
            .get(usize::from(kind.byte()))
            .copied()
            .flatten()
    }

    pub fn tag_histories(
        &self,
    ) -> Result<impl Iterator<Item = Result<TagHistory<'a>, SnapshotError>> + use<'a>, SnapshotError>
    {
        let section = self
            .section(s01::SectionKind::Tags)
            .ok_or(SnapshotError::Incomplete)?;
        let mut decoder = minicbor::Decoder::new(section.bytes);
        decoder
            .array()
            .map_err(|_| FrameValidationError::InvalidPayload)?;
        Ok((0..section.frame.count).map(move |_| {
            let bytes = decoder
                .bytes()
                .map_err(|_| FrameValidationError::InvalidPayload)?;
            Ok(TagHistory::decode(bytes)?)
        }))
    }
}

pub fn open<'a>(
    expected: &SnapshotIdentity<'_>,
    file: &'a [u8],
) -> Result<Snapshot<'a>, SnapshotError> {
    let file_length = u64::try_from(file.len()).map_err(|_| SnapshotError::FileSize)?;
    admit_file_length(file_length)?;
    preflight_directory_frames(file)?;
    let directory = s01::SectionDirectory::from_file(file)?;
    validate_required_sections(&directory, file_length)?;
    let identity_section = directory.verify(s01::SectionKind::Identity, file)?;
    if identity_section.frame.count != 1 {
        return Err(FrameValidationError::InvalidCount.into());
    }
    let identity = s08::validate_identity(identity_section.bytes)?;
    let partition_matches = expected.partition == identity.partition;
    let catalog_matches = expected.catalog_digest == identity.catalog_digest;
    if !decision::interpretation_admitted(SNAPSHOT_MAJOR, partition_matches, catalog_matches) {
        return Err(super::IdentityMismatch {
            major: SNAPSHOT_MAJOR,
            partition_matches,
            catalog_matches,
        }
        .into());
    }
    let sweep = directory.verify(s01::SectionKind::Sweep, file)?;
    let finished_at_ms = s08::validate_sweep(sweep, identity.partition)?;
    let mut sections = [None; 7];
    for frame in directory.frames() {
        let section = match frame.kind {
            s01::SectionKind::Identity => identity_section,
            s01::SectionKind::Sweep => sweep,
            kind => {
                let section = directory.verify(kind, file)?;
                if kind == s01::SectionKind::Records {
                    s05::validate_records(section.bytes, frame.count, |region| {
                        s08::validate_region(identity.partition, region).is_ok()
                    })
                    .map_err(|_| FrameValidationError::InvalidPayload)?;
                } else {
                    s08::validate_typed_section(section, identity.partition)?;
                }
                section
            }
        };
        let slot = sections
            .get_mut(usize::from(frame.kind.byte()))
            .ok_or(SnapshotError::Incomplete)?;
        *slot = Some(section);
    }
    Ok(Snapshot {
        directory,
        identity,
        finished_at_ms,
        sections,
    })
}

fn preflight_directory_frames(file: &[u8]) -> Result<(), SnapshotError> {
    let mut decoder = minicbor::Decoder::new(file);
    if !matches!(decoder.array(), Ok(Some(4))) || !matches!(decoder.u8(), Ok(1)) {
        return Ok(());
    }
    if decoder.u8().is_err() {
        return Ok(());
    }
    let count = match decoder.u8() {
        Ok(count) if usize::from(count) <= s01::MAX_SECTIONS => u64::from(count),
        _ => return Ok(()),
    };
    if decoder.array().ok().flatten() != Some(count) {
        return Ok(());
    }
    for _ in 0..count {
        if !matches!(decoder.array(), Ok(Some(7))) {
            return Ok(());
        }
        if decoder.u8().is_err()
            || decoder.u8().is_err()
            || decoder.u8().is_err()
            || decoder.u32().is_err()
            || decoder.u64().is_err()
        {
            return Ok(());
        }
        let length = match decoder.u64() {
            Ok(length) => length,
            Err(_) => return Ok(()),
        };
        if length > s01::MAX_SECTION_BYTES {
            return Err(SnapshotError::SectionSize);
        }
        if !matches!(decoder.bytes(), Ok(digest) if digest.len() == 32) {
            return Ok(());
        }
    }
    Ok(())
}

fn validate_required_sections(
    directory: &s01::SectionDirectory,
    file_length: u64,
) -> Result<(), SnapshotError> {
    let frames = directory.frames();
    let seen = frames
        .iter()
        .fold(0_u8, |bitmap, frame| bitmap | frame.kind.bit());
    if !decision::required_sections_admitted(directory.required_bitmap(), frames.len(), seen) {
        return Err(SnapshotError::Incomplete);
    }
    for frame in frames {
        preflight_frame(frame, file_length)?;
    }
    if frames
        .last()
        .and_then(|frame| frame.offset.checked_add(frame.length))
        != Some(file_length)
    {
        return Err(FrameValidationError::LengthMismatch.into());
    }
    Ok(())
}

fn admit_file_length(file_length: u64) -> Result<(), SnapshotError> {
    if decision::file_size_admitted(file_length) {
        Ok(())
    } else {
        Err(SnapshotError::FileSize)
    }
}

fn preflight_frame(frame: &s01::SectionFrame, file_length: u64) -> Result<(), SnapshotError> {
    if !decision::section_size_admitted(frame.length) {
        return Err(SnapshotError::SectionSize);
    }
    if !decision::range_admitted(frame.offset, frame.length, file_length) {
        return Err(SnapshotError::SectionRange);
    }
    Ok(())
}

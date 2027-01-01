use super::s01::{
    DirectoryError, MAX_FILE_BYTES, SectionDirectory, SectionFrame, SectionKind, VerifiedSection,
};
use sha2::{Digest, Sha256};

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrameValidationError {
    #[error("snapshot section count exceeds bound")]
    TooManySections,
    #[error("unsupported snapshot frame version {0}")]
    Version(u8),
    #[error("invalid snapshot frame record count")]
    InvalidCount,
    #[error("invalid reference outcome in snapshot edge section")]
    InvalidReferences,
    #[error("invalid typed snapshot payload")]
    InvalidPayload,
    #[error("required unknown snapshot extension is unsupported")]
    RequiredUnknown,
    #[error("snapshot section exceeds the bounded length")]
    SizeLimit,
    #[error("duplicate snapshot section kind")]
    DuplicateSection,
    #[error("snapshot frame offset arithmetic overflow")]
    ArithmeticOverflow,
    #[error("snapshot frames overlap or are out of order")]
    Overlap,
    #[error("snapshot frame is out of stream bounds")]
    OutOfBounds,
    #[error("snapshot stream length does not match the directory")]
    LengthMismatch,
    #[error("required snapshot section is missing")]
    MissingRequired,
    #[error("snapshot section digest mismatch")]
    DigestMismatch,
    #[error("invalid snapshot directory state")]
    InvalidDirectory,
}

impl From<DirectoryError> for FrameValidationError {
    fn from(error: DirectoryError) -> Self {
        match error {
            DirectoryError::Malformed
            | DirectoryError::TrailingBytes
            | DirectoryError::UnknownKind(_)
            | DirectoryError::UnknownCodec(_) => Self::InvalidDirectory,
            DirectoryError::Version(version) => Self::Version(version),
            DirectoryError::TooManySections => Self::TooManySections,
            DirectoryError::InvalidBitmap => Self::InvalidDirectory,
            DirectoryError::DuplicateKind => Self::DuplicateSection,
            DirectoryError::InvalidCount => Self::InvalidCount,
            DirectoryError::SizeLimit => Self::SizeLimit,
            DirectoryError::ArithmeticOverflow => Self::ArithmeticOverflow,
            DirectoryError::OutOfBounds => Self::OutOfBounds,
            DirectoryError::Overlap | DirectoryError::NotAdjacent => Self::Overlap,
            DirectoryError::LengthMismatch => Self::LengthMismatch,
            DirectoryError::MissingSection => Self::MissingRequired,
            DirectoryError::DigestMismatch => Self::DigestMismatch,
            DirectoryError::Allocation | DirectoryError::Encode => Self::InvalidDirectory,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidatedSnapshot<'a> {
    directory: &'a SectionDirectory,
    stream: &'a [u8],
}

impl<'a> ValidatedSnapshot<'a> {
    pub fn validate(
        directory: &'a SectionDirectory,
        stream: &'a [u8],
    ) -> Result<Self, FrameValidationError> {
        validate_frames(
            directory.required_bitmap(),
            directory.frames(),
            directory.file_length(),
            stream,
        )?;
        Ok(Self { directory, stream })
    }

    #[must_use]
    pub fn directory(&self) -> &'a SectionDirectory {
        self.directory
    }

    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.stream
    }

    #[must_use]
    pub fn required_bitmap(&self) -> u8 {
        self.directory.required_bitmap()
    }

    #[must_use]
    pub fn section(&self, kind: SectionKind) -> Option<VerifiedSection<'a>> {
        find_section(self.directory, self.stream, kind)
    }

    pub fn sections(&self) -> impl Iterator<Item = VerifiedSection<'a>> + '_ {
        self.directory
            .frames()
            .iter()
            .filter_map(|frame| self.verified(frame))
    }

    fn verified(&self, frame: &SectionFrame) -> Option<VerifiedSection<'a>> {
        let Ok(bytes) = frame_bytes(frame, self.stream) else {
            return None;
        };
        Some(VerifiedSection {
            frame: *frame,
            bytes,
        })
    }
}

pub fn read_section(
    stream: &[u8],
    directory_length: usize,
    kind: SectionKind,
) -> Result<VerifiedSection<'_>, FrameValidationError> {
    let length = u64::try_from(stream.len()).map_err(|_| FrameValidationError::SizeLimit)?;
    let encoded = stream
        .get(..directory_length)
        .ok_or(FrameValidationError::OutOfBounds)?;
    let directory = SectionDirectory::decode(encoded, length)?;
    ValidatedSnapshot::validate(&directory, stream)?;
    find_section(&directory, stream, kind).ok_or(FrameValidationError::MissingRequired)
}

fn find_section<'file>(
    directory: &SectionDirectory,
    stream: &'file [u8],
    kind: SectionKind,
) -> Option<VerifiedSection<'file>> {
    let frame = *directory.frames().iter().find(|frame| frame.kind == kind)?;
    let bytes = frame_bytes(&frame, stream).ok()?;
    Some(VerifiedSection { frame, bytes })
}

pub fn validate_frames(
    required_bitmap: u8,
    frames: &[SectionFrame],
    file_length: u64,
    stream: &[u8],
) -> Result<(), FrameValidationError> {
    let stream_length = u64::try_from(stream.len()).map_err(|_| FrameValidationError::SizeLimit)?;
    if stream_length > MAX_FILE_BYTES {
        return Err(FrameValidationError::SizeLimit);
    }
    validate_declared_layout(required_bitmap, frames, file_length, stream_length)?;
    for frame in frames {
        let bytes = frame_bytes(frame, stream)?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if digest != frame.digest {
            return Err(FrameValidationError::DigestMismatch);
        }
    }
    Ok(())
}

fn frame_bytes<'a>(
    frame: &SectionFrame,
    stream: &'a [u8],
) -> Result<&'a [u8], FrameValidationError> {
    let start = usize::try_from(frame.offset).map_err(|_| FrameValidationError::OutOfBounds)?;
    let length = usize::try_from(frame.length).map_err(|_| FrameValidationError::OutOfBounds)?;
    let end = start
        .checked_add(length)
        .ok_or(FrameValidationError::ArithmeticOverflow)?;
    stream
        .get(start..end)
        .ok_or(FrameValidationError::OutOfBounds)
}

fn validate_declared_layout(
    required_bitmap: u8,
    frames: &[SectionFrame],
    file_length: u64,
    stream_length: u64,
) -> Result<(), FrameValidationError> {
    if !decision::section_count_valid(frames.len()) {
        return Err(FrameValidationError::TooManySections);
    }
    let mut seen = 0_u8;
    let mut previous_end = 0_u64;
    for frame in frames {
        let bit = frame.kind.bit();
        if decision::duplicate_seen(seen, bit) {
            return Err(FrameValidationError::DuplicateSection);
        }
        seen |= bit;
        if !decision::version_valid(frame.version) {
            return Err(FrameValidationError::Version(frame.version));
        }
        if !decision::record_count_valid(frame.count) {
            return Err(FrameValidationError::InvalidCount);
        }
        let reserved = frame.kind == SectionKind::Reserved;
        if decision::required_unknown_extension(reserved, required_bitmap) {
            return Err(FrameValidationError::RequiredUnknown);
        }
        if !decision::section_length_valid(frame.length) {
            return Err(FrameValidationError::SizeLimit);
        }
        let end = decision::range_end(frame.offset, frame.length)
            .ok_or(FrameValidationError::ArithmeticOverflow)?;
        if !decision::ordered(frame.offset, previous_end) {
            return Err(FrameValidationError::Overlap);
        }
        previous_end = end;
    }
    if !decision::stream_complete(previous_end, file_length, stream_length) {
        return Err(if previous_end > stream_length {
            FrameValidationError::OutOfBounds
        } else {
            FrameValidationError::LengthMismatch
        });
    }
    if decision::missing_required(required_bitmap, seen) {
        return Err(FrameValidationError::MissingRequired);
    }
    Ok(())
}

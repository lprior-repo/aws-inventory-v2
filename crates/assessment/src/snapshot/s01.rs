use sha2::{Digest, Sha256};
use std::convert::Infallible;

mod decision;

pub const MAX_SECTIONS: usize = 8;
pub const MAX_SECTION_BYTES: u64 = 67_108_864;
pub const MAX_FILE_BYTES: u64 = 268_435_456;
pub const MAX_RECORDS: u32 = 1_000_000;
const DIRECTORY_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SectionKind {
    Identity = 0,
    Sweep = 1,
    History = 2,
    Tags = 3,
    Edges = 4,
    Authority = 5,
    Records = 6,
    Reserved = 7,
}

impl SectionKind {
    pub(super) fn from_byte(value: u8) -> Result<Self, DirectoryError> {
        match value {
            0 => Ok(Self::Identity),
            1 => Ok(Self::Sweep),
            2 => Ok(Self::History),
            3 => Ok(Self::Tags),
            4 => Ok(Self::Edges),
            5 => Ok(Self::Authority),
            6 => Ok(Self::Records),
            7 => Ok(Self::Reserved),
            _ => Err(DirectoryError::UnknownKind(value)),
        }
    }

    pub(crate) const fn byte(self) -> u8 {
        match self {
            Self::Identity => 0,
            Self::Sweep => 1,
            Self::History => 2,
            Self::Tags => 3,
            Self::Edges => 4,
            Self::Authority => 5,
            Self::Records => 6,
            Self::Reserved => 7,
        }
    }

    pub(super) const fn bit(self) -> u8 {
        1_u8 << self.byte()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionCodec {
    Cbor,
}

impl SectionCodec {
    fn from_byte(value: u8) -> Result<Self, DirectoryError> {
        match value {
            1 => Ok(Self::Cbor),
            _ => Err(DirectoryError::UnknownCodec(value)),
        }
    }

    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::Cbor => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionFrame {
    pub kind: SectionKind,
    pub version: u8,
    pub codec: SectionCodec,
    pub count: u32,
    pub offset: u64,
    pub length: u64,
    pub digest: [u8; 32],
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DirectoryError {
    #[error("invalid CBOR directory")]
    Malformed,
    #[error("trailing directory bytes")]
    TrailingBytes,
    #[error("unsupported directory version {0}")]
    Version(u8),
    #[error("unknown section kind {0}")]
    UnknownKind(u8),
    #[error("unknown section codec {0}")]
    UnknownCodec(u8),
    #[error("section count exceeds bound")]
    TooManySections,
    #[error("invalid required-section bitmap")]
    InvalidBitmap,
    #[error("duplicate section kind")]
    DuplicateKind,
    #[error("invalid record count")]
    InvalidCount,
    #[error("invalid file or section size")]
    SizeLimit,
    #[error("section offset arithmetic overflow")]
    ArithmeticOverflow,
    #[error("section is out of bounds")]
    OutOfBounds,
    #[error("sections overlap or are not in directory order")]
    Overlap,
    #[error("sections are not adjacent")]
    NotAdjacent,
    #[error("section byte length does not match frame")]
    LengthMismatch,
    #[error("section is absent from the directory")]
    MissingSection,
    #[error("section digest mismatch")]
    DigestMismatch,
    #[error("allocation failed")]
    Allocation,
    #[error("CBOR encoding failed")]
    Encode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionDirectory {
    required_bitmap: u8,
    frames: Vec<SectionFrame>,
    file_length: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerifiedSection<'a> {
    pub frame: SectionFrame,
    pub bytes: &'a [u8],
}

impl SectionDirectory {
    pub fn decode(encoded: &[u8], file_length: u64) -> Result<Self, DirectoryError> {
        Self::parse(encoded, file_length, true)
    }

    pub(super) fn from_file(file: &[u8]) -> Result<Self, DirectoryError> {
        let length = u64::try_from(file.len()).map_err(|_| DirectoryError::SizeLimit)?;
        Self::decode_prefix(file, length)
    }

    pub(super) fn decode_prefix(prefix: &[u8], file_length: u64) -> Result<Self, DirectoryError> {
        Self::parse(prefix, file_length, false)
    }

    fn parse(encoded: &[u8], file_length: u64, exact: bool) -> Result<Self, DirectoryError> {
        if file_length > MAX_FILE_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
        let mut decoder = minicbor::Decoder::new(encoded);
        let (required_bitmap, frames, seen) = decode_frames(&mut decoder)?;
        if exact && decoder.position() != encoded.len() {
            return Err(DirectoryError::TrailingBytes);
        }
        if required_bitmap & !seen != 0 {
            return Err(DirectoryError::InvalidBitmap);
        }
        let directory = Self {
            required_bitmap,
            frames,
            file_length,
        };
        let encoded_length =
            u64::try_from(decoder.position()).map_err(|_| DirectoryError::SizeLimit)?;
        directory.validate_ranges(encoded_length)?;
        Ok(directory)
    }
}

fn decode_frames(
    decoder: &mut minicbor::Decoder<'_>,
) -> Result<(u8, Vec<SectionFrame>, u8), DirectoryError> {
    if decoder.array().map_err(|_| DirectoryError::Malformed)? != Some(4) {
        return Err(DirectoryError::Malformed);
    }
    let version = decoder.u8().map_err(|_| DirectoryError::Malformed)?;
    if version != DIRECTORY_VERSION {
        return Err(DirectoryError::Version(version));
    }
    let required = decoder.u8().map_err(|_| DirectoryError::Malformed)?;
    let count = usize::from(decoder.u8().map_err(|_| DirectoryError::Malformed)?);
    if count > MAX_SECTIONS {
        return Err(DirectoryError::TooManySections);
    }
    if decoder.array().map_err(|_| DirectoryError::Malformed)?
        != Some(u64::try_from(count).map_err(|_| DirectoryError::TooManySections)?)
    {
        return Err(DirectoryError::Malformed);
    }
    let mut frames = Vec::new();
    frames
        .try_reserve_exact(count)
        .map_err(|_| DirectoryError::Allocation)?;
    let mut seen = 0_u8;
    for _ in 0..count {
        frames.push(decode_frame(decoder, &mut seen)?);
    }
    Ok((required, frames, seen))
}

fn decode_frame(
    decoder: &mut minicbor::Decoder<'_>,
    seen: &mut u8,
) -> Result<SectionFrame, DirectoryError> {
    if decoder.array().map_err(|_| DirectoryError::Malformed)? != Some(7) {
        return Err(DirectoryError::Malformed);
    }
    let kind = SectionKind::from_byte(decoder.u8().map_err(|_| DirectoryError::Malformed)?)?;
    let version = decoder.u8().map_err(|_| DirectoryError::Malformed)?;
    if version != DIRECTORY_VERSION {
        return Err(DirectoryError::Version(version));
    }
    let bit = kind.bit();
    if *seen & bit != 0 {
        return Err(DirectoryError::DuplicateKind);
    }
    *seen |= bit;
    let codec = SectionCodec::from_byte(decoder.u8().map_err(|_| DirectoryError::Malformed)?)?;
    let count = decoder.u32().map_err(|_| DirectoryError::Malformed)?;
    let offset = decoder.u64().map_err(|_| DirectoryError::Malformed)?;
    let length = decoder.u64().map_err(|_| DirectoryError::Malformed)?;
    let digest: [u8; 32] = decoder
        .bytes()
        .map_err(|_| DirectoryError::Malformed)?
        .try_into()
        .map_err(|_| DirectoryError::Malformed)?;
    if count > MAX_RECORDS {
        return Err(DirectoryError::InvalidCount);
    }
    if length > MAX_SECTION_BYTES {
        return Err(DirectoryError::SizeLimit);
    }
    Ok(SectionFrame {
        kind,
        version,
        codec,
        count,
        offset,
        length,
        digest,
    })
}

impl SectionDirectory {
    fn validate_ranges(&self, directory_length: u64) -> Result<(), DirectoryError> {
        if directory_length > self.file_length {
            return Err(DirectoryError::OutOfBounds);
        }
        let mut previous_end = directory_length;
        for frame in &self.frames {
            let end = decision::range_end(frame.offset, frame.length)
                .ok_or(DirectoryError::ArithmeticOverflow)?;
            if !decision::range_valid(frame.offset, end, previous_end, self.file_length) {
                if frame.offset < previous_end {
                    return Err(DirectoryError::Overlap);
                }
                return Err(DirectoryError::OutOfBounds);
            }
            previous_end = end;
        }
        Ok(())
    }

    pub fn build(
        required_bitmap: u8,
        frames: Vec<SectionFrame>,
        file_length: u64,
    ) -> Result<Self, DirectoryError> {
        if frames.len() > MAX_SECTIONS {
            return Err(DirectoryError::TooManySections);
        }
        if file_length > MAX_FILE_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
        let mut seen = 0_u8;
        for frame in &frames {
            let bit = frame.kind.bit();
            if seen & bit != 0 {
                return Err(DirectoryError::DuplicateKind);
            }
            seen |= bit;
            if frame.version != DIRECTORY_VERSION {
                return Err(DirectoryError::Version(frame.version));
            }
            if frame.count > MAX_RECORDS {
                return Err(DirectoryError::InvalidCount);
            }
            if frame.length > MAX_SECTION_BYTES {
                return Err(DirectoryError::SizeLimit);
            }
        }
        if required_bitmap & !seen != 0 {
            return Err(DirectoryError::InvalidBitmap);
        }
        let directory = Self {
            required_bitmap,
            frames,
            file_length,
        };
        let encoded_length =
            u64::try_from(directory.encoded_length()).map_err(|_| DirectoryError::SizeLimit)?;
        directory.validate_ranges(encoded_length)?;
        Ok(directory)
    }

    pub(super) fn file_length(&self) -> u64 {
        self.file_length
    }

    pub fn required_bitmap(&self) -> u8 {
        self.required_bitmap
    }

    pub fn frames(&self) -> &[SectionFrame] {
        &self.frames
    }

    pub fn verify<'file>(
        &self,
        kind: SectionKind,
        file: &'file [u8],
    ) -> Result<VerifiedSection<'file>, DirectoryError> {
        let frame = self
            .frames
            .iter()
            .find(|frame| frame.kind == kind)
            .copied()
            .ok_or(DirectoryError::MissingSection)?;
        if u64::try_from(file.len()).map_err(|_| DirectoryError::SizeLimit)? != self.file_length {
            return Err(DirectoryError::LengthMismatch);
        }
        let start = usize::try_from(frame.offset).map_err(|_| DirectoryError::OutOfBounds)?;
        let length = usize::try_from(frame.length).map_err(|_| DirectoryError::OutOfBounds)?;
        let end = start
            .checked_add(length)
            .ok_or(DirectoryError::ArithmeticOverflow)?;
        let bytes = file.get(start..end).ok_or(DirectoryError::OutOfBounds)?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if digest != frame.digest {
            return Err(DirectoryError::DigestMismatch);
        }
        Ok(VerifiedSection { frame, bytes })
    }

    fn encoded_length(&self) -> usize {
        const HEADER_TAGS: usize = 4;
        const FRAME_TAGS_AND_DIGEST: usize = 38;
        let header = HEADER_TAGS.saturating_add(minicbor::len(self.required_bitmap));
        self.frames.iter().fold(header, |size, frame| {
            size.saturating_add(FRAME_TAGS_AND_DIGEST)
                .saturating_add(minicbor::len(frame.count))
                .saturating_add(minicbor::len(frame.offset))
                .saturating_add(minicbor::len(frame.length))
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, DirectoryError> {
        let mut output = Vec::new();
        output
            .try_reserve_exact(self.encoded_length())
            .map_err(|_| DirectoryError::Allocation)?;
        let mut encoder = minicbor::Encoder::new(&mut output);
        encoder.array(4).map_err(encode_error)?;
        encoder.u8(DIRECTORY_VERSION).map_err(encode_error)?;
        encoder.u8(self.required_bitmap).map_err(encode_error)?;
        encoder
            .u8(u8::try_from(self.frames.len()).map_err(|_| DirectoryError::TooManySections)?)
            .map_err(encode_error)?;
        encoder
            .array(u64::try_from(self.frames.len()).map_err(|_| DirectoryError::TooManySections)?)
            .map_err(encode_error)?;
        for frame in &self.frames {
            encoder.array(7).map_err(encode_error)?;
            encoder.u8(frame.kind.byte()).map_err(encode_error)?;
            encoder.u8(frame.version).map_err(encode_error)?;
            encoder.u8(frame.codec.byte()).map_err(encode_error)?;
            encoder.u32(frame.count).map_err(encode_error)?;
            encoder.u64(frame.offset).map_err(encode_error)?;
            encoder.u64(frame.length).map_err(encode_error)?;
            encoder.bytes(&frame.digest).map_err(encode_error)?;
        }
        Ok(output)
    }

    pub fn decode_adjacent<'file>(
        &self,
        first: SectionKind,
        second: SectionKind,
        file: &'file [u8],
    ) -> Result<(VerifiedSection<'file>, VerifiedSection<'file>), DirectoryError> {
        let first_verified = self.verify(first, file)?;
        let second_verified = self.verify(second, file)?;
        join_adjacent(first_verified, second_verified)
    }
}

fn join_adjacent<'file>(
    first_verified: VerifiedSection<'file>,
    second_verified: VerifiedSection<'file>,
) -> Result<(VerifiedSection<'file>, VerifiedSection<'file>), DirectoryError> {
    let end = decision::range_end(first_verified.frame.offset, first_verified.frame.length)
        .ok_or(DirectoryError::ArithmeticOverflow)?;
    if !decision::adjacent(end, second_verified.frame.offset) {
        return Err(DirectoryError::NotAdjacent);
    }
    Ok((first_verified, second_verified))
}

fn encode_error(_: minicbor::encode::Error<Infallible>) -> DirectoryError {
    DirectoryError::Encode
}

#[cfg(kani)]
mod proofs;

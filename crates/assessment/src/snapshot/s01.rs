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
    fn from_byte(value: u8) -> Result<Self, DirectoryError> {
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

    const fn byte(self) -> u8 {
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

    const fn bit(self) -> u8 {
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

    const fn byte(self) -> u8 {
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
        if file_length > MAX_FILE_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
        let mut decoder = minicbor::Decoder::new(encoded);
        let top_len = decoder.array().map_err(|_| DirectoryError::Malformed)?;
        if top_len != Some(4) {
            return Err(DirectoryError::Malformed);
        }
        let version = decoder.u8().map_err(|_| DirectoryError::Malformed)?;
        if version != DIRECTORY_VERSION {
            return Err(DirectoryError::Version(version));
        }
        let required_bitmap = decoder.u8().map_err(|_| DirectoryError::Malformed)?;
        let entry_count = usize::from(decoder.u8().map_err(|_| DirectoryError::Malformed)?);
        if entry_count > MAX_SECTIONS {
            return Err(DirectoryError::TooManySections);
        }
        let array_count = decoder.array().map_err(|_| DirectoryError::Malformed)?;
        if array_count != Some(u64::try_from(entry_count).map_err(|_| DirectoryError::TooManySections)?) {
            return Err(DirectoryError::Malformed);
        }
        let mut frames = Vec::new();
        frames.try_reserve_exact(entry_count).map_err(|_| DirectoryError::Allocation)?;
        let mut seen = 0_u8;
        for _ in 0..entry_count {
            let frame_len = decoder.array().map_err(|_| DirectoryError::Malformed)?;
            if frame_len != Some(7) {
                return Err(DirectoryError::Malformed);
            }
            let kind = SectionKind::from_byte(decoder.u8().map_err(|_| DirectoryError::Malformed)?)?;
            let version = decoder.u8().map_err(|_| DirectoryError::Malformed)?;
            if version != DIRECTORY_VERSION {
                return Err(DirectoryError::Version(version));
            }
            let kind_bit = kind.bit();
            if seen & kind_bit != 0 {
                return Err(DirectoryError::DuplicateKind);
            }
            seen |= kind_bit;
            let codec = SectionCodec::from_byte(decoder.u8().map_err(|_| DirectoryError::Malformed)?)?;
            let count = decoder.u32().map_err(|_| DirectoryError::Malformed)?;
            let offset = decoder.u64().map_err(|_| DirectoryError::Malformed)?;
            let length = decoder.u64().map_err(|_| DirectoryError::Malformed)?;
            let digest_bytes = decoder.bytes().map_err(|_| DirectoryError::Malformed)?;
            let digest: [u8; 32] = digest_bytes.try_into().map_err(|_| DirectoryError::Malformed)?;
            let frame = SectionFrame { kind, version, codec, count, offset, length, digest };
            if count > MAX_RECORDS {
                return Err(DirectoryError::InvalidCount);
            }
            if length > MAX_SECTION_BYTES {
                return Err(DirectoryError::SizeLimit);
            }
            frames.push(frame);
        }
        if decoder.position() != encoded.len() {
            return Err(DirectoryError::TrailingBytes);
        }
        if required_bitmap & !seen != 0 {
            return Err(DirectoryError::InvalidBitmap);
        }
        let directory = Self { required_bitmap, frames, file_length };
        directory.validate_ranges(u64::try_from(encoded.len()).map_err(|_| DirectoryError::SizeLimit)?)?;
        Ok(directory)
    }

    fn validate_ranges(&self, directory_length: u64) -> Result<(), DirectoryError> {
        if directory_length > self.file_length {
            return Err(DirectoryError::OutOfBounds);
        }
        let mut previous_end = directory_length;
        for frame in &self.frames {
            if !decision::range_valid(frame.offset, frame.length, previous_end, self.file_length) {
                if frame.offset.checked_add(frame.length).is_none() {
                    return Err(DirectoryError::ArithmeticOverflow);
                }
                if frame.offset < previous_end {
                    return Err(DirectoryError::Overlap);
                }
                return Err(DirectoryError::OutOfBounds);
            }
            previous_end = frame.offset.checked_add(frame.length).ok_or(DirectoryError::ArithmeticOverflow)?;
        }
        Ok(())
    }

    pub fn build(required_bitmap: u8, frames: Vec<SectionFrame>, file_length: u64) -> Result<Self, DirectoryError> {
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
        let directory = Self { required_bitmap, frames, file_length };
        let encoded_length = u64::try_from(directory.encode()?.len()).map_err(|_| DirectoryError::SizeLimit)?;
        directory.validate_ranges(encoded_length)?;
        Ok(directory)
    }

    pub fn required_bitmap(&self) -> u8 {
        self.required_bitmap
    }

    pub fn frames(&self) -> &[SectionFrame] {
        &self.frames
    }

    pub fn verify(&self, kind: SectionKind, file: &[u8]) -> Result<VerifiedSection<'_>, DirectoryError> {
        let frame = self.frames.iter().find(|frame| frame.kind == kind).copied().ok_or(DirectoryError::MissingSection)?;
        if u64::try_from(file.len()).map_err(|_| DirectoryError::SizeLimit)? != self.file_length {
            return Err(DirectoryError::LengthMismatch);
        }
        let start = usize::try_from(frame.offset).map_err(|_| DirectoryError::OutOfBounds)?;
        let length = usize::try_from(frame.length).map_err(|_| DirectoryError::OutOfBounds)?;
        let end = start.checked_add(length).ok_or(DirectoryError::ArithmeticOverflow)?;
        let bytes = file.get(start..end).ok_or(DirectoryError::OutOfBounds)?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if digest != frame.digest {
            return Err(DirectoryError::DigestMismatch);
        }
        Ok(VerifiedSection { frame, bytes })
    }

    pub fn encode(&self) -> Result<Vec<u8>, DirectoryError> {
        let mut output = Vec::new();
        let capacity = self.frames.len().checked_mul(56).and_then(|value| value.checked_add(8)).ok_or(DirectoryError::Allocation)?;
        output.try_reserve_exact(capacity).map_err(|_| DirectoryError::Allocation)?;
        let mut encoder = minicbor::Encoder::new(&mut output);
        encoder.array(4).map_err(encode_error)?;
        encoder.u8(DIRECTORY_VERSION).map_err(encode_error)?;
        encoder.u8(self.required_bitmap).map_err(encode_error)?;
        encoder.u8(u8::try_from(self.frames.len()).map_err(|_| DirectoryError::TooManySections)?).map_err(encode_error)?;
        encoder.array(u64::try_from(self.frames.len()).map_err(|_| DirectoryError::TooManySections)?).map_err(encode_error)?;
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

    pub fn decode_adjacent(&self, first: SectionKind, second: SectionKind, file: &[u8]) -> Result<(VerifiedSection<'_>, VerifiedSection<'_>), DirectoryError> {
        let first_verified = self.verify(first, file)?;
        let second_verified = self.verify(second, file)?;
        let first_end = first_verified.frame.offset.checked_add(first_verified.frame.length).ok_or(DirectoryError::ArithmeticOverflow)?;
        if first_end != second_verified.frame.offset {
            return Err(DirectoryError::NotAdjacent);
        }
        Ok((first_verified, second_verified))
    }
}

fn encode_error(_: minicbor::encode::Error<Infallible>) -> DirectoryError {
    DirectoryError::Encode
}

#[cfg(kani)]
mod proofs;

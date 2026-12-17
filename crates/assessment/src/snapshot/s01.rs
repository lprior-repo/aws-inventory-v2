use sha2::{Digest, Sha256};
use std::convert::Infallible;

mod decision;

pub const MAX_SECTIONS: usize = 8;
pub const MAX_SECTION_BYTES: u64 = 67_108_864;
pub const MAX_FILE_BYTES: u64 = 268_435_456;
pub const MAX_RECORDS: u32 = 1_000_000;
const DIRECTORY_VERSION: u8 = 1;

#[cfg_attr(inventory_verus, verus_verify)]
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

    pub(super) const fn bit(self) -> u8 {
        1_u8 << self.byte()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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
    #[error("section or file header digest mismatch")]
    DigestMismatch,
    #[error("allocation failed")]
    Allocation,
    #[error("CBOR encoding failed")]
    Encode,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionDirectory {
    required_bitmap: u8,
    frames: Vec<SectionFrame>,
    file_length: u64,
    header_length: usize,
    header_digest: [u8; 32],
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
use decision::adjacent_ranges_valid;

#[cfg(inventory_verus)]
verus! {
pub closed spec fn directory_ranges_valid(
    frames: Seq<SectionFrame>,
    file_length: u64,
    directory_length: u64,
) -> bool {
    frames.len() <= MAX_SECTIONS as int
        && file_length <= MAX_FILE_BYTES
        && directory_length as int <= file_length as int
        && forall|i: int| 0 <= i < frames.len() ==> (
            frames[i].offset as int + frames[i].length as int <= u64::MAX as int
            && frames[i].offset as int + frames[i].length as int <= file_length as int
            && frames[i].version == DIRECTORY_VERSION
            && frames[i].count <= MAX_RECORDS
            && (frames[i].length != 0 || frames[i].count == 0)
            && frames[i].length <= MAX_SECTION_BYTES
            && if i == 0 {
                directory_length as int <= frames[i].offset as int
            } else {
                frames[i - 1].offset as int + frames[i - 1].length as int
                    <= frames[i].offset as int
            }
        )
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerifiedSection<'a> {
    pub(super) frame: SectionFrame,
    pub(super) bytes: &'a [u8],
}

#[cfg(inventory_verus)]
verus! {
impl<'a> VerifiedSection<'a> {
    pub closed spec fn view(&self) -> (SectionFrame, Seq<u8>) {
        (self.frame, self.bytes@)
    }
}

impl SectionDirectory {
    pub closed spec fn range_view(&self) -> (Seq<SectionFrame>, u64, usize) {
        (self.frames@, self.file_length, self.header_length)
    }
}
}

#[cfg(inventory_verus)]
macro_rules! range_for_frames {
    ($directory:ident, $frame:ident, $previous_end:ident, $directory_length:ident, $body:block) => {
        verus! {
        for $frame in range_iter: $directory.frames.iter()
            invariant
                $directory.frames.len() <= MAX_SECTIONS,
                $directory.file_length <= MAX_FILE_BYTES,
                $directory_length <= $directory.file_length,
                range_iter.index() <= $directory.frames.len(),
                range_iter.seq().len() == $directory.frames@.len(),
                forall|i: int| 0 <= i < range_iter.seq().len() ==>
                    *range_iter.seq()[i] == $directory.frames@[i],
                forall|i: int| 0 <= i < range_iter.index() ==> (
                    $directory.frames@[i].offset as int
                        + $directory.frames@[i].length as int <= u64::MAX as int
                    && $directory.frames@[i].offset as int
                        + $directory.frames@[i].length as int <= $directory.file_length as int
                    && $directory.frames@[i].version == DIRECTORY_VERSION
                    && $directory.frames@[i].count <= MAX_RECORDS
                    && ($directory.frames@[i].length != 0 || $directory.frames@[i].count == 0)
                    && $directory.frames@[i].length <= MAX_SECTION_BYTES
                    && if i == 0 {
                        $directory_length as int <= $directory.frames@[i].offset as int
                    } else {
                        $directory.frames@[i - 1].offset as int
                            + $directory.frames@[i - 1].length as int
                            <= $directory.frames@[i].offset as int
                    }
                ),
                $previous_end as int == if range_iter.index() == 0 {
                    $directory_length as int
                } else {
                    $directory.frames@[range_iter.index() as int - 1].offset as int
                        + $directory.frames@[range_iter.index() as int - 1].length as int
                },
        {
            assert(*$frame == $directory.frames@[range_iter.index() as int]);
            $body
        }
        }
    };
}

impl<'a> VerifiedSection<'a> {
    pub const fn frame(&self) -> SectionFrame {
        self.frame
    }

    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

#[cfg(not(inventory_verus))]
macro_rules! range_for_frames {
    ($directory:ident, $frame:ident, $previous_end:ident, $directory_length:ident, $body:block) => {
        for $frame in $directory.frames.iter() $body
    };
}

impl SectionDirectory {
    pub fn decode(encoded: &[u8], file_length: u64) -> Result<Self, DirectoryError> {
        if file_length > MAX_FILE_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
        let (required_bitmap, frames, seen, header_length) = decode_frames(encoded)?;
        if header_length != encoded.len() {
            return Err(DirectoryError::TrailingBytes);
        }
        if required_bitmap & !seen != 0 {
            return Err(DirectoryError::InvalidBitmap);
        }
        let directory = Self {
            required_bitmap,
            frames,
            file_length,
            header_length,
            header_digest: Sha256::digest(encoded).into(),
        };
        let encoded_length = u64::try_from(header_length).map_err(|_| DirectoryError::SizeLimit)?;
        directory.validate_ranges(encoded_length)?;
        Ok(directory)
    }

    pub fn decode_file(file: &[u8]) -> Result<Self, DirectoryError> {
        let file_length = u64::try_from(file.len()).map_err(|_| DirectoryError::SizeLimit)?;
        if file_length > MAX_FILE_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
        let (required_bitmap, frames, seen, header_length) = decode_frames(file)?;
        if required_bitmap & !seen != 0 {
            return Err(DirectoryError::InvalidBitmap);
        }
        let header = file.get(..header_length).ok_or(DirectoryError::Malformed)?;
        let directory = Self {
            required_bitmap,
            frames,
            file_length,
            header_length,
            header_digest: Sha256::digest(header).into(),
        };
        let encoded_length = u64::try_from(header_length).map_err(|_| DirectoryError::SizeLimit)?;
        directory.validate_ranges(encoded_length)?;
        Ok(directory)
    }
}

fn decode_frames(encoded: &[u8]) -> Result<(u8, Vec<SectionFrame>, u8, usize), DirectoryError> {
    let mut decoder = minicbor::Decoder::new(encoded);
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
        frames.push(decode_frame(&mut decoder, &mut seen)?);
    }
    let header_length = decoder.position();
    Ok((required, frames, seen, header_length))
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
    if count > MAX_RECORDS || (length == 0 && count != 0) {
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
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() == directory_ranges_valid(
            self.range_view().0,
            self.range_view().1,
            directory_length,
        ),
    ))]
    fn validate_ranges(&self, directory_length: u64) -> Result<(), DirectoryError> {
        if self.frames.len() > MAX_SECTIONS {
            return Err(DirectoryError::TooManySections);
        }
        if self.file_length > MAX_FILE_BYTES {
            return Err(DirectoryError::SizeLimit);
        }
        if directory_length > self.file_length {
            return Err(DirectoryError::OutOfBounds);
        }
        let mut previous_end = directory_length;
        range_for_frames!(self, frame, previous_end, directory_length, {
            if frame.version != DIRECTORY_VERSION {
                return Err(DirectoryError::Version(frame.version));
            }
            if frame.count > MAX_RECORDS || (frame.length == 0 && frame.count != 0) {
                return Err(DirectoryError::InvalidCount);
            }
            if frame.length > MAX_SECTION_BYTES {
                return Err(DirectoryError::SizeLimit);
            }
            previous_end =
                decision::ordered_range(frame.offset, frame.length, previous_end, self.file_length)
                    .map_err(map_range_error)?;
        });
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> directory_ranges_valid(
            result.unwrap().range_view().0,
            result.unwrap().range_view().1,
            result.unwrap().range_view().2 as u64,
        ),
    ))]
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
            if frame.count > MAX_RECORDS || (frame.length == 0 && frame.count != 0) {
                return Err(DirectoryError::InvalidCount);
            }
            if frame.length > MAX_SECTION_BYTES {
                return Err(DirectoryError::SizeLimit);
            }
        }
        if required_bitmap & !seen != 0 {
            return Err(DirectoryError::InvalidBitmap);
        }
        let frames = if frames.capacity() > MAX_SECTIONS {
            let mut bounded = Vec::new();
            bounded
                .try_reserve_exact(frames.len())
                .map_err(|_| DirectoryError::Allocation)?;
            bounded.extend(frames);
            bounded
        } else {
            frames
        };
        let mut directory = Self {
            required_bitmap,
            frames,
            file_length,
            header_length: 0,
            header_digest: [0; 32],
        };
        directory.header_length = directory.encoded_length();
        let encoded = directory.encode()?;
        directory.header_length = encoded.len();
        let encoded_length =
            u64::try_from(directory.header_length).map_err(|_| DirectoryError::SizeLimit)?;
        directory.validate_ranges(encoded_length)?;
        directory.header_digest = Sha256::digest(encoded).into();
        Ok(directory)
    }

    pub fn required_bitmap(&self) -> u8 {
        self.required_bitmap
    }

    pub fn frames(&self) -> &[SectionFrame] {
        &self.frames
    }

    pub const fn file_length(&self) -> u64 {
        self.file_length
    }

    pub const fn header_length(&self) -> usize {
        self.header_length
    }

    pub const fn header_digest(&self) -> [u8; 32] {
        self.header_digest
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> (
            result.unwrap().view().0.kind == kind
            && result.unwrap().view().0.offset as int + result.unwrap().view().0.length as int <= file@.len()
            && result.unwrap().view().1 == file@.subrange(
                result.unwrap().view().0.offset as int,
                result.unwrap().view().0.offset as int + result.unwrap().view().0.length as int,
            )
        ),
    ))]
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
        let directory_length =
            u64::try_from(self.header_length).map_err(|_| DirectoryError::SizeLimit)?;
        self.validate_ranges(directory_length)?;
        let bytes = decision::select_section(file, frame.offset, frame.length, directory_length)
            .map_err(map_range_error)?;
        let header = file
            .get(..self.header_length)
            .ok_or(DirectoryError::DigestMismatch)?;
        let header_digest: [u8; 32] = Sha256::digest(header).into();
        if header_digest != self.header_digest {
            return Err(DirectoryError::DigestMismatch);
        }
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
        if first == second {
            return Err(DirectoryError::DuplicateKind);
        }
        let directory_length =
            u64::try_from(self.header_length).map_err(|_| DirectoryError::SizeLimit)?;
        let first_verified = self.verify(first, file)?;
        let second_verified = self.verify(second, file)?;
        let pair = join_adjacent(
            first_verified,
            first,
            second_verified,
            second,
            directory_length,
            self.file_length,
        )?;
        #[cfg(inventory_verus)]
        proof! {
            assert(file@.len() as u64 == self.file_length);
            decision::adjacent_ranges_valid_lower_minimum(
                pair.0.view().0.offset,
                pair.0.view().0.length,
                pair.1.view().0.offset,
                pair.1.view().0.length,
                directory_length,
                self.file_length,
            );
        }
        Ok(pair)
    }
}

impl SectionDirectory {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> {
            let (left, right) = result.unwrap();
            &&& left.view().0.kind == first
            &&& right.view().0.kind == second
            &&& left.view().0.offset as int + left.view().0.length as int == right.view().0.offset as int
            &&& right.view().0.offset as int + right.view().0.length as int <= file@.len()
            &&& left.view().1 == file@.subrange(left.view().0.offset as int, right.view().0.offset as int)
            &&& right.view().1 == file@.subrange(right.view().0.offset as int,
                right.view().0.offset as int + right.view().0.length as int)
        },
    ))]
    pub fn decode_file_adjacent<'file>(
        file: &'file [u8],
        first: SectionKind,
        second: SectionKind,
    ) -> Result<(VerifiedSection<'file>, VerifiedSection<'file>), DirectoryError> {
        Self::decode_file(file)?.decode_adjacent(first, second, file)
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match error {
        decision::RangeError::Overflow => result == DirectoryError::ArithmeticOverflow,
        decision::RangeError::Overlap => result == DirectoryError::Overlap,
        decision::RangeError::OutOfBounds => result == DirectoryError::OutOfBounds,
        decision::RangeError::NotAdjacent => result == DirectoryError::NotAdjacent,
    },
))]
fn map_range_error(error: decision::RangeError) -> DirectoryError {
    match error {
        decision::RangeError::Overflow => DirectoryError::ArithmeticOverflow,
        decision::RangeError::Overlap => DirectoryError::Overlap,
        decision::RangeError::OutOfBounds => DirectoryError::OutOfBounds,
        decision::RangeError::NotAdjacent => DirectoryError::NotAdjacent,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (
        first_verified.frame.kind == first_kind
        && second_verified.frame.kind == second_kind
        && first_kind != second_kind
        && adjacent_ranges_valid(
            first_verified.frame.offset,
            first_verified.frame.length,
            second_verified.frame.offset,
            second_verified.frame.length,
            minimum,
            file_length,
        )
    ),
    result.is_ok() ==> result.unwrap() == (first_verified, second_verified),
))]
fn join_adjacent<'a>(
    first_verified: VerifiedSection<'a>,
    first_kind: SectionKind,
    second_verified: VerifiedSection<'a>,
    second_kind: SectionKind,
    minimum: u64,
    file_length: u64,
) -> Result<(VerifiedSection<'a>, VerifiedSection<'a>), DirectoryError> {
    if first_verified.frame.kind != first_kind || second_verified.frame.kind != second_kind {
        return Err(DirectoryError::MissingSection);
    }
    if first_kind == second_kind {
        return Err(DirectoryError::DuplicateKind);
    }
    match decision::join_verified(
        (
            first_verified.frame.offset,
            first_verified.frame.length,
            first_verified,
        ),
        (
            second_verified.frame.offset,
            second_verified.frame.length,
            second_verified,
        ),
        minimum,
        file_length,
    ) {
        Ok(pair) => Ok(pair),
        Err(error) => Err(map_range_error(error)),
    }
}

fn encode_error(_: minicbor::encode::Error<Infallible>) -> DirectoryError {
    DirectoryError::Encode
}

#[cfg(kani)]
mod proofs;

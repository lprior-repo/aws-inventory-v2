#[path = "s04/decision.rs"]
mod decision;
#[cfg(kani)]
mod proofs;

use inventory_core::inventory::{
    AccountId, Kind, MAX_TAG_KEY_CHARS, MAX_TAG_VALUE_CHARS, Region, ResourceId, ResourceKey, Tag,
    TagCoverage, TagObservation, TagSource,
};
use minicbor::{Decoder, Encoder, encode::Write};

pub const MAX_TAG_CODEC_BYTES: usize = 1_048_576;
const VERSION: u8 = 1;
const FIELDS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagPair<'a> {
    pub key: &'a str,
    pub value: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagHistory<'a> {
    resource: ResourceKey,
    coverage: TagCoverage,
    source: TagSource,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: Vec<TagPair<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TagCodecError {
    #[error("tag history exceeds the codec byte budget")]
    Bytes,
    #[error("malformed tag history CBOR")]
    Malformed,
    #[error("unsupported tag history version {0}")]
    Version(u8),
    #[error("unknown tag coverage code {0}")]
    UnknownCoverage(u8),
    #[error("unknown tag source code {0}")]
    UnknownSource(u8),
    #[error("invalid tag history resource identity")]
    InvalidResource,
    #[error("invalid tag history timestamps")]
    InvalidTimestamps,
    #[error("invalid tag pair")]
    InvalidTag,
    #[error("duplicate tag key")]
    DuplicateTag,
    #[error("tag collection exceeds bound")]
    TooManyTags,
    #[error("tag pairs are not in canonical order")]
    NonCanonical,
    #[error("trailing tag history bytes")]
    Trailing,
    #[error("allocation failed")]
    Allocation,
    #[error("tag history CBOR encoding failed")]
    Encode,
}

impl<'a> TagHistory<'a> {
    pub fn new(
        resource: ResourceKey,
        coverage: TagCoverage,
        source: TagSource,
        observed_at_ms: i64,
        last_complete_at_ms: Option<i64>,
        mut tags: Vec<TagPair<'a>>,
    ) -> Result<Self, TagCodecError> {
        if !decision::timestamp_state_valid(
            coverage == TagCoverage::Complete,
            last_complete_at_ms.is_some(),
            observed_at_ms,
            match last_complete_at_ms {
                Some(value) => value,
                None => 0,
            },
        ) {
            return Err(TagCodecError::InvalidTimestamps);
        }
        if !decision::tag_count_valid(tags.len()) {
            return Err(TagCodecError::TooManyTags);
        }
        if tags.iter().any(|pair| !tag_pair_admitted(pair)) {
            return Err(TagCodecError::InvalidTag);
        }
        tags.sort_unstable_by(|left, right| left.key.cmp(right.key));
        if tags.windows(2).any(|pair| matches!(pair, [left, right] if left.key == right.key)) {
            return Err(TagCodecError::DuplicateTag);
        }
        Ok(Self {
            resource,
            coverage,
            source,
            observed_at_ms,
            last_complete_at_ms,
            tags,
        })
    }

    pub fn failed(&self, source: TagSource, observed_at_ms: i64) -> Result<Self, TagCodecError> {
        if observed_at_ms < self.observed_at_ms {
            return Err(TagCodecError::InvalidTimestamps);
        }
        let mut tags = Vec::new();
        tags.try_reserve_exact(self.tags.len())
            .map_err(|_| TagCodecError::Allocation)?;
        tags.extend_from_slice(&self.tags);
        Self::new(
            self.resource.clone(),
            TagCoverage::Failed,
            source,
            observed_at_ms,
            self.last_complete_at_ms,
            tags,
        )
    }

    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub fn coverage(&self) -> TagCoverage {
        self.coverage
    }

    pub fn source(&self) -> TagSource {
        self.source
    }

    pub fn observed_at_ms(&self) -> i64 {
        self.observed_at_ms
    }

    pub fn last_complete_at_ms(&self) -> Option<i64> {
        self.last_complete_at_ms
    }

    pub fn tags(&self) -> &[TagPair<'a>] {
        &self.tags
    }

    pub fn observation(&self) -> Result<TagObservation, TagCodecError> {
        let mut tags = Vec::new();
        tags.try_reserve_exact(self.tags.len())
            .map_err(|_| TagCodecError::Allocation)?;
        for pair in &self.tags {
            tags.push(Tag::new(pair.key, pair.value).map_err(|_| TagCodecError::InvalidTag)?);
        }
        let outcome = match self.source {
            TagSource::Inline => {
                TagObservation::new(self.resource.clone(), self.coverage, tags)
            }
            TagSource::Dedicated => {
                TagObservation::dedicated(self.resource.clone(), self.coverage, tags)
            }
        };
        outcome.map_err(|_| TagCodecError::InvalidTag)
    }

    pub fn encode<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), TagCodecError> {
        let bound = self.encoded_size_upper_bound().ok_or(TagCodecError::Bytes)?;
        if bound > MAX_TAG_CODEC_BYTES {
            return Err(TagCodecError::Bytes);
        }
        self.encode_fields(encoder).map_err(|_| TagCodecError::Encode)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, TagCodecError> {
        let bound = self.encoded_size_upper_bound().ok_or(TagCodecError::Bytes)?;
        if bound > MAX_TAG_CODEC_BYTES {
            return Err(TagCodecError::Bytes);
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(bound)
            .map_err(|_| TagCodecError::Allocation)?;
        let mut encoder = Encoder::new(&mut bytes);
        self.encode_fields(&mut encoder)
            .map_err(|_| TagCodecError::Encode)?;
        if bytes.len() > MAX_TAG_CODEC_BYTES {
            return Err(TagCodecError::Bytes);
        }
        Ok(bytes)
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, TagCodecError> {
        if input.len() > MAX_TAG_CODEC_BYTES {
            return Err(TagCodecError::Bytes);
        }
        let mut decoder = Decoder::new(input);
        if decoder.array().map_err(|_| TagCodecError::Malformed)? != Some(FIELDS) {
            return Err(TagCodecError::Malformed);
        }
        let version = decoder.u8().map_err(|_| TagCodecError::Malformed)?;
        if version != VERSION {
            return Err(TagCodecError::Version(version));
        }
        let account = decoder.str().map_err(|_| TagCodecError::Malformed)?;
        let region = decoder.str().map_err(|_| TagCodecError::Malformed)?;
        let kind = decoder.str().map_err(|_| TagCodecError::Malformed)?;
        let id = decoder.str().map_err(|_| TagCodecError::Malformed)?;
        let resource = ResourceKey {
            account: AccountId::parse(account).map_err(|_| TagCodecError::InvalidResource)?,
            region: Region::parse(region).map_err(|_| TagCodecError::InvalidResource)?,
            kind: Kind::parse(kind).map_err(|_| TagCodecError::InvalidResource)?,
            id: ResourceId::parse(id).map_err(|_| TagCodecError::InvalidResource)?,
        };
        let coverage = coverage_from_code(decoder.u8().map_err(|_| TagCodecError::Malformed)?)?;
        let source = source_from_code(decoder.u8().map_err(|_| TagCodecError::Malformed)?)?;
        let observed_at_ms = decoder.i64().map_err(|_| TagCodecError::Malformed)?;
        let last_complete_at_ms = match decoder.datatype().map_err(|_| TagCodecError::Malformed)? {
            minicbor::data::Type::Null => {
                decoder.null().map_err(|_| TagCodecError::Malformed)?;
                None
            }
            _ => Some(decoder.i64().map_err(|_| TagCodecError::Malformed)?),
        };
        let raw_count = decoder
            .array()
            .map_err(|_| TagCodecError::Malformed)?
            .ok_or(TagCodecError::Malformed)?;
        let count = usize::try_from(raw_count).map_err(|_| TagCodecError::TooManyTags)?;
        if !decision::tag_count_valid(count) {
            return Err(TagCodecError::TooManyTags);
        }
        let mut tags = Vec::new();
        tags.try_reserve_exact(count)
            .map_err(|_| TagCodecError::Allocation)?;
        for _ in 0..count {
            if decoder.array().map_err(|_| TagCodecError::Malformed)? != Some(2) {
                return Err(TagCodecError::Malformed);
            }
            let key = decoder.str().map_err(|_| TagCodecError::Malformed)?;
            let value = decoder.str().map_err(|_| TagCodecError::Malformed)?;
            tags.push(TagPair { key, value });
        }
        if decoder.position() != input.len() {
            return Err(TagCodecError::Trailing);
        }
        if !decision::timestamp_state_valid(
            coverage == TagCoverage::Complete,
            last_complete_at_ms.is_some(),
            observed_at_ms,
            match last_complete_at_ms {
                Some(value) => value,
                None => 0,
            },
        ) {
            return Err(TagCodecError::InvalidTimestamps);
        }
        if tags.windows(2).any(|pair| matches!(pair, [left, right] if left.key == right.key)) {
            return Err(TagCodecError::DuplicateTag);
        }
        if tags.windows(2).any(|pair| matches!(pair, [left, right] if left.key > right.key)) {
            return Err(TagCodecError::NonCanonical);
        }
        Self::new(
            resource,
            coverage,
            source,
            observed_at_ms,
            last_complete_at_ms,
            tags,
        )
    }

    fn encode_fields<W: Write>(
        &self,
        encoder: &mut Encoder<W>,
    ) -> Result<(), minicbor::encode::Error<W::Error>> {
        encoder.array(FIELDS)?.u8(VERSION)?;
        encoder
            .str(self.resource.account.as_str())?
            .str(self.resource.region.as_str())?
            .str(self.resource.kind.as_str())?
            .str(self.resource.id.as_str())?
            .u8(coverage_code(self.coverage))?
            .u8(source_code(self.source))?
            .i64(self.observed_at_ms)?;
        match self.last_complete_at_ms {
            Some(value) => {
                encoder.i64(value)?;
            }
            None => {
                encoder.null()?;
            }
        }
        encoder.array(
            u64::try_from(self.tags.len())
                .map_err(|_| minicbor::encode::Error::message("tag count"))?,
        )?;
        for pair in &self.tags {
            encoder.array(2)?.str(pair.key)?.str(pair.value)?;
        }
        Ok(())
    }

    fn encoded_size_upper_bound(&self) -> Option<usize> {
        let base = 64_usize
            .checked_add(self.resource.account.as_str().len())?
            .checked_add(self.resource.region.as_str().len())?
            .checked_add(self.resource.kind.as_str().len())?
            .checked_add(self.resource.id.as_str().len())?;
        let tags = self.tags.iter().try_fold(0_usize, |total, pair| {
            total
                .checked_add(pair.key.len())?
                .checked_add(pair.value.len())?
                .checked_add(16)
        })?;
        base.checked_add(tags)
    }
}

fn tag_pair_admitted(pair: &TagPair<'_>) -> bool {
    !pair.key.is_empty()
        && pair.key.chars().count() <= MAX_TAG_KEY_CHARS
        && !pair.key.chars().any(char::is_control)
        && pair.value.chars().count() <= MAX_TAG_VALUE_CHARS
        && !pair.value.contains('\0')
}

fn coverage_code(value: TagCoverage) -> u8 {
    match value {
        TagCoverage::Complete => 0,
        TagCoverage::Partial => 1,
        TagCoverage::Failed => 2,
        TagCoverage::Unobserved => 3,
    }
}

fn coverage_from_code(code: u8) -> Result<TagCoverage, TagCodecError> {
    if !decision::coverage_code_valid(code) {
        return Err(TagCodecError::UnknownCoverage(code));
    }
    match code {
        0 => Ok(TagCoverage::Complete),
        1 => Ok(TagCoverage::Partial),
        2 => Ok(TagCoverage::Failed),
        3 => Ok(TagCoverage::Unobserved),
        _ => Err(TagCodecError::UnknownCoverage(code)),
    }
}

fn source_code(value: TagSource) -> u8 {
    match value {
        TagSource::Inline => 0,
        TagSource::Dedicated => 1,
    }
}

fn source_from_code(code: u8) -> Result<TagSource, TagCodecError> {
    if !decision::source_code_valid(code) {
        return Err(TagCodecError::UnknownSource(code));
    }
    match code {
        0 => Ok(TagSource::Inline),
        1 => Ok(TagSource::Dedicated),
        _ => Err(TagCodecError::UnknownSource(code)),
    }
}

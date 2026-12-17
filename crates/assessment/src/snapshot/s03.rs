use minicbor::{Decoder, Encoder};

pub use self::decision::MAX_PROVENANCE_BYTES;
use self::decision::{digest_admitted, history_admitted, identity_admission, updated_timestamps};

const VERSION: u8 = 1;
const FIELDS: u64 = 9;
const MAX_ACCOUNT_BYTES: usize = 12;
const MAX_REGION_BYTES: usize = 64;
const MAX_KIND_BYTES: usize = 256;
const MAX_RESOURCE_ID_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextBoundError {
    Malformed,
    TooLong,
}

fn read_cbor_length(
    input: &[u8],
    cursor: &mut usize,
    additional: u8,
) -> Result<u64, TextBoundError> {
    let width = match additional {
        0..=23 => return Ok(u64::from(additional)),
        24 => 1,
        25 => 2,
        26 => 4,
        27 => 8,
        _ => return Err(TextBoundError::Malformed),
    };
    let end = (*cursor)
        .checked_add(width)
        .ok_or(TextBoundError::Malformed)?;
    let bytes = input.get(*cursor..end).ok_or(TextBoundError::Malformed)?;
    *cursor = end;
    match width {
        1 => bytes
            .first()
            .copied()
            .map(u64::from)
            .ok_or(TextBoundError::Malformed),
        2 => <[u8; 2]>::try_from(bytes)
            .map(u16::from_be_bytes)
            .map(u64::from)
            .map_err(|_| TextBoundError::Malformed),
        4 => <[u8; 4]>::try_from(bytes)
            .map(u32::from_be_bytes)
            .map(u64::from)
            .map_err(|_| TextBoundError::Malformed),
        8 => <[u8; 8]>::try_from(bytes)
            .map(u64::from_be_bytes)
            .map_err(|_| TextBoundError::Malformed),
        _ => Err(TextBoundError::Malformed),
    }
}

fn check_text_bound(input: &[u8], position: usize, maximum: usize) -> Result<(), TextBoundError> {
    let first = *input.get(position).ok_or(TextBoundError::Malformed)?;
    if first >> 5 != 3 {
        return Err(TextBoundError::Malformed);
    }
    let mut cursor = position.checked_add(1).ok_or(TextBoundError::Malformed)?;
    let length = read_cbor_length(input, &mut cursor, first & 0x1f)?;
    let length = usize::try_from(length).map_err(|_| TextBoundError::Malformed)?;
    let end = cursor
        .checked_add(length)
        .ok_or(TextBoundError::Malformed)?;
    let text = input.get(cursor..end).ok_or(TextBoundError::Malformed)?;
    if length > maximum {
        return Err(TextBoundError::TooLong);
    }
    std::str::from_utf8(text).map_err(|_| TextBoundError::Malformed)?;
    Ok(())
}

fn check_cbor_value(
    input: &[u8],
    position: usize,
    major: u8,
    maximum: u64,
) -> Result<u64, TextBoundError> {
    let first = *input.get(position).ok_or(TextBoundError::Malformed)?;
    if first >> 5 != major {
        return Err(TextBoundError::Malformed);
    }
    let mut cursor = position.checked_add(1).ok_or(TextBoundError::Malformed)?;
    let value = read_cbor_length(input, &mut cursor, first & 0x1f)?;
    if value > maximum {
        return Err(TextBoundError::TooLong);
    }
    Ok(value)
}

fn check_cbor_bytes(input: &[u8], position: usize, expected: usize) -> Result<(), TextBoundError> {
    let maximum = u64::try_from(expected).map_err(|_| TextBoundError::Malformed)?;
    let length = check_cbor_value(input, position, 2, maximum)?;
    let byte_length = usize::try_from(length).map_err(|_| TextBoundError::Malformed)?;
    if byte_length != expected {
        return Err(TextBoundError::Malformed);
    }
    let head = *input.get(position).ok_or(TextBoundError::Malformed)?;
    let argument_width = match head & 0x1f {
        0..=23 => 0,
        24 => 1,
        25 => 2,
        26 => 4,
        27 => 8,
        _ => return Err(TextBoundError::Malformed),
    };
    let start = position
        .checked_add(1)
        .and_then(|value| value.checked_add(argument_width))
        .ok_or(TextBoundError::Malformed)?;
    let end = start
        .checked_add(byte_length)
        .ok_or(TextBoundError::Malformed)?;
    input.get(start..end).ok_or(TextBoundError::Malformed)?;
    Ok(())
}

fn decode_bounded_str<'a>(
    decoder: &mut Decoder<'a>,
    input: &'a [u8],
    maximum: usize,
    over_limit: CodecError,
) -> Result<&'a str, CodecError> {
    match check_text_bound(input, decoder.position(), maximum) {
        Ok(()) => decoder.str().map_err(|_| CodecError::Malformed),
        Err(TextBoundError::Malformed) => Err(CodecError::Malformed),
        Err(TextBoundError::TooLong) => Err(over_limit),
    }
}

fn cbor_head_width(value: u64) -> usize {
    match value {
        0..=23 => 1,
        24..=255 => 2,
        256..=65_535 => 3,
        65_536..=4_294_967_295 => 5,
        _ => 9,
    }
}

fn encoded_text_width(value: &str) -> Result<usize, CodecError> {
    let length = u64::try_from(value.len()).map_err(|_| CodecError::Encode)?;
    value
        .len()
        .checked_add(cbor_head_width(length))
        .ok_or(CodecError::Encode)
}

fn encoded_record_width(history: &ObservationHistory<'_>) -> Result<usize, CodecError> {
    [
        1,
        1,
        encoded_text_width(history.identity.account)?,
        encoded_text_width(history.identity.region)?,
        encoded_text_width(history.identity.kind)?,
        encoded_text_width(history.identity.id)?,
        34,
        cbor_head_width(history.first_seen),
        cbor_head_width(history.last_changed),
        encoded_text_width(history.provenance)?,
    ]
    .into_iter()
    .try_fold(0usize, usize::checked_add)
    .ok_or(CodecError::Encode)
}

#[derive(Clone, Copy, Debug)]
pub struct ResourceIdentity<'a> {
    account: &'a str,
    account_bytes: &'a [u8; 12],
    region: &'a str,
    kind: &'a str,
    id: &'a str,
}

impl<'a> ResourceIdentity<'a> {
    pub fn new(
        account: &'a str,
        region: &'a str,
        kind: &'a str,
        id: &'a str,
    ) -> Result<Self, CodecError> {
        let account_bytes: &'a [u8; 12] = account
            .as_bytes()
            .try_into()
            .map_err(|_| CodecError::InvalidKey)?;
        if region.len() > MAX_REGION_BYTES {
            return Err(CodecError::InvalidKey);
        }
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
        if !identity_admission(
            account_bytes,
            AccountId::is_valid(account),
            Region::is_valid(region),
            Kind::is_valid(kind),
            ResourceId::is_valid(id),
        ) {
            return Err(CodecError::InvalidKey);
        }
        Ok(Self {
            account,
            account_bytes,
            region,
            kind,
            id,
        })
    }

    pub fn account(&self) -> &'a str {
        self.account
    }

    pub fn region(&self) -> &'a str {
        self.region
    }

    pub fn kind(&self) -> &'a str {
        self.kind
    }

    pub fn id(&self) -> &'a str {
        self.id
    }
}

impl PartialEq for ResourceIdentity<'_> {
    fn eq(&self, other: &Self) -> bool {
        self::decision::resource_identity_equal(
            self.account_bytes,
            other.account_bytes,
            self.region == other.region,
            self.kind == other.kind,
            self.id == other.id,
        )
    }
}

impl Eq for ResourceIdentity<'_> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationHistory<'a> {
    identity: ResourceIdentity<'a>,
    content_hash: &'a [u8; 32],
    first_seen: u64,
    last_changed: u64,
    provenance: &'a str,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CodecError {
    #[error("invalid resource key")]
    InvalidKey,
    #[error("invalid observation history")]
    InvalidHistory,
    #[error("malformed CBOR")]
    Malformed,
    #[error("unsupported version")]
    Version,
    #[error("trailing CBOR data")]
    Trailing,
    #[error("encoding failed")]
    Encode,
}

impl<'a> ObservationHistory<'a> {
    pub fn identity(&self) -> &ResourceIdentity<'a> {
        &self.identity
    }

    pub fn content_hash(&self) -> &'a [u8; 32] {
        self.content_hash
    }

    pub fn first_seen(&self) -> u64 {
        self.first_seen
    }

    pub fn last_changed(&self) -> u64 {
        self.last_changed
    }

    pub fn provenance(&self) -> &'a str {
        self.provenance
    }

    pub fn new(
        identity: ResourceIdentity<'a>,
        content_hash: &'a [u8; 32],
        first_seen: u64,
        last_changed: u64,
        provenance: &'a str,
    ) -> Result<Self, CodecError> {
        if !history_admitted(first_seen, last_changed, provenance.len()) {
            return Err(CodecError::InvalidHistory);
        }
        Ok(Self {
            identity,
            content_hash,
            first_seen,
            last_changed,
            provenance,
        })
    }

    pub fn observe(
        &self,
        content_hash: &'a [u8; 32],
        observed_at: u64,
        provenance: &'a str,
    ) -> Result<Self, CodecError> {
        let (first_seen, last_changed) = updated_timestamps(
            self.content_hash,
            content_hash,
            self.first_seen,
            self.last_changed,
            observed_at,
        )
        .ok_or(CodecError::InvalidHistory)?;
        Self::new(
            self.identity,
            content_hash,
            first_seen,
            last_changed,
            provenance,
        )
    }

    pub fn encode(&self, output: &mut Vec<u8>) -> Result<(), CodecError> {
        let additional = encoded_record_width(self)?;
        output
            .try_reserve(additional)
            .map_err(|_| CodecError::Encode)?;
        let mut encoder = Encoder::new(output);
        encoder.array(FIELDS).map_err(|_| CodecError::Encode)?;
        encoder.u8(VERSION).map_err(|_| CodecError::Encode)?;
        encoder
            .str(self.identity.account)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .str(self.identity.region)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .str(self.identity.kind)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .str(self.identity.id)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .bytes(self.content_hash)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .u64(self.first_seen)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .u64(self.last_changed)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .str(self.provenance)
            .map_err(|_| CodecError::Encode)?;
        Ok(())
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, CodecError> {
        let mut decoder = Decoder::new(input);
        if check_cbor_value(input, decoder.position(), 4, FIELDS) != Ok(FIELDS) {
            return Err(CodecError::Malformed);
        }
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(FIELDS) {
            return Err(CodecError::Malformed);
        }
        match check_cbor_value(input, decoder.position(), 0, u64::from(u8::MAX)) {
            Ok(value) if value == u64::from(VERSION) => {}
            Ok(_) => return Err(CodecError::Version),
            Err(_) => return Err(CodecError::Malformed),
        }
        if decoder.u8().map_err(|_| CodecError::Malformed)? != VERSION {
            return Err(CodecError::Version);
        }
        let account = decode_bounded_str(
            &mut decoder,
            input,
            MAX_ACCOUNT_BYTES,
            CodecError::InvalidKey,
        )?;
        let region = decode_bounded_str(
            &mut decoder,
            input,
            MAX_REGION_BYTES,
            CodecError::InvalidKey,
        )?;
        let kind = decode_bounded_str(&mut decoder, input, MAX_KIND_BYTES, CodecError::InvalidKey)?;
        let id = decode_bounded_str(
            &mut decoder,
            input,
            MAX_RESOURCE_ID_BYTES,
            CodecError::InvalidKey,
        )?;
        check_cbor_bytes(input, decoder.position(), 32).map_err(|_| CodecError::Malformed)?;
        let hash = decoder.bytes().map_err(|_| CodecError::Malformed)?;
        if !digest_admitted(hash.len()) {
            return Err(CodecError::Malformed);
        }
        let content_hash = hash.try_into().map_err(|_| CodecError::Malformed)?;
        check_cbor_value(input, decoder.position(), 0, u64::MAX)
            .map_err(|_| CodecError::Malformed)?;
        let first_seen = decoder.u64().map_err(|_| CodecError::Malformed)?;
        check_cbor_value(input, decoder.position(), 0, u64::MAX)
            .map_err(|_| CodecError::Malformed)?;
        let last_changed = decoder.u64().map_err(|_| CodecError::Malformed)?;
        let provenance = decode_bounded_str(
            &mut decoder,
            input,
            MAX_PROVENANCE_BYTES,
            CodecError::InvalidHistory,
        )?;
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        let identity = ResourceIdentity::new(account, region, kind, id)?;
        Self::new(identity, content_hash, first_seen, last_changed, provenance)
    }
}

#[path = "s03/decision.rs"]
mod decision;

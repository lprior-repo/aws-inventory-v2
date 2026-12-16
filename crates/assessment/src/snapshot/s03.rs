use minicbor::{Decoder, Encoder};

use self::decision::{digest_admitted, history_admitted, key_admitted, updated_timestamps, DIGEST_BYTES};
pub use self::decision::MAX_PROVENANCE_BYTES;

const VERSION: u8 = 1;
const FIELDS: u64 = 9;

fn core_key_valid(identity: ResourceIdentity<'_>) -> bool {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

    AccountId::parse(identity.account).is_ok()
        && Region::parse(identity.region).is_ok()
        && Kind::parse(identity.kind).is_ok()
        && ResourceId::parse(identity.id).is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceIdentity<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationHistory<'a> {
    pub identity: ResourceIdentity<'a>,
    pub content_hash: &'a [u8; 32],
    pub first_seen: u64,
    pub last_changed: u64,
    pub provenance: &'a str,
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
    pub fn new(
        identity: ResourceIdentity<'a>,
        content_hash: &'a [u8; 32],
        first_seen: u64,
        last_changed: u64,
        provenance: &'a str,
    ) -> Result<Self, CodecError> {
        if !key_admitted(
            identity.account.len(),
            identity.region.len(),
            identity.kind.len(),
            identity.id.len(),
        ) || !core_key_valid(identity)
        {
            return Err(CodecError::InvalidKey);
        }
        if !history_admitted(first_seen, last_changed, provenance.len()) {
            return Err(CodecError::InvalidHistory);
        }
        Ok(Self { identity, content_hash, first_seen, last_changed, provenance })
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
        Self::new(self.identity, content_hash, first_seen, last_changed, provenance)
    }

    pub fn encode(&self, output: &mut Vec<u8>) -> Result<(), CodecError> {
        if !key_admitted(
            self.identity.account.len(),
            self.identity.region.len(),
            self.identity.kind.len(),
            self.identity.id.len(),
        ) || !core_key_valid(self.identity)
        {
            return Err(CodecError::InvalidKey);
        }
        if !history_admitted(self.first_seen, self.last_changed, self.provenance.len()) {
            return Err(CodecError::InvalidHistory);
        }
        let mut encoder = Encoder::new(output);
        encoder.array(FIELDS).map_err(|_| CodecError::Encode)?;
        encoder.u8(VERSION).map_err(|_| CodecError::Encode)?;
        encoder.str(self.identity.account).map_err(|_| CodecError::Encode)?;
        encoder.str(self.identity.region).map_err(|_| CodecError::Encode)?;
        encoder.str(self.identity.kind).map_err(|_| CodecError::Encode)?;
        encoder.str(self.identity.id).map_err(|_| CodecError::Encode)?;
        encoder.bytes(self.content_hash).map_err(|_| CodecError::Encode)?;
        encoder.u64(self.first_seen).map_err(|_| CodecError::Encode)?;
        encoder.u64(self.last_changed).map_err(|_| CodecError::Encode)?;
        encoder.str(self.provenance).map_err(|_| CodecError::Encode)?;
        Ok(())
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, CodecError> {
        let mut decoder = Decoder::new(input);
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(FIELDS) {
            return Err(CodecError::Malformed);
        }
        if decoder.u8().map_err(|_| CodecError::Malformed)? != VERSION {
            return Err(CodecError::Version);
        }
        let account = decoder.str().map_err(|_| CodecError::Malformed)?;
        let region = decoder.str().map_err(|_| CodecError::Malformed)?;
        let kind = decoder.str().map_err(|_| CodecError::Malformed)?;
        let id = decoder.str().map_err(|_| CodecError::Malformed)?;
        let hash = decoder.bytes().map_err(|_| CodecError::Malformed)?;
        if !digest_admitted(hash.len()) {
            return Err(CodecError::Malformed);
        }
        let content_hash = <&[u8; DIGEST_BYTES]>::try_from(hash).map_err(|_| CodecError::Malformed)?;
        let first_seen = decoder.u64().map_err(|_| CodecError::Malformed)?;
        let last_changed = decoder.u64().map_err(|_| CodecError::Malformed)?;
        let provenance = decoder.str().map_err(|_| CodecError::Malformed)?;
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        Self::new(ResourceIdentity { account, region, kind, id }, content_hash, first_seen, last_changed, provenance)
    }
}

#[path = "s03/decision.rs"]
mod decision;


use minicbor::{Decoder, Encoder};

pub use self::decision::MAX_PROVENANCE_BYTES;
use self::decision::{digest_admitted, history_admitted, identity_admission, updated_timestamps};

const VERSION: u8 = 1;
const FIELDS: u64 = 9;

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
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
        identity_admission(
            account_bytes.len(),
            region.len(),
            kind.len(),
            id.len(),
            AccountId::is_valid(account)
                && Region::is_valid(region)
                && Kind::is_valid(kind)
                && ResourceId::is_valid(id),
        )
        .ok_or(CodecError::InvalidKey)?;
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
        let content_hash = hash.try_into().map_err(|_| CodecError::Malformed)?;
        let first_seen = decoder.u64().map_err(|_| CodecError::Malformed)?;
        let last_changed = decoder.u64().map_err(|_| CodecError::Malformed)?;
        let provenance = decoder.str().map_err(|_| CodecError::Malformed)?;
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        let identity = ResourceIdentity::new(account, region, kind, id)?;
        Self::new(identity, content_hash, first_seen, last_changed, provenance)
    }
}

#[path = "s03/decision.rs"]
mod decision;

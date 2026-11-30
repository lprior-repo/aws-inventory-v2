use crate::native::NativeReadContract;
use inventory_core::inventory::ResourceKey;
use serde::{Deserialize, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::{Query, ReadError, wire::Key};

const MAX_TOKEN_BYTES: usize = 32_768;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor(String);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    version: u8,
    query: String,
    contract: String,
    snapshot: Option<String>,
    after: Key,
}

impl Cursor {
    pub fn parse(token: &str) -> Result<Self, ReadError> {
        decode(token)?;
        Ok(Self(token.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn new(
        query: &Query,
        contract: &str,
        snapshot: Option<&str>,
        after: &ResourceKey,
    ) -> Result<Self, ReadError> {
        let payload = Payload {
            version: 1,
            query: query.fingerprint().to_owned(),
            contract: contract.to_owned(),
            snapshot: snapshot.map(str::to_owned),
            after: Key::from(after),
        };
        let bytes = serde_json::to_vec(&payload)?;
        let token = format!(
            "ir1.{}.{}",
            base16ct::lower::encode_string(&bytes),
            checksum(&bytes)
        );
        if token.len() > MAX_TOKEN_BYTES {
            return Err(ReadError::Cursor);
        }
        Ok(Self(token))
    }

    pub(crate) fn after(
        &self,
        query: &Query,
        contract: &str,
        snapshot: Option<&str>,
    ) -> Result<ResourceKey, ReadError> {
        let payload = decode(self.as_str())?;
        if payload.query != query.fingerprint()
            || payload.contract != contract
            || payload.snapshot.as_deref() != snapshot
        {
            return Err(ReadError::CursorContract);
        }
        let key = payload.after.typed()?;
        if !query.filter.permits_key(&key) {
            return Err(ReadError::CursorContract);
        }
        Ok(key)
    }
}

impl Serialize for Cursor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

fn decode(token: &str) -> Result<Payload, ReadError> {
    if token.len() > MAX_TOKEN_BYTES {
        return Err(ReadError::Cursor);
    }
    let mut parts = token.split('.');
    let (Some("ir1"), Some(data), Some(hash), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ReadError::Cursor);
    };
    let bytes = base16ct::lower::decode_vec(data).map_err(|_| ReadError::Cursor)?;
    if hash.len() != 64 || checksum(&bytes) != hash {
        return Err(ReadError::Cursor);
    }
    let payload: Payload = serde_json::from_slice(&bytes).map_err(|_| ReadError::Cursor)?;
    if payload.version != 1
        || !digest(&payload.query)
        || !digest(&payload.contract)
        || payload
            .snapshot
            .as_ref()
            .is_some_and(|id| uuid::Uuid::parse_str(id).is_err())
    {
        return Err(ReadError::Cursor);
    }
    payload.after.typed()?;
    Ok(payload)
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn checksum(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"inventory-read/cursor/v1\0");
    hash.update(bytes);
    base16ct::lower::encode_string(&hash.finalize())
}

pub(crate) fn contract(value: &NativeReadContract) -> String {
    let mut hash = Sha256::new();
    hash.update(b"inventory-read/contract/v1/schema14/native-pk-order\0");
    for part in [
        value.endpoint_host.as_bytes(),
        value.database_name.as_bytes(),
        value.collation.as_bytes(),
        value.collation_version.as_deref().unwrap_or("").as_bytes(),
        value.collation_provider.as_bytes(),
        value.locale.as_deref().unwrap_or("").as_bytes(),
        value
            .actual_collation_version
            .as_deref()
            .unwrap_or("")
            .as_bytes(),
    ] {
        hash.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(part);
    }
    hash.update(value.endpoint_port.to_be_bytes());
    hash.update(value.database_oid.to_be_bytes());
    hash.update(value.catalog_digest);
    base16ct::lower::encode_string(&hash.finalize())
}

#[cfg(test)]
mod tests;

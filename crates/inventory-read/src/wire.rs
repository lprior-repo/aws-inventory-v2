use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use serde::{Deserialize, Serialize};

use crate::ReadError;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Key {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
}

impl From<&ResourceKey> for Key {
    fn from(key: &ResourceKey) -> Self {
        Self {
            account: key.account.to_string(),
            region: key.region.as_str().to_owned(),
            kind: key.kind.to_string(),
            id: key.id.to_string(),
        }
    }
}

impl Key {
    pub(crate) fn typed(&self) -> Result<ResourceKey, ReadError> {
        Ok(ResourceKey {
            account: AccountId::parse(&self.account).map_err(|_| ReadError::Cursor)?,
            region: Region::parse(&self.region).map_err(|_| ReadError::Cursor)?,
            kind: Kind::parse(&self.kind).map_err(|_| ReadError::Cursor)?,
            id: ResourceId::parse(&self.id).map_err(|_| ReadError::Cursor)?,
        })
    }
}

#[derive(Serialize)]
pub(crate) struct Header<'a> {
    #[serde(flatten)]
    pub key: Key,
    pub name: &'a Option<String>,
    pub content_hash: String,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
}

pub(crate) fn header(row: &crate::ResourceHeader) -> Header<'_> {
    Header {
        key: Key::from(&row.key),
        name: &row.name,
        content_hash: base16ct::lower::encode_string(row.content_hash.as_bytes()),
        first_seen_ms: row.first_seen_ms,
        last_changed_ms: row.last_changed_ms,
    }
}

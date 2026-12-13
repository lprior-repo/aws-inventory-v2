mod builder;
mod containers;
mod encode;
mod error;
mod exclusions;
mod extract;
mod hash;
mod iter;
mod member_exclusions;
mod readers;
mod selected;
mod skip;
mod structure;
#[cfg(test)]
mod tests;
mod value;

pub use builder::{BuildError, RecordBuilder};
pub use containers::{ListRef, MapRef};
pub use error::RecordError;
pub use exclusions::{Exclusions, MapKeyExclusion};
pub use hash::{ContentHash, selected_content_hash};
pub use member_exclusions::MemberExclusions;
pub use selected::{SCALAR_ITEM_NAME, scalar_item, scalar_record};
pub use value::{FieldId, Float, Key, KeyRef, Time, Value, ValueKind, ValueRef};

pub const MAX_RECORD_BYTES: usize = 16_777_216;

pub const MAX_DEPTH: usize = 32;

pub const FORMAT_VERSION: u8 = 1;

pub(crate) fn read_one(bytes: &[u8]) -> Result<(ValueRef<'_>, usize), RecordError> {
    let mut decoder = minicbor::Decoder::new(bytes);
    let value = readers::read_value(&mut decoder)?;
    Ok((value, decoder.position()))
}
pub fn encode_list(items: &[Value]) -> Result<Vec<u8>, RecordError> {
    encode::encode_list_record(items)
}

pub fn encode_container(value: &Value, max_bytes: usize) -> Result<Vec<u8>, RecordError> {
    if !matches!(value, Value::Map(_)) {
        return Err(RecordError::NotMap);
    }
    encode::encode(value, max_bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record(Vec<u8>);

impl Record {
    pub fn encode(value: &Value) -> Result<Self, RecordError> {
        if !matches!(value, Value::Map(_)) {
            return Err(RecordError::NotMap);
        }
        encode::encode(value, MAX_RECORD_BYTES).map(Self)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, RecordError> {
        validate(&bytes)?;
        Ok(Self(bytes))
    }

    /// Copies only the selected map when its encoding is already canonical.
    /// Other inputs use the regular conversion, including its validation errors.
    pub fn from_map_ref(map: MapRef<'_>) -> Result<Self, RecordError> {
        if let Some(bytes) = extract::canonical_bytes(map) {
            return Ok(Self(bytes.to_vec()));
        }
        Self::encode(&ValueRef::Map(map).to_value()?)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    pub fn root(&self) -> MapRef<'_> {
        MapRef { bytes: &self.0 }
    }

    pub fn content_hash(&self, exclusions: &Exclusions) -> Result<ContentHash, RecordError> {
        hash::compute(self, exclusions)
    }
}

fn container_depth(depth: usize) -> Result<usize, RecordError> {
    depth
        .checked_add(1)
        .filter(|next| *next <= MAX_DEPTH)
        .ok_or(RecordError::DepthLimit)
}

fn validate(bytes: &[u8]) -> Result<(), RecordError> {
    validate_with_depth(bytes, None, MAX_RECORD_BYTES)
}

fn validate_with_depth(
    bytes: &[u8],
    limit: Option<usize>,
    max_bytes: usize,
) -> Result<(), RecordError> {
    if bytes.len() > max_bytes {
        return Err(RecordError::SizeLimit);
    }
    let mut decoder = minicbor::Decoder::new(bytes);
    if !matches!(
        decoder.datatype()?,
        minicbor::data::Type::Map | minicbor::data::Type::MapIndef
    ) {
        return Err(RecordError::NotMap);
    }
    structure::validate(&mut decoder, limit)?;
    if decoder.position() != bytes.len() {
        return Err(RecordError::NotOneItem {
            offset: decoder.position(),
        });
    }
    Ok(())
}

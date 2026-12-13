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

    /// Canonicalizes a map and adds a text field without building an owned value tree.
    /// The field must be absent; callers that support inherited values should
    /// validate those values before calling this method.
    pub fn from_map_ref_with_text_field(
        map: MapRef<'_>,
        field: FieldId,
        text: &str,
    ) -> Result<Self, RecordError> {
        if let Some(source) = extract::canonical_bytes(map) {
            return insert_text_field(source, field, text);
        }
        let source = Self::from_map_ref(map)?;
        insert_text_field(source.as_bytes(), field, text)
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

fn insert_text_field(source: &[u8], field: FieldId, text: &str) -> Result<Record, RecordError> {
    let mut decoder = minicbor::Decoder::new(source);
    let old_count = decoder.map()?.ok_or(RecordError::Encode)?;
    let old_header_len = decoder.position();
    let new_count = old_count.checked_add(1).ok_or(RecordError::SizeLimit)?;

    // Map counts and unsigned integers have the same CBOR header length.
    // Check the total before allocating, including 23 -> 24 field transitions.
    let capacity = source
        .len()
        .checked_sub(old_header_len)
        .and_then(|size| size.checked_add(minicbor::len(new_count)))
        .and_then(|size| size.checked_add(minicbor::len(field.value())))
        .and_then(|size| size.checked_add(minicbor::len(text)))
        .filter(|size| *size <= MAX_RECORD_BYTES)
        .ok_or(RecordError::SizeLimit)?;
    // The source has already been checked for canonical ordering. Once a
    // larger key is reached the remaining suffix can be copied verbatim.
    let mut split = old_header_len;
    for _ in 0..old_count {
        let key = readers::read_key(&mut decoder)?;
        if key == KeyRef::Field(field) {
            return Err(RecordError::DuplicateKey { offset: split });
        }
        if key > KeyRef::Field(field) {
            break;
        }
        skip::value(&mut decoder)?;
        split = decoder.position();
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(capacity)
        .map_err(|_| RecordError::Allocation)?;
    minicbor::Encoder::new(&mut bytes)
        .map(new_count)
        .map_err(|_| RecordError::Encode)?;
    bytes.extend_from_slice(
        source
            .get(old_header_len..split)
            .ok_or(RecordError::Encode)?,
    );
    minicbor::Encoder::new(&mut bytes)
        .u32(field.value())
        .and_then(|encoder| encoder.str(text))
        .map_err(|_| RecordError::Encode)?;
    bytes.extend_from_slice(source.get(split..).ok_or(RecordError::Encode)?);
    Ok(Record(bytes))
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

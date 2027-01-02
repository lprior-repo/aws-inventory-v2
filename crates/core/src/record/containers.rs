mod indexed;

use super::{FieldId, KeyRef, RecordError, ValueKind, ValueRef, iter, readers, skip, structure};
use minicbor::Decoder;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug)]
pub struct ListRef<'a> {
    pub(super) bytes: &'a [u8],
}

#[derive(Clone, Copy, Debug)]
pub struct MapRef<'a> {
    pub(super) bytes: &'a [u8],
}
impl<'a> MapRef<'a> {
    pub fn as_bytes(self) -> Result<&'a [u8], RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        skip::value(&mut decoder)?;
        self.bytes
            .get(..decoder.position())
            .ok_or_else(|| RecordError::Missing {
                offset: decoder.position(),
            })
    }

    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, RecordError> {
        super::validate(bytes)?;
        Ok(Self { bytes })
    }

    pub fn from_bytes_bounded(bytes: &'a [u8]) -> Result<Self, RecordError> {
        Self::from_container_bytes(bytes, super::MAX_RECORD_BYTES)
    }

    pub fn from_container_bytes(bytes: &'a [u8], max_bytes: usize) -> Result<Self, RecordError> {
        super::validate_with_depth(bytes, Some(super::MAX_DEPTH), max_bytes)?;
        Ok(Self { bytes })
    }

    pub fn get_field(self, id: FieldId) -> Result<Option<ValueRef<'a>>, RecordError> {
        self.get_key(KeyRef::Field(id))
    }

    pub fn get_name(self, name: &str) -> Result<Option<ValueRef<'a>>, RecordError> {
        self.get_key(KeyRef::Name(name))
    }
    fn get_key(self, key: KeyRef<'_>) -> Result<Option<ValueRef<'a>>, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.map()?, 0)?;
        let Some(result) = (0..count).find_map(|_| {
            let found = match readers::read_key(&mut decoder) {
                Ok(found) => found,
                Err(err) => return Some(Err(err)),
            };
            match found.cmp(&key) {
                Ordering::Greater => Some(Ok(None)),
                Ordering::Equal => Some(readers::read_value(&mut decoder).map(Some)),
                Ordering::Less => skip::value(&mut decoder).err().map(Err),
            }
        }) else {
            return Ok(None);
        };
        result
    }

    pub fn get_typed(
        self,
        id: FieldId,
        expected: ValueKind,
    ) -> Result<Option<ValueRef<'a>>, RecordError> {
        let Some(value) = self.get_field(id)? else {
            return Ok(None);
        };
        let found = value.kind();
        if found == expected {
            return Ok(Some(value));
        }
        Err(RecordError::KindMismatch {
            field: id,
            expected,
            found,
        })
    }

    pub fn count(self) -> Result<usize, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.map()?, 0)?;
        usize::try_from(count).map_err(|_| RecordError::SizeLimit)
    }

    pub fn try_iter(
        self,
    ) -> Result<impl Iterator<Item = Result<(KeyRef<'a>, ValueRef<'a>), RecordError>>, RecordError>
    {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.map()?, 0)?;
        Ok(iter::entries(decoder, count, |item_decoder| {
            Ok((
                readers::read_key(item_decoder)?,
                readers::read_value(item_decoder)?,
            ))
        }))
    }

    /// Returns a new [`Record`] with a single top-level text field replaced in-place at the
    /// encoded byte level, copying all other map entries verbatim without decoding them.
    pub fn replace_text_field(
        self,
        field: FieldId,
        replacement: &str,
    ) -> Result<super::Record, RecordError> {
        let target = KeyRef::Field(field);
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.map()?, 0)?;
        let found_span = find_text_field(&mut decoder, count, target, field)?;
        let (val_start, val_end) = found_span.ok_or_else(|| RecordError::Missing {
            offset: decoder.position(),
        })?;
        let mut encoded = Vec::new();
        minicbor::Encoder::new(&mut encoded)
            .str(replacement)
            .map_err(|_| RecordError::Allocation)?;
        let prefix = self
            .bytes
            .get(..val_start)
            .ok_or(RecordError::Missing { offset: val_start })?;
        let suffix = self
            .bytes
            .get(val_end..)
            .ok_or(RecordError::Missing { offset: val_end })?;
        let new_len = prefix
            .len()
            .checked_add(encoded.len())
            .and_then(|n| n.checked_add(suffix.len()))
            .ok_or(RecordError::SizeLimit)?;
        if new_len > super::MAX_RECORD_BYTES {
            return Err(RecordError::SizeLimit);
        }
        let mut out = Vec::new();
        out.try_reserve_exact(new_len)
            .map_err(|_| RecordError::Allocation)?;
        out.extend_from_slice(prefix);
        out.extend_from_slice(&encoded);
        out.extend_from_slice(suffix);
        Ok(super::Record(out))
    }
}

fn find_text_field(
    decoder: &mut Decoder<'_>,
    count: u64,
    target: KeyRef<'_>,
    field: FieldId,
) -> Result<Option<(usize, usize)>, RecordError> {
    for _ in 0..count {
        let key = readers::read_key(decoder)?;
        let val_start = decoder.position();
        match key.cmp(&target) {
            Ordering::Equal => return text_field_span(decoder, val_start, field).map(Some),
            Ordering::Greater => return Ok(None),
            Ordering::Less => skip::value(decoder)?,
        }
    }
    Ok(None)
}

fn text_field_span(
    decoder: &mut Decoder<'_>,
    val_start: usize,
    field: FieldId,
) -> Result<(usize, usize), RecordError> {
    let existing = readers::read_value(decoder)?;
    if existing.kind() != ValueKind::Text {
        return Err(RecordError::KindMismatch {
            field,
            expected: ValueKind::Text,
            found: existing.kind(),
        });
    }
    Ok((val_start, decoder.position()))
}
impl<'a> ListRef<'a> {
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, RecordError> {
        if bytes.len() > super::MAX_RECORD_BYTES {
            return Err(RecordError::SizeLimit);
        }
        readers::definite(Decoder::new(bytes).array()?, 0)?;
        let mut decoder = Decoder::new(bytes);
        structure::validate(&mut decoder, None)?;
        if decoder.position() != bytes.len() {
            return Err(RecordError::NotOneItem {
                offset: decoder.position(),
            });
        }
        Ok(Self { bytes })
    }

    pub fn get(self, index: usize) -> Result<Option<ValueRef<'a>>, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.array()?, 0)?;
        let target = u64::try_from(index).map_err(|_| RecordError::SizeLimit)?;
        if target >= count {
            return Ok(None);
        }
        (0..target).try_for_each(|_| skip::value(&mut decoder))?;
        readers::read_value(&mut decoder).map(Some)
    }

    pub fn try_iter(
        self,
    ) -> Result<impl Iterator<Item = Result<ValueRef<'a>, RecordError>>, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.array()?, 0)?;
        Ok(iter::entries(decoder, count, readers::read_value))
    }

    pub fn count(self) -> Result<usize, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.array()?, 0)?;
        usize::try_from(count).map_err(|_| RecordError::SizeLimit)
    }

    pub fn header_len(self) -> Result<usize, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        readers::definite(decoder.array()?, 0)?;
        Ok(decoder.position())
    }

    #[must_use]
    pub const fn encoded_storage(self) -> &'a [u8] {
        self.bytes
    }

    pub fn encoded_bytes(self) -> Result<&'a [u8], RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.array()?, 0)?;
        (0..count).try_for_each(|_| skip::value(&mut decoder))?;
        self.bytes
            .get(..decoder.position())
            .ok_or_else(|| RecordError::Missing {
                offset: decoder.position(),
            })
    }

    pub fn encoded_item_offsets(self) -> Result<Vec<u32>, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.array()?, 0)?;
        (0..count)
            .map(|_| {
                let offset =
                    u32::try_from(decoder.position()).map_err(|_| RecordError::SizeLimit)?;
                skip::value(&mut decoder)?;
                Ok(offset)
            })
            .collect()
    }
}

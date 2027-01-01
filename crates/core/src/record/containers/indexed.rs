use super::{KeyRef, MapRef, RecordError, ValueRef, iter, readers, skip};
use minicbor::Decoder;

impl<'a> MapRef<'a> {
    pub(crate) fn field_positions(
        self,
    ) -> Result<impl Iterator<Item = Result<(KeyRef<'a>, usize), RecordError>>, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.map()?, 0)?;
        Ok(iter::entries(decoder, count, |item_decoder| {
            let key = readers::read_key(item_decoder)?;
            let position = item_decoder.position();
            skip::value(item_decoder)?;
            Ok((key, position))
        }))
    }

    pub(crate) fn from_bytes_bounded_positions<const N: usize>(
        bytes: &'a [u8],
    ) -> Result<(Self, [u32; N]), RecordError> {
        if bytes.len() > super::super::MAX_RECORD_BYTES {
            return Err(RecordError::SizeLimit);
        }
        let mut decoder = Decoder::new(bytes);
        if !matches!(
            decoder.datatype()?,
            minicbor::data::Type::Map | minicbor::data::Type::MapIndef
        ) {
            return Err(RecordError::NotMap);
        }
        let count = readers::definite(decoder.map()?, 0)?;
        let mut positions = [0_u32; N];
        let mut previous: Option<KeyRef<'a>> = None;
        let child_limit = super::super::MAX_DEPTH.saturating_sub(1);
        for _ in 0..count {
            let key_offset = decoder.position();
            let key = readers::read_key(&mut decoder)?;
            if let Some(prev) = previous {
                validate_key_order(key.cmp(&prev), key_offset)?;
            }
            previous = Some(key);
            let value_pos = decoder.position();
            if let KeyRef::Field(id) = key
                && let Ok(index) = usize::try_from(id.value())
                && let Some(slot) = positions.get_mut(index)
            {
                *slot = u32::try_from(value_pos).map_err(|_| RecordError::SizeLimit)?;
            }
            super::structure::validate(&mut decoder, Some(child_limit))?;
        }
        if decoder.position() != bytes.len() {
            return Err(RecordError::NotOneItem {
                offset: decoder.position(),
            });
        }
        Ok((Self { bytes }, positions))
    }

    pub(crate) fn indexed_value(self, position: usize) -> Result<ValueRef<'a>, RecordError> {
        self.bytes
            .get(position..)
            .ok_or(RecordError::Missing { offset: position })?;
        let mut decoder = Decoder::new(self.bytes);
        decoder.set_position(position);
        readers::read_value(&mut decoder)
    }

    pub(crate) fn indexed_raw_list(
        self,
        position: usize,
    ) -> Result<Option<super::ListRef<'a>>, RecordError> {
        let bytes = self
            .bytes
            .get(position..)
            .ok_or(RecordError::Missing { offset: position })?;
        let mut decoder = Decoder::new(bytes);
        if decoder.datatype()? != minicbor::data::Type::Array {
            return Ok(None);
        }
        readers::definite(decoder.array()?, 0)?;
        Ok(Some(super::ListRef { bytes }))
    }
}

const fn validate_key_order(order: std::cmp::Ordering, offset: usize) -> Result<(), RecordError> {
    use std::cmp::Ordering;
    match order {
        Ordering::Equal => Err(RecordError::DuplicateKey { offset }),
        Ordering::Less => Err(RecordError::KeyOutOfOrder { offset }),
        Ordering::Greater => Ok(()),
    }
}

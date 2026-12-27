use super::{KeyRef, MapRef, RecordError, ValueRef, iter, readers, skip};
use minicbor::Decoder;

impl<'a> MapRef<'a> {
    pub(crate) fn field_positions(
        self,
    ) -> Result<impl Iterator<Item = Result<(KeyRef<'a>, usize), RecordError>>, RecordError> {
        let mut decoder = Decoder::new(self.bytes);
        let count = readers::definite(decoder.map()?, 0)?;
        Ok(iter::entries(decoder, count, |decoder| {
            let key = readers::read_key(decoder)?;
            let position = decoder.position();
            skip::value(decoder)?;
            Ok((key, position))
        }))
    }

    pub(crate) fn indexed_value(self, position: usize) -> Result<ValueRef<'a>, RecordError> {
        self.bytes
            .get(position..)
            .ok_or(RecordError::Missing { offset: position })?;
        let mut decoder = Decoder::new(self.bytes);
        decoder.set_position(position);
        readers::read_value(&mut decoder)
    }
}

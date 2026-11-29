//! Crate-private positional access for validation indexes. Indexing skips the
//! value exactly like `get_field`: unknown or unused values remain opaque.

use super::{KeyRef, MapRef, RecordError, ValueRef, iter, readers, skip};
use minicbor::Decoder;

impl<'a> MapRef<'a> {
    /// Borrow the start of each field value without decoding it. Map views can
    /// contain generic values that are legal to skip but unsupported to read.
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

    /// Read a position supplied by `field_positions`. Keeping the original
    /// decoder input preserves exact error offsets and borrowed container tails.
    pub(crate) fn indexed_value(self, position: usize) -> Result<ValueRef<'a>, RecordError> {
        self.bytes
            .get(position..)
            .ok_or(RecordError::Missing { offset: position })?;
        let mut decoder = Decoder::new(self.bytes);
        decoder.set_position(position);
        readers::read_value(&mut decoder)
    }
}

use super::{MapRef, Record, RecordError, ValueRef, extract};
use std::borrow::Cow;

/// Read-only access to a row, independent of whether it has been persisted.
pub trait RecordRead: Sync {
    fn root(&self) -> MapRef<'_>;
}

impl RecordRead for Record {
    fn root(&self) -> MapRef<'_> {
        self.root()
    }
}

/// A bounded row borrowed from a response or owned after a transformation.
/// Only the selected map's bytes are retained, excluding subsequent siblings.
pub struct RecordView<'a>(Cow<'a, [u8]>);

impl<'a> RecordView<'a> {
    /// Validate even rows later dropped by a filter. Noncanonical maps use
    /// the same conversion and errors as Record::from_map_ref.
    pub fn from_map_ref(map: MapRef<'a>) -> Result<Self, RecordError> {
        if let Some(bytes) = extract::canonical_bytes(map) {
            return Ok(Self(Cow::Borrowed(bytes)));
        }
        Ok(Record::encode(&ValueRef::Map(map).to_value()?)?.into())
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn into_record(self) -> Record {
        Record(self.0.into_owned())
    }
}

impl<'a> From<&'a Record> for RecordView<'a> {
    fn from(record: &'a Record) -> Self {
        Self(Cow::Borrowed(record.as_bytes()))
    }
}

impl From<Record> for RecordView<'_> {
    fn from(record: Record) -> Self {
        Self(Cow::Owned(record.into_bytes()))
    }
}

impl RecordRead for RecordView<'_> {
    fn root(&self) -> MapRef<'_> {
        MapRef { bytes: &self.0 }
    }
}

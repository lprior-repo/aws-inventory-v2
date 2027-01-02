use super::{MapRef, Record, RecordError, ValueRef, extract};
use std::borrow::Cow;

pub trait RecordRead: Sync {
    fn root(&self) -> MapRef<'_>;
}

impl RecordRead for Record {
    fn root(&self) -> MapRef<'_> {
        MapRef {
            bytes: self.as_bytes(),
        }
    }
}

pub struct RecordView<'a>(Cow<'a, [u8]>);

impl<'a> RecordView<'a> {
    pub fn from_map_ref(map: MapRef<'a>) -> Result<Self, RecordError> {
        if let Some(bytes) = extract::canonical_bytes(map) {
            return Ok(Self(Cow::Borrowed(bytes)));
        }
        Ok(Record::encode(&ValueRef::Map(map).to_value()?)?.into())
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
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

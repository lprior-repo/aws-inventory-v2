use super::{RuntimeCatalogError, metadata};
use crate::record::{FieldId, MapRef, ValueRef};

pub(super) fn read(
    version: i64,
    fields: MapRef<'_>,
) -> Result<Option<Box<str>>, RuntimeCatalogError> {
    let Some(value) = fields.get_field(FieldId::new(27)?)? else {
        return Ok(None);
    };
    if version < 7 {
        return Err(RuntimeCatalogError::Capability);
    }
    let ValueRef::Text(group) = value else {
        return Err(RuntimeCatalogError::Capability);
    };
    if group.is_empty()
        || group.len() > 32
        || !group.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(Some(group.into()))
}

pub(super) fn fields(version: i64, fields: MapRef<'_>) -> Result<(), RuntimeCatalogError> {
    if version < 7 {
        metadata::only_fields(
            fields,
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
                24, 25, 26,
            ],
        )
    } else {
        metadata::only_fields(
            fields,
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
                24, 25, 26, 27,
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Key, Record, Value};
    use std::collections::BTreeMap;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn record(value: Option<Value>) -> Result<Record, crate::record::RecordError> {
        let mut fields = BTreeMap::new();
        if let Some(value) = value {
            fields.insert(Key::Field(FieldId::new(27)?), value);
        }
        Record::encode(&Value::Map(fields))
    }

    #[test]
    fn absent_group_preserves_every_supported_legacy_default() -> TestResult {
        let record = record(None)?;
        for version in [4, 5, 6, 7] {
            fields(version, record.root())?;
            assert_eq!(read(version, record.root())?, None);
        }
        Ok(())
    }

    #[test]
    fn reviewed_group_requires_the_new_metadata_version() -> TestResult {
        let record = record(Some(Value::Text("shared_read-1".into())))?;
        for version in [4, 5, 6] {
            assert!(fields(version, record.root()).is_err());
            assert!(read(version, record.root()).is_err());
        }
        fields(7, record.root())?;
        assert_eq!(read(7, record.root())?.as_deref(), Some("shared_read-1"));
        Ok(())
    }

    #[test]
    fn groups_reject_invalid_types_separator_injection_and_oversize() -> TestResult {
        for value in [
            Value::Null,
            Value::Int(1),
            Value::Bool(true),
            Value::List(Vec::new()),
        ] {
            assert!(read(7, record(Some(value))?.root()).is_err());
        }
        for value in ["", "Read", "a/b", "a:b", "a b", "é", "read\n"] {
            assert!(read(7, record(Some(Value::Text(value.into())))?.root()).is_err());
        }
        assert!(read(7, record(Some(Value::Text("a".repeat(32))))?.root()).is_ok());
        assert!(read(7, record(Some(Value::Text("a".repeat(33))))?.root()).is_err());
        Ok(())
    }
}

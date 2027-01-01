use super::RuntimeCatalogError;
use super::metadata::IndexedFields;
use crate::record::ValueRef;

pub(super) fn read(
    version: i64,
    fields: &IndexedFields<'_, 27>,
) -> Result<Option<Box<str>>, RuntimeCatalogError> {
    let Some(value) = fields.get(27)? else {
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

pub(super) fn fields(
    version: i64,
    fields: &IndexedFields<'_, 27>,
) -> Result<(), RuntimeCatalogError> {
    if version < 7 {
        fields.only_fields(&[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25, 26,
        ])
    } else {
        fields.only_fields(&[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25, 26, 27,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{FieldId, Key, Record, Value};
    use std::collections::BTreeMap;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn record(value: Option<Value>) -> Result<Record, crate::record::RecordError> {
        let mut fields = BTreeMap::new();
        if let Some(present_value) = value {
            fields.insert(Key::Field(FieldId::new(27)?), present_value);
        }
        Record::encode(&Value::Map(fields))
    }

    #[test]
    fn absent_group_preserves_every_supported_legacy_default() -> TestResult {
        let record = record(None)?;
        let indexed = IndexedFields::<27>::new(record.root())?;
        for version in [4, 5, 6, 7, 8, 9] {
            fields(version, &indexed)?;
            assert_eq!(read(version, &indexed)?, None);
        }
        Ok(())
    }

    #[test]
    fn reviewed_group_requires_the_new_metadata_version() -> TestResult {
        let record = record(Some(Value::Text("shared_read-1".into())))?;
        let indexed = IndexedFields::<27>::new(record.root())?;
        for version in [4, 5, 6] {
            assert!(fields(version, &indexed).is_err());
            assert!(read(version, &indexed).is_err());
        }
        for version in [7, 8, 9] {
            fields(version, &indexed)?;
            assert_eq!(read(version, &indexed)?.as_deref(), Some("shared_read-1"));
        }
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
            let record = record(Some(value))?;
            let indexed = IndexedFields::<27>::new(record.root())?;
            assert!(read(7, &indexed).is_err());
        }
        for value in ["", "Read", "a/b", "a:b", "a b", "é", "read\n"] {
            let record = record(Some(Value::Text(value.into())))?;
            let indexed = IndexedFields::<27>::new(record.root())?;
            assert!(read(7, &indexed).is_err());
        }
        let valid = record(Some(Value::Text("a".repeat(32))))?;
        let valid_index = IndexedFields::<27>::new(valid.root())?;
        assert!(read(7, &valid_index).is_ok());
        let oversized = record(Some(Value::Text("a".repeat(33))))?;
        let oversized_index = IndexedFields::<27>::new(oversized.root())?;
        assert!(read(7, &oversized_index).is_err());
        Ok(())
    }
}

use crate::{
    catalog::{CatalogError, CatalogKey, runtime::BindingValue},
    record::{MapRef, ValueRef},
};

const MAX_VALUES: usize = 65_536;

const _: () = assert!(MAX_VALUES > 0);
const _: () = assert!(MAX_VALUES < usize::MAX);

pub(super) fn first<'a>(map: MapRef<'a>, kind: &str) -> Result<Option<ValueRef<'a>>, CatalogError> {
    validate(map, kind)?;
    match map.get_field(CatalogKey::EnumValues.field()?)? {
        Some(ValueRef::List(values)) => Ok(values.try_iter()?.next().transpose()?),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Ok(None),
    }
}

pub(super) fn validate(map: MapRef<'_>, kind: &str) -> Result<(), CatalogError> {
    validate_value(map.get_field(CatalogKey::EnumValues.field()?)?, kind)
}

pub(super) fn validate_value(values: Option<ValueRef<'_>>, kind: &str) -> Result<(), CatalogError> {
    let Some(present_values) = values else {
        return Ok(());
    };
    if matches!(present_values, ValueRef::Null) && kind == "string" {
        return Ok(());
    }
    let ValueRef::List(list_values) = present_values else {
        return Err(CatalogError::Field(CatalogKey::EnumValues));
    };
    if !matches!(kind, "string" | "enum" | "intEnum") {
        return Err(CatalogError::Field(CatalogKey::EnumValues));
    }
    list_values
        .try_iter()?
        .take(MAX_VALUES.saturating_add(1))
        .enumerate()
        .try_fold(0usize, |bytes, (index, value)| {
            bounded(kind, &value?, bytes, index)
        })
        .map(|_| ())
}

pub(super) fn accepts(
    map: MapRef<'_>,
    kind: &str,
    expected: ValueRef<'_>,
) -> Result<bool, CatalogError> {
    let Some(values) = map.get_field(CatalogKey::EnumValues.field()?)? else {
        return Ok(!matches!(kind, "string" | "enum" | "intEnum"));
    };
    if matches!(values, ValueRef::Null) && kind == "string" {
        return Ok(true);
    }
    let ValueRef::List(list_values) = values else {
        return Err(CatalogError::Field(CatalogKey::EnumValues));
    };
    list_values
        .try_iter()?
        .take(MAX_VALUES.saturating_add(1))
        .enumerate()
        .try_fold((false, 0usize), |(found, bytes), (index, value)| {
            let resolved_value = value?;
            let resolved_bytes = bounded(kind, &resolved_value, bytes, index)?;
            let matches = match (expected, resolved_value) {
                (ValueRef::Text(text_expected), ValueRef::Text(candidate)) => {
                    text_expected == candidate
                }
                (ValueRef::Int(int_expected), ValueRef::Int(candidate)) => {
                    int_expected == candidate
                }
                _ => false,
            };
            Ok((found || matches, resolved_bytes))
        })
        .map(|(found, _)| found)
}
fn bounded(
    kind: &str,
    value: &ValueRef<'_>,
    bytes: usize,
    index: usize,
) -> Result<usize, CatalogError> {
    if index >= MAX_VALUES {
        return Err(CatalogError::Field(CatalogKey::EnumValues));
    }
    match (kind, *value) {
        ("string" | "enum", ValueRef::Text(text_value)) => {
            let inner_bytes = bytes
                .checked_add(text_value.len())
                .ok_or(CatalogError::Field(CatalogKey::EnumValues))?;
            if text_value.len() > BindingValue::MAX_STRING
                || inner_bytes > BindingValue::MAX_TEXT_BYTES
            {
                return Err(CatalogError::Field(CatalogKey::EnumValues));
            }
            Ok(inner_bytes)
        }
        ("intEnum", ValueRef::Int(matched_value)) if i32::try_from(matched_value).is_ok() => {
            Ok(bytes)
        }
        _ => Err(CatalogError::Field(CatalogKey::EnumValues)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Key, Record, Value};
    use std::collections::BTreeMap;
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn accepts(
        values: Option<Value>,
        kind: &str,
        expected: ValueRef<'_>,
    ) -> Result<bool, CatalogError> {
        let fields = match values {
            Some(present_values) => {
                BTreeMap::from([(Key::Field(CatalogKey::EnumValues.field()?), present_values)])
            }
            None => BTreeMap::new(),
        };
        let record = Record::encode(&Value::Map(fields))?;
        super::validate(record.root(), kind)?;
        super::accepts(record.root(), kind, expected)
    }

    #[test]
    fn given_enum_wire_order_when_first_requested_then_exact_first_value_is_borrowed() -> TestResult
    {
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(CatalogKey::EnumValues.field()?),
            Value::List(vec![
                Value::Text("second".into()),
                Value::Text("first".into()),
            ]),
        )])))?;
        let text = match super::first(record.root(), "enum")? {
            Some(ValueRef::Text(text)) => Some(text),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => None,
        };
        assert_eq!(text, Some("second"));
        let converted_record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(CatalogKey::EnumValues.field()?),
            Value::List(vec![Value::Int(7), Value::Int(2)]),
        )])))?;
        let integer = match super::first(converted_record.root(), "intEnum")? {
            Some(ValueRef::Int(integer)) => Some(integer),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => None,
        };
        assert_eq!(integer, Some(7));
        let resolved_record = Record::encode(&Value::Map(BTreeMap::new()))?;
        assert!(super::first(resolved_record.root(), "string")?.is_none());
        Ok(())
    }

    #[test]
    fn given_empty_or_invalid_enum_metadata_when_first_requested_then_absence_or_exact_error_is_returned()
    -> TestResult {
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(CatalogKey::EnumValues.field()?),
            Value::List(Vec::new()),
        )])))?;
        assert!(super::first(record.root(), "enum")?.is_none());
        let error = super::first(record.root(), "structure")
            .err()
            .ok_or("expected an error")?;
        assert_eq!(error.to_string(), "invalid catalog field EnumValues");
        let converted_record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(CatalogKey::EnumValues.field()?),
            Value::Text("wrong".into()),
        )])))?;
        let next_error = super::first(converted_record.root(), "enum")
            .err()
            .ok_or("expected an error")?;
        assert_eq!(next_error.to_string(), "invalid catalog field EnumValues");
        Ok(())
    }

    #[test]
    fn given_versioned_enum_metadata_when_absent_then_only_explicitly_unconstrained_strings_remain_usable()
    -> TestResult {
        assert!(!accepts(None, "enum", ValueRef::Text("anything"))?);
        assert!(!accepts(None, "intEnum", ValueRef::Int(1))?);
        assert!(!accepts(None, "string", ValueRef::Text("anything"))?);
        assert!(accepts(
            Some(Value::Null),
            "string",
            ValueRef::Text("anything")
        )?);
        for kind in ["enum", "intEnum", "integer", "structure"] {
            assert!(matches!(
                accepts(Some(Value::Null), kind, ValueRef::Text("anything")),
                Err(CatalogError::Field(CatalogKey::EnumValues))
            ));
        }
        assert!(accepts(
            Some(Value::List(vec![Value::Text("wire".into())])),
            "enum",
            ValueRef::Text("wire")
        )?);
        assert!(!accepts(
            Some(Value::List(vec![Value::Text("wire".into())])),
            "enum",
            ValueRef::Text("WIRE")
        )?);
        assert!(accepts(
            Some(Value::List(vec![Value::Int(7)])),
            "intEnum",
            ValueRef::Int(7)
        )?);
        assert!(!accepts(
            Some(Value::List(vec![Value::Int(7)])),
            "intEnum",
            ValueRef::Int(6)
        )?);
        assert!(!accepts(
            Some(Value::List(vec![Value::Text("wire".into())])),
            "string",
            ValueRef::Text("other")
        )?);
        Ok(())
    }

    #[test]
    fn given_enum_metadata_when_strings_or_table_bytes_exceed_bounds_then_exact_field_error_is_returned()
    -> TestResult {
        assert!(accepts(
            Some(Value::List(vec![Value::Text(
                "x".repeat(BindingValue::MAX_STRING)
            )])),
            "enum",
            ValueRef::Text(&"x".repeat(BindingValue::MAX_STRING))
        )?);
        let over_string = accepts(
            Some(Value::List(vec![Value::Text(
                "x".repeat(BindingValue::MAX_STRING.saturating_add(1)),
            )])),
            "enum",
            ValueRef::Text("x"),
        );
        assert!(matches!(
            over_string,
            Err(CatalogError::Field(CatalogKey::EnumValues))
        ));
        let at_limit = vec![Value::Text("x".repeat(BindingValue::MAX_STRING)); 64];
        assert!(accepts(
            Some(Value::List(at_limit.clone())),
            "enum",
            ValueRef::Text(&"x".repeat(BindingValue::MAX_STRING))
        )?);
        let mut over_limit = at_limit;
        over_limit.push(Value::Text("x".into()));
        assert!(matches!(
            accepts(Some(Value::List(over_limit)), "enum", ValueRef::Text("x")),
            Err(CatalogError::Field(CatalogKey::EnumValues))
        ));
        Ok(())
    }

    #[test]
    fn given_enum_metadata_when_count_or_value_type_is_invalid_then_exact_field_error_is_returned()
    -> TestResult {
        assert!(accepts(
            Some(Value::List(vec![Value::Int(7); MAX_VALUES])),
            "intEnum",
            ValueRef::Int(7)
        )?);
        assert!(matches!(
            accepts(
                Some(Value::List(vec![
                    Value::Int(7);
                    MAX_VALUES.saturating_add(1)
                ])),
                "intEnum",
                ValueRef::Int(7)
            ),
            Err(CatalogError::Field(CatalogKey::EnumValues))
        ));
        for (kind, value) in [
            ("enum", Value::Int(7)),
            ("intEnum", Value::Text("7".into())),
            ("intEnum", Value::Int(i64::MAX)),
        ] {
            assert!(matches!(
                accepts(Some(Value::List(vec![value])), kind, ValueRef::Int(7)),
                Err(CatalogError::Field(CatalogKey::EnumValues))
            ));
        }
        Ok(())
    }
}

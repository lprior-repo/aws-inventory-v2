use super::{CompileError, Json};
use inventory_core::{
    catalog::CatalogKey,
    record::{FieldId, Key, Value},
};
use std::collections::BTreeMap;

const LENGTH: &str = "smithy.api#length";
const PATTERN: &str = "smithy.api#pattern";
const RANGE: &str = "smithy.api#range";
const MAX_PATTERN_BYTES: usize = 16_384;

pub(super) fn field(
    traits: &BTreeMap<String, Json>,
    integer: bool,
) -> Result<(CatalogKey, Value), CompileError> {
    let mut fields = BTreeMap::new();
    if let Some(length) = traits.get(LENGTH) {
        length_fields(length, &mut fields)?;
    }
    if let Some(pattern) = traits.get(PATTERN) {
        let inner_pattern = pattern
            .as_str()
            .filter(|text| text.len() <= MAX_PATTERN_BYTES)
            .ok_or_else(|| invalid(PATTERN))?;
        fields.insert(
            Key::Field(FieldId::new(3)?),
            Value::Text(inner_pattern.to_owned()),
        );
    }
    if integer {
        integer_range(traits.get(RANGE), &mut fields)?;
    }
    Ok((
        CatalogKey::ValueConstraints,
        if fields.is_empty() {
            Value::Null
        } else {
            Value::Map(fields)
        },
    ))
}

fn length_fields(length: &Json, fields: &mut BTreeMap<Key, Value>) -> Result<(), CompileError> {
    let object = length.as_object().ok_or_else(|| invalid(LENGTH))?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "min" | "max" | "unit"))
    {
        return Err(invalid(LENGTH));
    }
    let counted = match object.get("unit").map(Json::as_str) {
        None => true,
        Some(Some("bytes")) => false,
        Some(_) => return Err(invalid(LENGTH)),
    };
    let min = bound(length, "min")?;
    let max = bound(length, "max")?;
    if matches!((min, max), (Some(present_min), Some(present_max)) if present_min > present_max) {
        return Err(invalid(LENGTH));
    }
    for (id, value) in [(1, min), (2, max)] {
        if let Some(present_value) = value.filter(|_| counted) {
            fields.insert(Key::Field(FieldId::new(id)?), Value::Int(present_value));
        }
    }
    Ok(())
}

fn integer_range(
    range: Option<&Json>,
    fields: &mut BTreeMap<Key, Value>,
) -> Result<(), CompileError> {
    let Some(present_range) = range else {
        return Ok(());
    };
    let resolved_range = present_range.as_object().ok_or_else(|| invalid(RANGE))?;
    let mut bounds = RangeBounds::default();
    for (name, id) in [("min", 4), ("max", 5)] {
        if let Some(bound) = resolved_range.get(name) {
            record_range_bound(name, id, bound, fields, &mut bounds)?;
        }
    }
    if matches!((bounds.min, bounds.max), (Some(present_min), Some(present_max)) if present_min > present_max)
    {
        return Err(invalid(RANGE));
    }
    Ok(())
}

#[derive(Default)]
struct RangeBounds {
    min: Option<i64>,
    max: Option<i64>,
}

fn record_range_bound(
    name: &str,
    id: u32,
    bound: &Json,
    fields: &mut BTreeMap<Key, Value>,
    bounds: &mut RangeBounds,
) -> Result<(), CompileError> {
    if let Some(value) = bound.as_i64() {
        fields.insert(Key::Field(FieldId::new(id)?), Value::Int(value));
        if name == "min" {
            bounds.min = Some(value);
        } else {
            bounds.max = Some(value);
        }
        return Ok(());
    }
    if bound.is_number() {
        fields.insert(Key::Field(FieldId::new(6)?), Value::Bool(true));
        return Ok(());
    }
    Err(invalid(RANGE))
}

fn bound(length: &Json, key: &str) -> Result<Option<i64>, CompileError> {
    length
        .get(key)
        .map(|value| {
            value
                .as_i64()
                .filter(|item_value| *item_value >= 0)
                .ok_or_else(|| invalid(LENGTH))
        })
        .transpose()
}

fn invalid(trait_name: &str) -> CompileError {
    CompileError::Trait(trait_name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn given_source_length_and_pattern_when_compiled_then_exact_traits_are_retained() -> TestResult
    {
        let traits = BTreeMap::from([
            (LENGTH.into(), serde_json::json!({"min":0,"max":255})),
            (
                PATTERN.into(),
                serde_json::json!("^arn:aws:wisdom:[a-z0-9-]+:.*$"),
            ),
        ]);
        let (key, encoded) = field(&traits, false)?;
        assert_eq!(key, CatalogKey::ValueConstraints);
        assert_eq!(
            encoded,
            Value::Map(BTreeMap::from([
                (Key::Field(FieldId::new(1)?), Value::Int(0)),
                (Key::Field(FieldId::new(2)?), Value::Int(255)),
                (
                    Key::Field(FieldId::new(3)?),
                    Value::Text("^arn:aws:wisdom:[a-z0-9-]+:.*$".into())
                ),
            ]))
        );
        assert_eq!(
            field(&BTreeMap::new(), false)?,
            (CatalogKey::ValueConstraints, Value::Null)
        );
        Ok(())
    }

    #[test]
    fn given_malformed_source_constraints_when_compiled_then_catalog_creation_fails() {
        for length in [
            serde_json::json!(1),
            serde_json::json!({"min":-1}),
            serde_json::json!({"max":"4"}),
            serde_json::json!({"min":5,"max":4}),
            serde_json::json!({"minimum":1}),
            serde_json::json!({"max":4,"unit":"items"}),
            serde_json::json!({"max":4,"unit":1}),
            serde_json::json!({"min":5,"max":4,"unit":"bytes"}),
        ] {
            assert!(
                matches!(field(&BTreeMap::from([(LENGTH.into(), length)]), false),
                Err(CompileError::Trait(name)) if name == LENGTH)
            );
        }
        for pattern in [
            serde_json::json!(false),
            serde_json::json!("x".repeat(MAX_PATTERN_BYTES + 1)),
        ] {
            assert!(
                matches!(field(&BTreeMap::from([(PATTERN.into(), pattern)]), false),
                Err(CompileError::Trait(name)) if name == PATTERN)
            );
        }
    }

    #[test]
    fn given_a_byte_unit_length_when_compiled_then_no_count_bound_is_emitted() -> TestResult {
        let traits = BTreeMap::from([(
            LENGTH.into(),
            serde_json::json!({"max":8192,"unit":"bytes"}),
        )]);
        assert_eq!(
            field(&traits, false)?,
            (CatalogKey::ValueConstraints, Value::Null)
        );
        Ok(())
    }

    #[test]
    fn given_one_sided_length_traits_when_compiled_then_no_missing_bound_is_invented() -> TestResult
    {
        for (source, id, expected) in [
            (serde_json::json!({"min":0}), 1, 0),
            (serde_json::json!({"max":255}), 2, 255),
        ] {
            assert_eq!(
                field(&BTreeMap::from([(LENGTH.into(), source)]), false)?,
                (
                    CatalogKey::ValueConstraints,
                    Value::Map(BTreeMap::from([(
                        Key::Field(FieldId::new(id)?),
                        Value::Int(expected)
                    ),]))
                )
            );
        }
        assert_eq!(
            field(
                &BTreeMap::from([(LENGTH.into(), serde_json::json!({}))]),
                false
            )?,
            (CatalogKey::ValueConstraints, Value::Null)
        );
        Ok(())
    }

    #[test]
    fn given_empty_or_byte_bounded_patterns_when_compiled_then_the_exact_source_survives()
    -> TestResult {
        for pattern in [String::new(), "é".repeat(MAX_PATTERN_BYTES / 2)] {
            assert_eq!(
                field(
                    &BTreeMap::from([(PATTERN.into(), serde_json::json!(&pattern))]),
                    false
                )?,
                (
                    CatalogKey::ValueConstraints,
                    Value::Map(BTreeMap::from([(
                        Key::Field(FieldId::new(3)?),
                        Value::Text(pattern)
                    ),]))
                )
            );
        }
        Ok(())
    }

    #[test]
    fn given_pinned_shape_constraints_when_deserialized_then_exact_metadata_is_compiled()
    -> TestResult {
        let cases = [
            (
                serde_json::json!({"min":12,"max":12}),
                Some(r"^\d{12}$"),
                Some(12),
                Some(12),
            ),
            (
                serde_json::json!({"min":0,"max":1024}),
                None,
                Some(0),
                Some(1024),
            ),
            (
                serde_json::json!({"min":20,"max":2048}),
                Some(r"^arn:aws[0-9a-zA-Z_\-:\/]+$"),
                Some(20),
                Some(2048),
            ),
            (Json::Null, Some("^[a-z0-9]+$"), None, None),
        ];
        for (length, pattern, min, max) in cases {
            let mut traits = BTreeMap::new();
            if !length.is_null() {
                traits.insert(LENGTH, length);
            }
            if let Some(present_pattern) = pattern {
                traits.insert(PATTERN, serde_json::json!(present_pattern));
            }
            let shape: crate::smithy::model::Shape =
                serde_json::from_value(serde_json::json!({"type":"string","traits":traits}))?;
            let mut expected = BTreeMap::new();
            for (id, bound) in [(1, min), (2, max)] {
                if let Some(present_bound) = bound {
                    expected.insert(Key::Field(FieldId::new(id)?), Value::Int(present_bound));
                }
            }
            if let Some(present_pattern) = pattern {
                expected.insert(
                    Key::Field(FieldId::new(3)?),
                    Value::Text(present_pattern.into()),
                );
            }
            assert_eq!(
                field(&shape.traits, false)?,
                (CatalogKey::ValueConstraints, Value::Map(expected))
            );
        }
        Ok(())
    }

    #[test]
    fn given_pinned_access_member_length_when_deserialized_then_its_one_sided_bound_survives()
    -> TestResult {
        let member: crate::smithy::model::Member = serde_json::from_value(serde_json::json!({
            "target":"com.amazonaws.accessanalyzer#ActionsList",
            "traits":{"smithy.api#length":{"max":100}}
        }))?;
        let encoded = field(&member.traits, false)?;
        assert_eq!(
            encoded,
            (
                CatalogKey::ValueConstraints,
                Value::Map(BTreeMap::from([(
                    Key::Field(FieldId::new(2)?),
                    Value::Int(100)
                ),]))
            )
        );
        Ok(())
    }

    #[test]
    fn given_malformed_serialized_constraints_when_compiled_then_traits_are_not_discarded()
    -> TestResult {
        let cases = [
            (LENGTH, serde_json::json!(null)),
            (LENGTH, serde_json::json!({"max":"100"})),
            (LENGTH, serde_json::json!({"max":100,"unknown":0})),
            (LENGTH, serde_json::json!({"min":-1})),
            (LENGTH, serde_json::json!({"min":5,"max":4})),
            (LENGTH, serde_json::json!({"max":1.5})),
            (PATTERN, serde_json::json!(null)),
            (PATTERN, serde_json::json!({"pattern":"^[a-z0-9]+$"})),
            (PATTERN, serde_json::json!(false)),
        ];
        for (name, payload) in cases {
            let shape: crate::smithy::model::Shape = serde_json::from_value(
                serde_json::json!({"type":"string","traits":BTreeMap::from([(name, payload.clone())])}),
            )?;
            assert_eq!(shape.traits.get(name), Some(&payload));
            assert!(
                matches!(field(&shape.traits, false), Err(CompileError::Trait(trait_name)) if trait_name == name)
            );
        }
        Ok(())
    }

    #[test]
    fn given_integer_range_when_compiled_then_explicit_minima_and_maxima_are_retained() -> TestResult
    {
        for minimum in [i64::MIN, -7, 0, 10, i64::MAX] {
            let traits = BTreeMap::from([(RANGE.into(), serde_json::json!({"min":minimum}))]);
            assert_eq!(
                field(&traits, true)?,
                (
                    CatalogKey::ValueConstraints,
                    Value::Map(BTreeMap::from([(
                        Key::Field(FieldId::new(4)?),
                        Value::Int(minimum)
                    )]))
                )
            );
            assert_eq!(
                field(&traits, false)?,
                (CatalogKey::ValueConstraints, Value::Null)
            );
        }
        let traits = BTreeMap::from([(RANGE.into(), serde_json::json!({"max":20}))]);
        assert_eq!(
            field(&traits, true)?,
            (
                CatalogKey::ValueConstraints,
                Value::Map(BTreeMap::from([(
                    Key::Field(FieldId::new(5)?),
                    Value::Int(20)
                )]))
            )
        );
        Ok(())
    }

    #[test]
    fn given_reversed_integer_range_when_compiled_then_the_trait_is_rejected() -> TestResult {
        for range in [
            serde_json::json!({"min":5,"max":4}),
            serde_json::json!({"min":0,"max":-1}),
            serde_json::json!({"min":20,"max":19}),
        ] {
            let traits = BTreeMap::from([(RANGE.into(), range)]);
            assert!(
                matches!(field(&traits, true), Err(CompileError::Trait(name)) if name == RANGE)
            );
        }
        Ok(())
    }

    #[test]
    fn given_ordered_integer_range_when_compiled_then_both_bounds_survive() -> TestResult {
        let traits = BTreeMap::from([(RANGE.into(), serde_json::json!({"min":-7,"max":20}))]);
        assert_eq!(
            field(&traits, true)?,
            (
                CatalogKey::ValueConstraints,
                Value::Map(BTreeMap::from([
                    (Key::Field(FieldId::new(4)?), Value::Int(-7)),
                    (Key::Field(FieldId::new(5)?), Value::Int(20)),
                ]))
            )
        );
        Ok(())
    }

    #[test]
    fn given_unrepresentable_integer_range_when_compiled_then_marker_preserves_the_other_bound()
    -> TestResult {
        for minimum in [
            serde_json::json!(9223372036854775808_u64),
            serde_json::json!(1.5),
        ] {
            let traits =
                BTreeMap::from([(RANGE.into(), serde_json::json!({"min":minimum,"max":20}))]);
            assert_eq!(
                field(&traits, true)?,
                (
                    CatalogKey::ValueConstraints,
                    Value::Map(BTreeMap::from([
                        (Key::Field(FieldId::new(5)?), Value::Int(20)),
                        (Key::Field(FieldId::new(6)?), Value::Bool(true)),
                    ]))
                )
            );
        }
        Ok(())
    }
}

use std::fmt;

use aws_smithy_types::{base64, date_time::Format};
use inventory_core::catalog::TimestampFormat;
use inventory_core::record::{Key, Value};
use inventory_wire::{MemberIr, ServiceIr, ShapeIr, ShapeKind};
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use super::shared::{
    bool_value, bytes_value, float32_value, float64_value, int_value, list_items, map_entries,
    smithy_format, structure_members, text_value, time_value, timestamp_text, union_pick,
};
use super::{Capture, TestResult};

pub fn verify_json_root(
    service: &ServiceIr,
    members: &[(&MemberIr, &Value)],
    capture: &Capture,
) -> TestResult {
    if capture.body.is_empty() {
        return Err("aws json request body is empty".into());
    }
    let parsed = parse_json_without_duplicate_keys(&capture.body)?;
    let object = parsed
        .as_object()
        .ok_or("aws json request body is not an object")?;
    if object.len() != members.len() {
        return Err(format!(
            "aws json body has {} keys, expected {}",
            object.len(),
            members.len()
        )
        .into());
    }
    for (member, value) in members {
        let target = service.shape(member.target)?;
        let expected = json_value(service, target, member.timestamp_format, value)?;
        let got = object
            .get(member.name.as_ref())
            .ok_or_else(|| format!("aws json body missing member {}", member.name))?;
        json_eq_deep(got, &expected, service, target)?;
    }
    Ok(())
}

pub(super) fn parse_json_without_duplicate_keys(bytes: &[u8]) -> TestResult<serde_json::Value> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let parsed = StrictJsonValue::deserialize(&mut deserializer)?.0;
    deserializer.end()?;
    Ok(parsed)
}

struct StrictJsonValue(serde_json::Value);

impl<'de> Deserialize<'de> for StrictJsonValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(StrictJsonVisitor)
    }
}

struct StrictJsonVisitor;

impl<'de> Visitor<'de> for StrictJsonVisitor {
    type Value = StrictJsonValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value without duplicate object keys")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(StrictJsonValue(serde_json::Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(StrictJsonValue(serde_json::Value::Number(value.into())))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(StrictJsonValue(serde_json::Value::Number(value.into())))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        let number = serde_json::Number::from_f64(value)
            .ok_or_else(|| E::custom("JSON number is not finite"))?;
        Ok(StrictJsonValue(serde_json::Value::Number(number)))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(StrictJsonValue(serde_json::Value::String(value)))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(StrictJsonValue(serde_json::Value::Null))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(StrictJsonValue(serde_json::Value::Null))
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::with_capacity(sequence.size_hint().unwrap_or(0));
        while let Some(value) = sequence.next_element::<StrictJsonValue>()? {
            values.push(value.0);
        }
        Ok(StrictJsonValue(serde_json::Value::Array(values)))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut values = serde_json::Map::new();
        while let Some((key, value)) = map.next_entry::<String, StrictJsonValue>()? {
            if values.contains_key(&key) {
                return Err(serde::de::Error::custom(format!(
                    "JSON object has duplicate key {key}"
                )));
            }
            values.insert(key, value.0);
        }
        Ok(StrictJsonValue(serde_json::Value::Object(values)))
    }
}

fn document_key<'a>(service: &ServiceIr, member: &'a MemberIr) -> &'a str {
    if service.protocol == inventory_core::catalog::runtime::RuntimeProtocol::RestJson1 {
        member.json_name()
    } else {
        member.name.as_ref()
    }
}

pub fn json_value(
    service: &ServiceIr,
    target: &ShapeIr,
    near: Option<TimestampFormat>,
    value: &Value,
) -> TestResult<serde_json::Value> {
    Ok(match &target.kind {
        ShapeKind::String | ShapeKind::Enum => serde_json::json!(text_value(target, value)?),
        ShapeKind::Boolean => serde_json::json!(bool_value(target, value)?),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => {
            serde_json::json!(int_value(target, value)?)
        }
        ShapeKind::Float => serde_json::json!(f64::from(float32_value(target, value)?)),
        ShapeKind::Double => serde_json::json!(float64_value(target, value)?),
        ShapeKind::Blob => serde_json::json!(base64::encode(bytes_value(target, value)?)),
        ShapeKind::Timestamp => {
            let time = time_value(target, value)?;
            let format = near
                .or(target.timestamp_format)
                .unwrap_or(TimestampFormat::EpochSeconds);
            match smithy_format(format) {
                Format::EpochSeconds => serde_json::json!(time.seconds()),
                other => serde_json::json!(timestamp_text(time, Some(format), target, other)?),
            }
        }
        ShapeKind::Unit => serde_json::json!({}),
        ShapeKind::Document => document_json(value)?,
        ShapeKind::Structure => {
            let inner_members = structure_members(target, value)?;
            let mut object = serde_json::Map::new();
            for (member, member_value) in inner_members {
                let member_target = service.shape(member.target)?;
                object.insert(
                    document_key(service, member).to_owned(),
                    json_value(
                        service,
                        member_target,
                        member.timestamp_format,
                        member_value,
                    )?,
                );
            }
            serde_json::Value::Object(object)
        }
        ShapeKind::Union => {
            let (variant, variant_value) = union_pick(target, value)?;
            let variant_target = service.shape(variant.target)?;
            let mut object = serde_json::Map::new();
            object.insert(
                document_key(service, variant).to_owned(),
                json_value(
                    service,
                    variant_target,
                    variant.timestamp_format,
                    variant_value,
                )?,
            );
            serde_json::Value::Object(object)
        }
        ShapeKind::List(list) => {
            let items = list_items(target, value)?;
            let element_target = service.shape(list.element.target)?;
            let mut array = Vec::with_capacity(items.len());
            for item in items {
                array.push(json_value(
                    service,
                    element_target,
                    list.element.timestamp_format,
                    item,
                )?);
            }
            serde_json::Value::Array(array)
        }
        ShapeKind::Map(map) => {
            let entries = map_entries(target, value)?;
            let value_target = service.shape(map.value.target)?;
            let mut object = serde_json::Map::new();
            for (name, entry) in entries {
                object.insert(
                    name,
                    json_value(service, value_target, map.value.timestamp_format, &entry)?,
                );
            }
            serde_json::Value::Object(object)
        }
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
            return Err(format!("unsupported json input shape {}", target.name).into());
        }
    })
}

fn document_json(value: &Value) -> TestResult<serde_json::Value> {
    Ok(match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(flag) => serde_json::json!(flag),
        Value::Int(number) => serde_json::json!(number),
        Value::Float(number) => serde_json::json!(number.to_f64()),
        Value::Text(text) => serde_json::json!(text),
        Value::List(items) => {
            let mut array = Vec::with_capacity(items.len());
            for item in items {
                array.push(document_json(item)?);
            }
            serde_json::Value::Array(array)
        }
        Value::Map(entries) => {
            let mut object = serde_json::Map::new();
            for (key, item) in entries {
                let Key::Name(name) = key else {
                    return Err("document map requires name keys".into());
                };
                object.insert(name.clone(), document_json(item)?);
            }
            serde_json::Value::Object(object)
        }
        Value::Bytes(_) | Value::Time(_) => {
            return Err("document cannot contain bytes or time".into());
        }
    })
}

pub fn json_eq_deep(
    got: &serde_json::Value,
    expected: &serde_json::Value,
    service: &ServiceIr,
    target: &ShapeIr,
) -> TestResult {
    match &target.kind {
        ShapeKind::Document => {
            if got != expected {
                return Err("document body value mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Structure => {
            let got_object = got
                .as_object()
                .ok_or("structure body value is not an object")?;
            let expected_object = expected
                .as_object()
                .ok_or("structure expectation is not an object")?;
            if got_object.len() != expected_object.len() {
                return Err(format!(
                    "structure body has {} keys, expected {}",
                    got_object.len(),
                    expected_object.len()
                )
                .into());
            }
            for (key, expected_value) in expected_object {
                let got_value = got_object
                    .get(key)
                    .ok_or_else(|| format!("structure body missing key {key}"))?;
                let member = target
                    .members
                    .iter()
                    .find(|member| document_key(service, member) == key)
                    .ok_or_else(|| format!("structure body has unknown key {key}"))?;
                let member_target = service.shape(member.target)?;
                json_eq_deep(got_value, expected_value, service, member_target)?;
            }
            Ok(())
        }
        ShapeKind::Union => {
            let got_object = got.as_object().ok_or("union body value is not an object")?;
            let expected_object = expected
                .as_object()
                .ok_or("union expectation is not an object")?;
            if got_object.len() != 1 || expected_object.len() != 1 {
                return Err("union body must have exactly one variant key".into());
            }
            let (key, expected_value) = expected_object
                .iter()
                .next()
                .ok_or("empty union expectation")?;
            let got_value = got_object
                .get(key)
                .ok_or_else(|| format!("union body missing variant key {key}"))?;
            let variant = target
                .members
                .iter()
                .find(|member| document_key(service, member) == key)
                .ok_or_else(|| format!("union body has unknown variant key {key}"))?;
            let variant_target = service.shape(variant.target)?;
            json_eq_deep(got_value, expected_value, service, variant_target)?;
            Ok(())
        }
        ShapeKind::List(list) => {
            let got_array = got.as_array().ok_or("list body value is not an array")?;
            let expected_array = expected
                .as_array()
                .ok_or("list expectation is not an array")?;
            if got_array.len() != expected_array.len() {
                return Err(format!(
                    "list body has {} items, expected {}",
                    got_array.len(),
                    expected_array.len()
                )
                .into());
            }
            let element_target = service.shape(list.element.target)?;
            for (got_item, expected_item) in got_array.iter().zip(expected_array) {
                json_eq_deep(got_item, expected_item, service, element_target)?;
            }
            Ok(())
        }
        ShapeKind::Map(map) => {
            let got_object = got.as_object().ok_or("map body value is not an object")?;
            let expected_object = expected
                .as_object()
                .ok_or("map expectation is not an object")?;
            if got_object.len() != expected_object.len() {
                return Err(format!(
                    "map body has {} entries, expected {}",
                    got_object.len(),
                    expected_object.len()
                )
                .into());
            }
            let value_target = service.shape(map.value.target)?;
            for (key, expected_value) in expected_object {
                let got_value = got_object
                    .get(key)
                    .ok_or_else(|| format!("map body missing key {key}"))?;
                json_eq_deep(got_value, expected_value, service, value_target)?;
            }
            Ok(())
        }
        ShapeKind::Blob => {
            let got_text = got.as_str().ok_or("blob body value is not a string")?;
            let expected_text = expected
                .as_str()
                .ok_or("blob expectation is not a string")?;
            let got_bytes = base64::decode(got_text).map_err(|error| error.to_string())?;
            let expected_bytes =
                base64::decode(expected_text).map_err(|error| error.to_string())?;
            if got_bytes != expected_bytes {
                return Err("blob body value mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Float | ShapeKind::Double => {
            let got_number = got.as_f64().ok_or("float body value is not numeric")?;
            let expected_number = expected
                .as_f64()
                .ok_or("float expectation is not numeric")?;
            if (got_number - expected_number).abs() > 1e-9 * expected_number.abs().max(1.0) {
                return Err(format!(
                    "float body value mismatch: {got_number} vs {expected_number}"
                )
                .into());
            }
            Ok(())
        }
        ShapeKind::Timestamp => match expected {
            serde_json::Value::Number(number) => {
                let got_number = got.as_f64().ok_or("timestamp expectation is numeric")?;
                if (got_number - number.as_f64().ok_or("timestamp expectation number")?).abs()
                    > 1e-6
                {
                    return Err("epoch seconds timestamp mismatch".into());
                }
                Ok(())
            }
            serde_json::Value::String(text) => {
                let got_text = got.as_str().ok_or("timestamp body value is not a string")?;
                if got_text != text {
                    return Err(
                        format!("timestamp body value mismatch: {got_text:?} vs {text:?}").into(),
                    );
                }
                Ok(())
            }
            _ => Err("timestamp expectation has unknown form".into()),
        },
        _ => {
            if got != expected {
                return Err("body value mismatch".into());
            }
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::parse_json_without_duplicate_keys;

    #[test]
    fn json_parser_rejects_duplicate_root_keys() {
        let result = parse_json_without_duplicate_keys(br#"{"name":"first","name":"second"}"#);

        assert!(
            result
                .err()
                .is_some_and(|error| error.to_string().contains("duplicate key"))
        );
    }

    #[test]
    fn json_parser_rejects_duplicate_nested_keys() {
        let result =
            parse_json_without_duplicate_keys(br#"{"nested":{"name":"first","name":"second"}}"#);

        assert!(
            result
                .err()
                .is_some_and(|error| error.to_string().contains("duplicate key"))
        );
    }

    #[test]
    fn json_parser_rejects_trailing_values() {
        let result = parse_json_without_duplicate_keys(br#"{"name":"first"} {"name":"second"}"#);

        assert!(
            result
                .err()
                .is_some_and(|error| error.to_string().contains("trailing characters"))
        );
    }

    #[test]
    fn json_parser_preserves_nonempty_nested_collections() {
        let result = parse_json_without_duplicate_keys(
            br#"{"items":[1,{"name":"value"}],"optional":{"enabled":true}}"#,
        );

        assert_eq!(
            result.map_err(|_| ()),
            Ok(serde_json::json!({
                "items": [1, {"name": "value"}],
                "optional": {"enabled": true}
            }))
        );
    }
}

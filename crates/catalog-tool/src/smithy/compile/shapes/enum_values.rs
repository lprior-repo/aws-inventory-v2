use crate::smithy::{
    compile::CompileError,
    model::{Shape, ShapeKind},
};
use inventory_core::{
    catalog::{CatalogKey, runtime::BindingValue},
    record::Value,
};

const MAX_VALUES: usize = 65_536;

pub(super) fn field(shape: &Shape) -> Result<Option<(CatalogKey, Value)>, CompileError> {
    let mut bytes = 0usize;
    let values = match &shape.kind {
        ShapeKind::Enum { members } | ShapeKind::IntEnum { members } => {
            if members.len() > MAX_VALUES {
                return Err(invalid());
            }
            let integer = matches!(&shape.kind, ShapeKind::IntEnum { .. });
            // Smithy 2.0: an enum member's value defaults to its name; intEnum requires one.
            members
                .iter()
                .map(
                    |(name, member)| match (member.traits.get("smithy.api#enumValue"), integer) {
                        (Some(value), _) => modern(value, integer, &mut bytes),
                        (None, false) => text(name, &mut bytes),
                        (None, true) => Err(invalid()),
                    },
                )
                .collect::<Result<Vec<_>, _>>()?
        }
        ShapeKind::String => {
            let Some(values) = shape.traits.get("smithy.api#enum") else {
                return Ok(Some((CatalogKey::EnumValues, Value::Null)));
            };
            legacy(values, &mut bytes)?
        }
        _ => return Ok(None),
    };
    Ok(Some((CatalogKey::EnumValues, Value::List(values))))
}
fn modern(
    value: &serde_json::Value,
    integer: bool,
    bytes: &mut usize,
) -> Result<Value, CompileError> {
    match value {
        serde_json::Value::String(value) if !integer => text(value, bytes),
        serde_json::Value::Number(value) if integer => Ok(Value::Int(
            value
                .as_i64()
                .filter(|value| i32::try_from(*value).is_ok())
                .ok_or_else(invalid)?,
        )),
        _ => Err(invalid()),
    }
}
fn legacy(values: &serde_json::Value, bytes: &mut usize) -> Result<Vec<Value>, CompileError> {
    let values = values
        .as_array()
        .filter(|values| values.len() <= MAX_VALUES)
        .ok_or_else(invalid)?;
    values
        .iter()
        .map(|value| {
            text(
                value
                    .get("value")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(invalid)?,
                bytes,
            )
        })
        .collect()
}
fn text(value: &str, bytes: &mut usize) -> Result<Value, CompileError> {
    *bytes = bytes.checked_add(value.len()).ok_or_else(invalid)?;
    if value.len() > BindingValue::MAX_STRING || *bytes > BindingValue::MAX_TEXT_BYTES {
        return Err(invalid());
    }
    Ok(Value::Text(value.to_owned()))
}
fn invalid() -> CompileError {
    CompileError::Trait("smithy.api#enumValue or smithy.api#enum".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(value: serde_json::Value) -> Result<Shape, serde_json::Error> {
        serde_json::from_value(value)
    }

    #[test]
    fn enum_member_without_enum_value_defaults_to_its_name()
    -> Result<(), Box<dyn std::error::Error>> {
        let shape = shape(serde_json::json!({
            "type": "enum",
            "members": {
                "ACTIVE": {"target": "smithy.api#Unit"},
                "PAUSED": {"target": "smithy.api#Unit", "traits": {"smithy.api#enumValue": "paused"}}
            }
        }))?;
        let field = field(&shape)?;
        assert!(matches!(
            field,
            Some((CatalogKey::EnumValues, Value::List(values)))
                if values == vec![Value::Text("ACTIVE".into()), Value::Text("paused".into())]
        ));
        Ok(())
    }

    #[test]
    fn int_enum_member_still_requires_enum_value() -> Result<(), Box<dyn std::error::Error>> {
        let shape = shape(serde_json::json!({
            "type": "intEnum",
            "members": {"ONE": {"target": "smithy.api#Unit"}}
        }))?;
        assert!(field(&shape).is_err());
        Ok(())
    }
}

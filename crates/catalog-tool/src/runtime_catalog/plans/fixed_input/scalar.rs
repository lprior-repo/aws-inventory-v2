use super::{
    BindingValue, FixedValue, RuntimeCatalogCompileError, Service, Shape, Target, Value, ValueRef,
    unsupported,
};

pub(super) fn scalar(
    service: &Service<'_>,
    target: Target,
    kind: &str,
    value: &FixedValue,
    bytes: &mut usize,
) -> Result<Value, RuntimeCatalogCompileError> {
    match value {
        FixedValue::String(text) if matches!(kind, "string" | "enum") => {
            text_value(service, target, text, bytes)
        }
        FixedValue::Integer(number) if integer(kind, *number) => {
            integer_value(service, target, *number)
        }
        FixedValue::Boolean(boolean_value) if kind == "boolean" => Ok(Value::Bool(*boolean_value)),
        FixedValue::Float(number) if floating(kind, number.to_f64()) => Ok(Value::Float(*number)),
        FixedValue::Bytes(bytes_value) if kind == "blob" => {
            text_bound(bytes_value.len(), bytes)?;
            Ok(Value::Bytes(bytes_value.clone()))
        }
        FixedValue::Timestamp(timestamp_value) if kind == "timestamp" => {
            Ok(Value::Time(*timestamp_value))
        }
        FixedValue::String(_)
        | FixedValue::Integer(_)
        | FixedValue::Boolean(_)
        | FixedValue::Float(_)
        | FixedValue::Bytes(_)
        | FixedValue::Timestamp(_)
        | FixedValue::Strings(_)
        | FixedValue::List(_)
        | FixedValue::Structure(_)
        | FixedValue::Map(_) => Err(unsupported()),
    }
}

fn floating(kind: &str, value: f64) -> bool {
    matches!(kind, "float" | "double")
        && value.is_finite()
        && (kind == "double" || value.abs() <= f64::from(f32::MAX))
}

fn text_value(
    service: &Service<'_>,
    target: Target,
    text: &str,
    bytes: &mut usize,
) -> Result<Value, RuntimeCatalogCompileError> {
    text_bound(text.len(), bytes)?;
    enum_value(service, target, ValueRef::Text(text))?;
    Ok(Value::Text(text.to_owned()))
}

fn integer_value(
    service: &Service<'_>,
    target: Target,
    number: i64,
) -> Result<Value, RuntimeCatalogCompileError> {
    enum_value(service, target, ValueRef::Int(number))?;
    Ok(Value::Int(number))
}

pub(super) fn shape<'a>(
    service: &Service<'a>,
    target: Target,
) -> Result<Shape<'a>, RuntimeCatalogCompileError> {
    let Target::Shape(index) = target else {
        return Err(unsupported());
    };
    service.shape(index)?.ok_or_else(unsupported)
}

pub(super) fn text_bound(
    length: usize,
    bytes: &mut usize,
) -> Result<(), RuntimeCatalogCompileError> {
    *bytes = bytes.checked_add(length).ok_or_else(unsupported)?;
    if length > BindingValue::MAX_STRING || *bytes > BindingValue::MAX_TEXT_BYTES {
        Err(unsupported())
    } else {
        Ok(())
    }
}

fn integer(kind: &str, value: i64) -> bool {
    crate::overlay::fixed_input::integer_matches(kind, value)
}

pub(super) fn enum_value(
    service: &Service<'_>,
    target: Target,
    value: ValueRef<'_>,
) -> Result<(), RuntimeCatalogCompileError> {
    if let Target::Shape(_) = target
        && !shape(service, target)?.accepts_enum_value(value)?
    {
        return Err(unsupported());
    }
    Ok(())
}

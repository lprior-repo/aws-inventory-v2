use std::collections::BTreeMap;

use aws_smithy_types::{date_time::DateTime, date_time::Format};
use inventory_core::catalog::TimestampFormat;
use inventory_core::record::{Key, Time, Value};
use inventory_wire::{MemberIr, ShapeIr, ShapeKind};

use super::TestResult;

pub fn present_members<'a>(
    shape: &'a ShapeIr,
    fields: &'a BTreeMap<Key, Value>,
) -> TestResult<Vec<(&'a MemberIr, &'a Value)>> {
    let mut members = Vec::with_capacity(fields.len());
    for (key, value) in fields {
        let Key::Field(field) = key else {
            return Err("body parity input contains a name key".into());
        };
        let member = shape
            .member_by_field(*field)
            .map(|(_, member)| member)
            .ok_or("body parity input has unknown field")?;
        members.push((member, value));
    }
    for member in &shape.members {
        if member.required && !fields.contains_key(&Key::Field(member.field)) {
            return Err(
                format!("body parity input missing required member {}", member.name).into(),
            );
        }
    }
    Ok(members)
}

pub fn structure_members<'a>(
    target: &'a ShapeIr,
    value: &'a Value,
) -> TestResult<Vec<(&'a MemberIr, &'a Value)>> {
    let Value::Map(fields) = value else {
        return if matches!(target.kind, ShapeKind::Unit) {
            Ok(Vec::new())
        } else {
            Err("structure value is not a record map".into())
        };
    };
    let mut members = Vec::with_capacity(fields.len());
    for (key, current_value) in fields {
        let Key::Field(field) = key else {
            return Err("structure map requires field keys".into());
        };
        let member = target
            .member_by_field(*field)
            .map(|(_, member)| member)
            .ok_or("structure map has unknown field")?;
        members.push((member, current_value));
    }
    for member in &target.members {
        if member.required && !fields.contains_key(&Key::Field(member.field)) {
            return Err(format!("structure map missing required member {}", member.name).into());
        }
    }
    Ok(members)
}

pub fn union_pick<'a>(
    target: &'a ShapeIr,
    value: &'a Value,
) -> TestResult<(&'a MemberIr, &'a Value)> {
    let members: Vec<&MemberIr> = target.members.iter().collect();
    if members.is_empty() {
        return Err("empty union target shape".into());
    }
    match value {
        Value::Map(entries) if entries.len() == 1 => {
            let (key, inner) = entries.iter().next().ok_or("empty union map")?;
            let Key::Field(field) = key else {
                return Err("union map requires field keys".into());
            };
            let (_, member) = target
                .member_by_field(*field)
                .ok_or("union map field is not a union member")?;
            Ok((member, inner))
        }
        Value::Null => Ok((members[0], &Value::Null)),
        _ => Ok((members[0], value)),
    }
}

pub fn list_items<'a>(_target: &'a ShapeIr, value: &'a Value) -> TestResult<Vec<&'a Value>> {
    match value {
        Value::List(items) => Ok(items.iter().collect()),
        _ => Ok(Vec::new()),
    }
}

pub fn map_entries(_target: &ShapeIr, value: &Value) -> TestResult<Vec<(String, Value)>> {
    match value {
        Value::Map(entries) => {
            let mut out = Vec::with_capacity(entries.len());
            for (key, entry) in entries {
                let Key::Name(name) = key else {
                    return Err("map entry requires name key".into());
                };
                out.push((name.clone(), entry.clone()));
            }
            Ok(out)
        }
        _ => Ok(Vec::new()),
    }
}

pub fn text_value(target: &ShapeIr, value: &Value) -> TestResult<String> {
    match value {
        Value::Text(text) => Ok(text.clone()),
        _ => Err(format!("{} member value is not text", target.name).into()),
    }
}

pub fn bool_value(target: &ShapeIr, value: &Value) -> TestResult<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(format!("{} member value is not boolean", target.name).into()),
    }
}

pub fn int_value(target: &ShapeIr, value: &Value) -> TestResult<i64> {
    match value {
        Value::Int(number) => Ok(*number),
        _ => Err(format!("{} member value is not an integer", target.name).into()),
    }
}

pub fn float32_value(target: &ShapeIr, value: &Value) -> TestResult<f32> {
    match value {
        Value::Float(number) => exact_float32(number.to_f64()),
        _ => Err(format!("{} member value is not a float", target.name).into()),
    }
}

fn exact_float32(value: f64) -> TestResult<f32> {
    let narrowed = aws_smithy_types::Number::Float(value).to_f32_lossy();
    if !value.is_finite() || f64::from(narrowed) != value {
        return Err(
            format!("fixture {value} is not exactly representable as a finite float").into(),
        );
    }
    Ok(narrowed)
}

#[test]
fn float_fixture_cannot_silently_round_or_overflow() -> TestResult {
    assert_eq!(exact_float32(1.25)?, 1.25);
    for value in [16_777_217.0, f64::MAX, f64::INFINITY, f64::NAN] {
        assert!(exact_float32(value).is_err());
    }
    Ok(())
}

pub fn float64_value(target: &ShapeIr, value: &Value) -> TestResult<f64> {
    match value {
        Value::Float(number) => Ok(number.to_f64()),
        Value::Int(number) => {
            use aws_smithy_types::Number;
            let integer =
                u64::try_from(*number).map_or_else(|_| Number::NegInt(*number), Number::PosInt);
            Ok(f64::try_from(integer)?)
        }
        _ => Err(format!("{} member value is not a float", target.name).into()),
    }
}

pub fn bytes_value(target: &ShapeIr, value: &Value) -> TestResult<Vec<u8>> {
    match value {
        Value::Bytes(bytes) => Ok(bytes.clone()),
        _ => Err(format!("{} member value is not bytes", target.name).into()),
    }
}

pub fn time_value(target: &ShapeIr, value: &Value) -> TestResult<Time> {
    match value {
        Value::Time(time) => Ok(*time),
        _ => Err(format!("{} member value is not a timestamp", target.name).into()),
    }
}

pub fn timestamp_text(
    time: Time,
    near: Option<TimestampFormat>,
    target: &ShapeIr,
    fallback: Format,
) -> TestResult<String> {
    let format = near
        .or(target.timestamp_format)
        .map(smithy_format)
        .unwrap_or(fallback);
    let date_time = DateTime::from_secs_and_nanos(time.seconds(), time.nanoseconds());
    Ok(date_time.fmt(format).map_err(|error| error.to_string())?)
}

pub fn smithy_format(format: TimestampFormat) -> Format {
    match format {
        TimestampFormat::DateTime => Format::DateTime,
        TimestampFormat::HttpDate => Format::HttpDate,
        TimestampFormat::EpochSeconds => Format::EpochSeconds,
    }
}

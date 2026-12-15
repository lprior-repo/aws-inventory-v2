use std::collections::BTreeMap;

use inventory_core::record::{FieldId, Float, Key, Time, Value};

use super::{DecodeContext, DecodeError};
use crate::ir::{MemberIr, ShapeIr, ShapeKind};

pub const UNSET_ENUM: &str = "no value was set";

pub fn fill(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    fields: &mut BTreeMap<Key, Value>,
    member_depth: usize,
) -> Result<(), DecodeError> {
    fill_except(context, shape, fields, member_depth, &[])
}

pub fn fill_except(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    fields: &mut BTreeMap<Key, Value>,
    member_depth: usize,
    skipped: &[FieldId],
) -> Result<(), DecodeError> {
    for position in &shape.always_emitted {
        let Some(member) = shape.member(*position) else {
            continue;
        };
        let key = Key::Field(member.field);
        if context.excluded(member) || skipped.contains(&member.field) || fields.contains_key(&key)
        {
            continue;
        }
        fields.insert(key, member_default(context, member, member_depth)?);
    }
    Ok(())
}

pub fn member_default(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    depth: usize,
) -> Result<Value, DecodeError> {
    let target = context.shape(member.target)?;
    context.enter_member(target, depth)?;
    match &member.default {
        Some(default) => Ok(modeled(target, default)),
        None => zero(context, target, depth),
    }
}

fn modeled(target: &ShapeIr, default: &Value) -> Value {
    match (&target.kind, default) {
        (ShapeKind::Float | ShapeKind::Double, Value::Text(text)) => match text.as_str() {
            "NaN" => Value::Float(Float::new(f64::NAN)),
            "Infinity" => Value::Float(Float::new(f64::INFINITY)),
            "-Infinity" => Value::Float(Float::new(f64::NEG_INFINITY)),
            _ => default.clone(),
        },
        _ => default.clone(),
    }
}

fn zero(context: &DecodeContext<'_>, target: &ShapeIr, depth: usize) -> Result<Value, DecodeError> {
    Ok(match &target.kind {
        ShapeKind::Boolean => Value::Bool(false),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => Value::Int(0),
        ShapeKind::Float | ShapeKind::Double => Value::Float(Float::new(0.0)),
        ShapeKind::String => Value::Text(String::new()),
        ShapeKind::Enum => Value::Text(UNSET_ENUM.to_owned()),
        ShapeKind::Blob => Value::Bytes(Vec::new()),
        ShapeKind::Timestamp => Value::Time(Time::new(0, 0)?),
        ShapeKind::Document | ShapeKind::Unit => Value::Null,
        ShapeKind::List(_) => Value::List(Vec::new()),
        ShapeKind::Map(_) => Value::Map(BTreeMap::new()),
        ShapeKind::Structure => {
            let mut fields = BTreeMap::new();
            fill(context, target, &mut fields, context.deeper(depth)?)?;
            Value::Map(fields)
        }
        ShapeKind::Union => return Err(DecodeError::UnknownUnion(target.name.clone())),
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
            return Err(DecodeError::unsupported(target));
        }
    })
}

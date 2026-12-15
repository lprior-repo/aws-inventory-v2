use std::collections::BTreeMap;

use inventory_core::record::{FieldId, Float, Key, Time, Value};

use super::{DecodeContext, DecodeError};
use crate::ir::{ShapeIr, ShapeKind};

pub const UNSET_ENUM: &str = "no value was set";

pub fn fill(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    fields: &mut BTreeMap<Key, Value>,
    member_depth: usize,
) -> Result<(), DecodeError> {
    fill_missing(
        context,
        shape,
        fields,
        member_depth,
        &[],
        context.service.legacy,
    )
}

pub fn fill_except(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    fields: &mut BTreeMap<Key, Value>,
    member_depth: usize,
    skipped: &[FieldId],
) -> Result<(), DecodeError> {
    fill_missing(context, shape, fields, member_depth, skipped, true)
}

fn fill_missing(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    fields: &mut BTreeMap<Key, Value>,
    member_depth: usize,
    skipped: &[FieldId],
    correct: bool,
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
        let target = context.shape(member.target)?;
        if !correct
            && (member.client_optional
                || matches!(target.kind, ShapeKind::Structure | ShapeKind::Union))
        {
            continue;
        }
        context.enter_member(target, member_depth)?;
        let value = match &member.default {
            Some(default) if !correct || !member.required => modeled(target, default),
            _ => zero(context, target, member_depth)?,
        };
        fields.insert(key, value);
    }
    Ok(())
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
            fill_except(context, target, &mut fields, context.deeper(depth)?, &[])?;
            Value::Map(fields)
        }
        ShapeKind::Union => return Err(DecodeError::UnknownUnion(target.name.clone())),
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
            return Err(DecodeError::unsupported(target));
        }
    })
}

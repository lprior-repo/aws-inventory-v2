use std::collections::BTreeMap;

use aws_smithy_cbor::{Decoder, data::Type, decode::DeserializeError};
use inventory_core::record::{Float, Key, Time, Value};

use super::{DecodeContext, DecodeError};
use crate::ir::{OperationIr, ShapeIr, ShapeKind};

type Fields = BTreeMap<Key, Value>;

pub fn decode_root(
    context: &DecodeContext<'_>,
    operation: &OperationIr,
    body: &[u8],
) -> Result<Fields, DecodeError> {
    let shape = context.shape(operation.output)?;
    if body.is_empty() || matches!(shape.kind, ShapeKind::Unit) {
        return Ok(Fields::new());
    }
    let mut decoder = Decoder::new(body);
    let fields = structure(context, shape, &mut decoder, 0)?;
    if decoder.position() != body.len() {
        return Err(DecodeError::malformed("trailing bytes"));
    }
    Ok(fields)
}

fn next(decoder: &mut Decoder<'_>, remaining: &mut Option<u64>) -> Result<bool, DecodeError> {
    match remaining {
        Some(0) => Ok(false),
        Some(n) => {
            *n = n.saturating_sub(1);
            Ok(true)
        }
        None if decoder.datatype().map_err(malformed)? == Type::Break => {
            decoder.skip().map_err(malformed)?;
            Ok(false)
        }
        None => Ok(true),
    }
}

fn structure(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    decoder: &mut Decoder<'_>,
    member_depth: usize,
) -> Result<Fields, DecodeError> {
    let mut remaining = decoder.map().map_err(malformed)?;
    let mut fields = Fields::new();
    let union = matches!(shape.kind, ShapeKind::Union);
    let mut variant = false;
    while next(decoder, &mut remaining)? {
        let name = decoder.str().map_err(malformed)?;
        if skip_reserved(decoder, &name)? {
            continue;
        }
        if union && variant {
            return Err(DecodeError::malformed("mixed union variants"));
        }
        if union {
            variant = true;
        }
        let Some((_, member)) = shape.member_by_name(&name) else {
            unknown_member(shape, decoder, union)?;
            continue;
        };
        if context.excluded(member) {
            decoder.skip().map_err(malformed)?;
            continue;
        }
        let target = context.shape(member.target)?;
        context.enter_member(target, member_depth)?;
        fields.insert(
            Key::Field(member.field),
            read(context, target, decoder, member_depth)?,
        );
    }
    if union && !variant {
        return Err(DecodeError::UnknownUnion(shape.name.clone()));
    }
    if !union && member_depth != 0 {
        super::defaults::fill(context, shape, &mut fields, member_depth)?;
    }
    Ok(fields)
}

fn skip_reserved(decoder: &mut Decoder<'_>, name: &str) -> Result<bool, DecodeError> {
    if decoder.datatype().map_err(malformed)? == Type::Null || name == "__type" {
        decoder.skip().map_err(malformed)?;
        return Ok(true);
    }
    Ok(false)
}

fn unknown_member(
    shape: &ShapeIr,
    decoder: &mut Decoder<'_>,
    union: bool,
) -> Result<(), DecodeError> {
    if union {
        return Err(DecodeError::UnknownUnion(shape.name.clone()));
    }
    decoder.skip().map_err(malformed)
}

fn read(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    decoder: &mut Decoder<'_>,
    depth: usize,
) -> Result<Value, DecodeError> {
    Ok(match &shape.kind {
        ShapeKind::Boolean => Value::Bool(decoder.boolean().map_err(malformed)?),
        ShapeKind::String | ShapeKind::Enum => {
            Value::Text(decoder.str().map_err(malformed)?.into_owned())
        }
        ShapeKind::Byte => Value::Int(i64::from(decoder.byte().map_err(malformed)?)),
        ShapeKind::Short => Value::Int(i64::from(decoder.short().map_err(malformed)?)),
        ShapeKind::Integer | ShapeKind::IntEnum => {
            Value::Int(i64::from(decoder.integer().map_err(malformed)?))
        }
        ShapeKind::Long => Value::Int(decoder.long().map_err(malformed)?),
        ShapeKind::Float => {
            Value::Float(Float::new(f64::from(decoder.float().map_err(malformed)?)))
        }
        ShapeKind::Double => Value::Float(Float::new(decoder.double().map_err(malformed)?)),
        ShapeKind::Blob => Value::Bytes(decoder.blob().map_err(malformed)?.into_inner()),
        ShapeKind::Timestamp => {
            let date = decoder.timestamp().map_err(malformed)?;
            Value::Time(Time::new(date.secs(), date.subsec_nanos())?)
        }
        ShapeKind::Unit => {
            decoder.skip().map_err(malformed)?;
            Value::Null
        }
        ShapeKind::Structure | ShapeKind::Union => {
            Value::Map(structure(context, shape, decoder, context.deeper(depth)?)?)
        }
        ShapeKind::List(list) => {
            let mut remaining = decoder.list().map_err(malformed)?;
            let capacity = remaining
                .and_then(|n| usize::try_from(n.min(256)).ok())
                .unwrap_or(0);
            let mut values = Vec::with_capacity(capacity);
            let target = context.shape(list.element.target)?;
            let child = context.deeper(depth)?;
            while next(decoder, &mut remaining)? {
                values.push(element(context, target, decoder, list.sparse, child)?);
            }
            Value::List(values)
        }
        ShapeKind::Map(map) => {
            let mut remaining = decoder.map().map_err(malformed)?;
            let mut values = Fields::new();
            let target = context.shape(map.value.target)?;
            let child = context.deeper(depth)?;
            while next(decoder, &mut remaining)? {
                let key = decoder.str().map_err(malformed)?.into_owned();
                values.insert(
                    Key::Name(key),
                    element(context, target, decoder, map.sparse, child)?,
                );
            }
            Value::Map(values)
        }
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Document | ShapeKind::Other => {
            return Err(DecodeError::unsupported(shape));
        }
    })
}

fn element(
    context: &DecodeContext<'_>,
    target: &ShapeIr,
    decoder: &mut Decoder<'_>,
    sparse: bool,
    depth: usize,
) -> Result<Value, DecodeError> {
    context.enter(depth)?;
    if decoder.datatype().map_err(malformed)? == Type::Null {
        if !sparse {
            return Err(DecodeError::malformed("null in non-sparse collection"));
        }
        decoder.null().map_err(malformed)?;
        return Ok(Value::Null);
    }
    read(context, target, decoder, depth)
}

fn malformed(error: DeserializeError) -> DecodeError {
    DecodeError::malformed(error.to_string())
}

#[cfg(test)]
mod invariant_tests;

use std::collections::BTreeMap;

use inventory_core::record::{Float, Key, Time, Value};
use minicbor::data::{Tag, Type};
use minicbor::decode::Decoder;

use super::{DecodeContext, DecodeError};
use crate::ir::{MemberIr, OperationIr, ShapeId, ShapeIr, ShapeKind};

pub fn decode_root(
    context: &DecodeContext<'_>,
    operation: &OperationIr,
    body: &[u8],
) -> Result<BTreeMap<Key, Value>, DecodeError> {
    let shape = context.shape(operation.output)?;
    if body.is_empty() || matches!(shape.kind, ShapeKind::Unit) { return Ok(BTreeMap::new()); }
    let mut decoder = Decoder::new(body);
    let mut fields = BTreeMap::new();
    let count = decoder.map().map_err(malformed)?;
    read_structure(context, shape, &mut decoder, count, &mut fields, 0, true)?;
    if decoder.position() != body.len() { return Err(DecodeError::malformed("trailing bytes")); }
    Ok(fields)
}

fn read_structure(
    context: &DecodeContext<'_>,
    shape: &ShapeIr,
    decoder: &mut Decoder<'_>,
    count: Option<u64>,
    fields: &mut BTreeMap<Key, Value>,
    depth: usize,
    root: bool,
) -> Result<(), DecodeError> {
    let mut seen = 0_u64;
    while count.map_or_else(|| decoder.datatype().map(|kind| kind != Type::Break), |len| Ok(seen < len)).map_err(malformed)? {
        let name = read_text(decoder)?;
        let Some((_, member)) = shape.member_by_name(&name) else { decoder.skip().map_err(malformed)?; seen = seen.saturating_add(1); continue; };
        if context.excluded(member) { decoder.skip().map_err(malformed)?; seen = seen.saturating_add(1); continue; }
        if decoder.datatype().map_err(malformed)? == Type::Null { decoder.null().map_err(malformed)?; seen = seen.saturating_add(1); continue; }
        let member_depth = if root { depth } else { context.deeper(depth)? };
        let target = context.shape(member.target)?;
        context.enter_member(target, member_depth)?;
        let value = read_value(context, member.target, decoder, member.timestamp_format, member_depth)?;
        fields.insert(Key::Field(member.field), value);
        seen = seen.saturating_add(1);
    }
    if count.is_none() { decoder.skip().map_err(malformed)?; }
    if !root { super::defaults::fill(context, shape, fields, context.deeper(depth)?)?; }
    Ok(())
}

fn read_value(
    context: &DecodeContext<'_>,
    id: ShapeId,
    decoder: &mut Decoder<'_>,
    format: Option<inventory_core::catalog::TimestampFormat>,
    depth: usize,
) -> Result<Value, DecodeError> {
    let shape = context.shape(id)?;
    Ok(match &shape.kind {
        ShapeKind::Boolean => Value::Bool(decoder.bool().map_err(malformed)?),
        ShapeKind::String | ShapeKind::Enum => Value::Text(read_text(decoder)?),
        ShapeKind::Byte => Value::Int(i64::from(decoder.i8().map_err(malformed)?)),
        ShapeKind::Short => Value::Int(i64::from(decoder.i16().map_err(malformed)?)),
        ShapeKind::Integer | ShapeKind::IntEnum => Value::Int(i64::from(decoder.i32().map_err(malformed)?)),
        ShapeKind::Long => Value::Int(decoder.i64().map_err(malformed)?),
        ShapeKind::Float => Value::Float(Float::new(super::single(read_float(decoder)?))),
        ShapeKind::Double => Value::Float(Float::new(read_float(decoder)?)),
        ShapeKind::Blob => Value::Bytes(read_bytes(decoder)?),
        ShapeKind::Timestamp => Value::Time(read_timestamp(decoder, format.or(shape.timestamp_format))?),
        ShapeKind::Unit => { decoder.skip().map_err(malformed)?; Value::Null },
        ShapeKind::Structure => {
            let count = decoder.map().map_err(malformed)?;
            let mut fields = BTreeMap::new();
            read_structure(context, shape, decoder, count, &mut fields, depth, false)?;
            Value::Map(fields)
        }
        ShapeKind::Union => read_union(context, shape, decoder, depth)?,
        ShapeKind::List(list) => read_list(context, list.element.target, list.sparse, decoder, list.element.timestamp_format, depth)?,
        ShapeKind::Map(map) => read_map(context, map.value.target, map.sparse, decoder, map.value.timestamp_format, depth)?,
        ShapeKind::Document => read_document(context, decoder, depth)?,
        _ => return Err(DecodeError::unsupported(shape)),
    })
}

fn read_union(context: &DecodeContext<'_>, shape: &ShapeIr, decoder: &mut Decoder<'_>, depth: usize) -> Result<Value, DecodeError> {
    let count = decoder.map().map_err(malformed)?;
    let mut fields = BTreeMap::new();
    let mut recognized = false;
    let mut seen = 0_u64;
    while count.map_or_else(|| decoder.datatype().map(|kind| kind != Type::Break), |len| Ok(seen < len)).map_err(malformed)? {
        let name = read_text(decoder)?;
        match shape.member_by_name(&name) {
            Some((_, member)) if context.excluded(member) => {
                recognized = true;
                decoder.skip().map_err(malformed)?;
            }
            Some((_, member)) if decoder.datatype().map_err(malformed)? != Type::Null => {
                recognized = true;
                let target = context.shape(member.target)?;
                let depth = context.deeper(depth)?;
                context.enter_member(target, depth)?;
                let value = read_value(context, member.target, decoder, member.timestamp_format, depth)?;
                fields.insert(Key::Field(member.field), value);
            }
            _ => decoder.skip().map_err(malformed)?,
        }
        seen = seen.saturating_add(1);
    }
    if count.is_none() { decoder.skip().map_err(malformed)?; }
    if fields.is_empty() && recognized { return Ok(Value::Map(fields)); }
    if fields.is_empty() { return Err(DecodeError::UnknownUnion(shape.name.clone())); }
    Ok(Value::Map(fields))
}

fn read_list(context: &DecodeContext<'_>, target: ShapeId, sparse: bool, decoder: &mut Decoder<'_>, format: Option<crate::ir::TimestampFormat>, depth: usize) -> Result<Value, DecodeError> {
    let count = decoder.array().map_err(malformed)?;
    let mut values = Vec::new();
    let mut seen = 0_u64;
    while count.map_or_else(|| decoder.datatype().map(|kind| kind != Type::Break), |len| Ok(seen < len)).map_err(malformed)? {
        if decoder.datatype().map_err(malformed)? == Type::Null {
            if !sparse { return Err(DecodeError::malformed("null value in non-sparse list")); }
            decoder.null().map_err(malformed)?;
            values.push(Value::Null);
        } else {
            let child = context.deeper(depth)?;
            context.enter(child)?;
            values.push(read_value(context, target, decoder, format, child)?);
        }
        seen = seen.saturating_add(1);
    }
    if count.is_none() { decoder.skip().map_err(malformed)?; }
    Ok(Value::List(values))
}

fn read_map(context: &DecodeContext<'_>, target: ShapeId, sparse: bool, decoder: &mut Decoder<'_>, format: Option<crate::ir::TimestampFormat>, depth: usize) -> Result<Value, DecodeError> {
    let count = decoder.map().map_err(malformed)?;
    let mut values = BTreeMap::new();
    let mut seen = 0_u64;
    while count.map_or_else(|| decoder.datatype().map(|kind| kind != Type::Break), |len| Ok(seen < len)).map_err(malformed)? {
        let key = read_text(decoder)?;
        let value = if decoder.datatype().map_err(malformed)? == Type::Null {
            if !sparse { return Err(DecodeError::malformed("null value in non-sparse map")); }
            decoder.null().map_err(malformed)?;
            Value::Null
        } else {
            let child = context.deeper(depth)?;
            context.enter(child)?;
            read_value(context, target, decoder, format, child)?
        };
        values.insert(Key::Name(key), value);
        seen = seen.saturating_add(1);
    }
    if count.is_none() { decoder.skip().map_err(malformed)?; }
    Ok(Value::Map(values))
}

fn read_document(context: &DecodeContext<'_>, decoder: &mut Decoder<'_>, depth: usize) -> Result<Value, DecodeError> {
    context.enter_document(depth)?;
    Ok(match decoder.datatype().map_err(malformed)? {
        Type::Null => { decoder.null().map_err(malformed)?; Value::Null }
        Type::Bool => Value::Bool(decoder.bool().map_err(malformed)?),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 => Value::Int(i64::try_from(decoder.u64().map_err(malformed)?).map_err(|_| DecodeError::DocumentInteger)?),
        Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::Int => Value::Int(decoder.i64().map_err(malformed)?),
        Type::F16 | Type::F32 | Type::F64 => Value::Float(Float::new(read_float(decoder)?)),
        Type::String | Type::StringIndef => Value::Text(read_text(decoder)?),
        Type::Bytes | Type::BytesIndef => Value::Bytes(read_bytes(decoder)?),
        Type::Array | Type::ArrayIndef => {
            let count = decoder.array().map_err(malformed)?;
            let mut values = Vec::new();
            let mut seen = 0_u64;
            while count.map_or_else(|| decoder.datatype().map(|kind| kind != Type::Break), |len| Ok(seen < len)).map_err(malformed)? {
                values.push(read_document(context, decoder, context.deeper_document(depth)?)?);
                seen = seen.saturating_add(1);
            }
            if count.is_none() { decoder.skip().map_err(malformed)?; }
            Value::List(values)
        }
        Type::Map | Type::MapIndef => {
            let count = decoder.map().map_err(malformed)?;
            let mut values = BTreeMap::new();
            let mut seen = 0_u64;
            while count.map_or_else(|| decoder.datatype().map(|kind| kind != Type::Break), |len| Ok(seen < len)).map_err(malformed)? {
                let key = read_text(decoder)?;
                values.insert(Key::Name(key), read_document(context, decoder, context.deeper_document(depth)?)?);
                seen = seen.saturating_add(1);
            }
            if count.is_none() { decoder.skip().map_err(malformed)?; }
            Value::Map(values)
        }
        _ => return Err(DecodeError::malformed("unsupported CBOR document value")),
    })
}

fn read_timestamp(decoder: &mut Decoder<'_>, _format: Option<inventory_core::catalog::TimestampFormat>) -> Result<Time, DecodeError> {
    if decoder.tag().map_err(malformed)? != Tag::new(1) { return Err(DecodeError::malformed("timestamp must use CBOR tag 1")); }
    let seconds = read_float(decoder)?;
    let date = aws_smithy_types::DateTime::from_secs_f64(seconds);
    Time::new(date.secs(), date.subsec_nanos()).map_err(DecodeError::from)
}

fn read_text(decoder: &mut Decoder<'_>) -> Result<String, DecodeError> {
    match decoder.str() {
        Ok(value) => Ok(value.to_owned()),
        Err(error) => {
            let mut text = String::new();
            for chunk in decoder.str_iter().map_err(malformed)? {
                text.push_str(chunk.map_err(malformed)?);
            }
            if text.is_empty() { Err(malformed(error)) } else { Ok(text) }
        }
    }
}

fn read_bytes(decoder: &mut Decoder<'_>) -> Result<Vec<u8>, DecodeError> {
    match decoder.bytes() {
        Ok(value) => Ok(value.to_vec()),
        Err(error) => {
            let mut bytes = Vec::new();
            for chunk in decoder.bytes_iter().map_err(malformed)? {
                bytes.extend_from_slice(chunk.map_err(malformed)?);
            }
            if bytes.is_empty() { Err(malformed(error)) } else { Ok(bytes) }
        }
    }
}
fn read_float(decoder: &mut Decoder<'_>) -> Result<f64, DecodeError> {
    match decoder.datatype().map_err(malformed)? {
        Type::F16 | Type::F32 | Type::F64 => decoder.f64().map_err(malformed),
        Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::Int => {
            let value = decoder.i64().map_err(malformed)?;
            value.to_string().parse::<f64>().map_err(malformed)
        }
        Type::U8 | Type::U16 | Type::U32 | Type::U64 => {
            let value = decoder.u64().map_err(malformed)?;
            value.to_string().parse::<f64>().map_err(malformed)
        }
        _ => Err(DecodeError::malformed("expected CBOR number")),
    }
}
fn malformed(error: impl std::fmt::Display) -> DecodeError { DecodeError::malformed(error.to_string()) }

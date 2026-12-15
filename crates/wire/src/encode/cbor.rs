use inventory_core::catalog::TimestampFormat;
use inventory_core::record::{Key, Value};
use minicbor::Encoder;

use crate::encode::{self, EncodeError};
use crate::ir::{OperationIr, ServiceIr, ShapeId, ShapeKind};

pub fn encode_root(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &[(&crate::ir::MemberIr, &Value)],
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let mut encoder = Encoder::new(std::mem::take(out));
    write_map(&mut encoder, service, members)?;
    *out = encoder.into_writer();
    Ok(())
}

fn encode_shape(
    encoder: &mut Encoder<Vec<u8>>,
    service: &ServiceIr,
    id: ShapeId,
    value: &Value,
    timestamp_format: Option<TimestampFormat>,
) -> Result<(), EncodeError> {
    let shape = service.shape(id)?;
    match &shape.kind {
        ShapeKind::Boolean => { encoder.bool(encode::boolean(shape, value)?).map_err(write_error)?; }
        ShapeKind::String | ShapeKind::Enum => { encoder.str(encode::text(shape, value)?).map_err(write_error)?; }
        ShapeKind::Byte => { encoder.i8(i8::try_from(encode::integer(shape, value)?).map_err(|_| EncodeError::shape(shape))?).map_err(write_error)?; }
        ShapeKind::Short => { encoder.i16(i16::try_from(encode::integer(shape, value)?).map_err(|_| EncodeError::shape(shape))?).map_err(write_error)?; }
        ShapeKind::Integer | ShapeKind::IntEnum => { encoder.i32(i32::try_from(encode::integer(shape, value)?).map_err(|_| EncodeError::shape(shape))?).map_err(write_error)?; }
        ShapeKind::Long => { encoder.i64(encode::integer(shape, value)?).map_err(write_error)?; }
        ShapeKind::Float => { encoder.f32(encode::float32(shape, value)?).map_err(write_error)?; }
        ShapeKind::Double => { encoder.f64(encode::float64(shape, value)?).map_err(write_error)?; }
        ShapeKind::Blob => { encoder.bytes(encode::blob(shape, value)?).map_err(write_error)?; }
        ShapeKind::Timestamp => encode_timestamp(encoder, encode::timestamp(shape, value)?, timestamp_format)?,
        ShapeKind::Unit => { encode::unit(shape, value)?; encoder.null().map_err(write_error)?; }
        ShapeKind::Structure => {
            let fields = match value { Value::Map(fields) => fields, _ => return Err(EncodeError::shape(shape)) };
            let members = encode::members(shape, fields, encode::UNKNOWN_MEMBER)?;
            write_map(encoder, service, &members)?;
        }
        ShapeKind::Union => {
            let (member, variant) = encode::union(shape, value)?;
            encoder.begin_map().map_err(write_error)?;
            encoder.str(&member.name).map_err(write_error)?;
            encode_shape(encoder, service, member.target, variant, member.timestamp_format)?;
            encoder.end().map_err(write_error)?;
        }
        ShapeKind::List(list) => {
            let values = encode::list(shape, value)?;
            encoder.begin_array().map_err(write_error)?;
            for item in values {
                if matches!(item, Value::Null) && list.sparse { encoder.null().map_err(write_error)?; }
                else { encode_shape(encoder, service, list.element.target, item, list.element.timestamp_format)?; }
            }
            encoder.end().map_err(write_error)?;
        }
        ShapeKind::Map(map) => {
            let entries = encode::map(shape, value)?;
            encoder.begin_map().map_err(write_error)?;
            for (key, item) in entries {
                encoder.str(key).map_err(write_error)?;
                if matches!(item, Value::Null) && map.sparse { encoder.null().map_err(write_error)?; }
                else { encode_shape(encoder, service, map.value.target, item, map.value.timestamp_format)?; }
            }
            encoder.end().map_err(write_error)?;
        }
        ShapeKind::Document => encode_document(encoder, value)?,
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => return Err(EncodeError::invalid(format!("unsupported input shape {}", shape.name))),
    }
    Ok(())
}

fn write_map(
    encoder: &mut Encoder<Vec<u8>>,
    service: &ServiceIr,
    members: &[(&crate::ir::MemberIr, &Value)],
) -> Result<(), EncodeError> {
    encoder.begin_map().map_err(write_error)?;
    for (member, value) in members {
        encoder.str(&member.name).map_err(write_error)?;
        encode_shape(encoder, service, member.target, value, member.timestamp_format)?;
    }
    encoder.end().map_err(write_error)?;
    Ok(())
}

fn encode_timestamp(
    encoder: &mut Encoder<Vec<u8>>,
    value: aws_smithy_types::DateTime,
    format: Option<crate::ir::TimestampFormat>,
) -> Result<(), EncodeError> {
    let _ = format;
    encoder.tag(minicbor::data::Tag::new(1)).map_err(write_error)?;
    encoder.f64(value.as_secs_f64()).map_err(write_error)?;
    Ok(())
}

fn encode_document(encoder: &mut Encoder<Vec<u8>>, value: &Value) -> Result<(), EncodeError> {
    match value {
        Value::Null => { encoder.null().map_err(write_error)?; }
        Value::Bool(value) => { encoder.bool(*value).map_err(write_error)?; }
        Value::Int(value) => { encoder.i64(*value).map_err(write_error)?; }
        Value::Float(value) => { encoder.f64(value.to_f64()).map_err(write_error)?; }
        Value::Text(value) => { encoder.str(value).map_err(write_error)?; }
        Value::Bytes(value) => { encoder.bytes(value).map_err(write_error)?; }
        Value::List(values) => {
            encoder.begin_array().map_err(write_error)?;
            for item in values { encode_document(encoder, item)?; }
            encoder.end().map_err(write_error)?;
        }
        Value::Map(values) => {
            encoder.begin_map().map_err(write_error)?;
            for (key, item) in values {
                match key { Key::Name(name) => encoder.str(name).map_err(write_error)?, _ => return Err(EncodeError::invalid("document map keys must be strings")) };
                encode_document(encoder, item)?;
            }
            encoder.end().map_err(write_error)?;
        }
        _ => return Err(EncodeError::invalid("unsupported document value")),
    }
    Ok(())
}

fn write_error(error: minicbor::encode::Error<std::convert::Infallible>) -> EncodeError {
    EncodeError::invalid(error.to_string())
}

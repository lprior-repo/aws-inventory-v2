use aws_smithy_cbor::Encoder;
use inventory_core::record::{Key, Value};

use crate::encode::{self, EncodeError};
use crate::ir::{ListIr, MemberIr, OperationIr, ServiceIr, ShapeIr, ShapeKind};

pub fn encode_root(
    service: &ServiceIr,
    _: &OperationIr,
    members: &[(&MemberIr, &Value)],
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let mut encoder = Encoder::new(std::mem::take(out));
    let result = structure(&mut encoder, service, members, 0);
    *out = encoder.into_writer();
    result
}

fn structure(
    encoder: &mut Encoder,
    service: &ServiceIr,
    members: &[(&MemberIr, &Value)],
    depth: usize,
) -> Result<(), EncodeError> {
    encoder.begin_map();
    for (member, value) in members {
        encoder.str(&member.name);
        write(
            encoder,
            service,
            service.shape(member.target)?,
            value,
            depth,
        )?;
    }
    encoder.end();
    Ok(())
}

fn write(
    encoder: &mut Encoder,
    service: &ServiceIr,
    shape: &ShapeIr,
    value: &Value,
    depth: usize,
) -> Result<(), EncodeError> {
    encode::guard(depth)?;
    let child = depth.saturating_add(1);
    match &shape.kind {
        ShapeKind::Boolean => encoder.boolean(encode::boolean(shape, value)?),
        ShapeKind::String | ShapeKind::Enum => encoder.str(encode::text(shape, value)?),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::IntEnum
        | ShapeKind::Long => encoder.long(encode::integer(shape, value)?),
        ShapeKind::Float => encoder.float(encode::float32(shape, value)?),
        ShapeKind::Double => encoder.double(encode::float64(shape, value)?),
        ShapeKind::Blob => encoder.blob_bytes(encode::blob(shape, value)?),
        ShapeKind::Timestamp => encoder.timestamp(&encode::timestamp(shape, value)?),
        ShapeKind::Unit => {
            encode::unit(shape, value)?;
            encoder.begin_map().end()
        }
        ShapeKind::Structure => {
            return structure(encoder, service, &encode::structure(shape, value)?, child);
        }
        ShapeKind::Union => return union(encoder, service, shape, value, child),
        ShapeKind::List(list) => {
            return write_list(encoder, service, list, encode::list(shape, value)?, child);
        }
        ShapeKind::Map(_) => return write_map(encoder, service, shape, value, child),
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Document | ShapeKind::Other => {
            return Err(encode::unsupported(shape));
        }
    };
    Ok(())
}

fn write_list(
    encoder: &mut Encoder,
    service: &ServiceIr,
    list: &ListIr,
    items: &[Value],
    child: usize,
) -> Result<(), EncodeError> {
    let target = service.shape(list.element.target)?;
    if service.legacy {
        encoder.array(items.len());
    } else {
        encoder.begin_array();
    }
    for item in items {
        element(encoder, service, (target, item), list.sparse, child)?;
    }
    if !service.legacy {
        encoder.end();
    }
    Ok(())
}

fn write_map(
    encoder: &mut Encoder,
    service: &ServiceIr,
    shape: &ShapeIr,
    value: &Value,
    child: usize,
) -> Result<(), EncodeError> {
    let (ShapeKind::Map(map), Value::Map(items)) = (&shape.kind, value) else {
        return Err(EncodeError::shape(shape));
    };
    let target = service.shape(map.value.target)?;
    if service.legacy {
        encoder.map(items.len());
    } else {
        encoder.begin_map();
    }
    for (key, item) in items {
        let Key::Name(name) = key else {
            return Err(EncodeError::shape(shape));
        };
        encoder.str(name);
        element(encoder, service, (target, item), map.sparse, child)?;
    }
    if !service.legacy {
        encoder.end();
    }
    Ok(())
}

fn union(
    encoder: &mut Encoder,
    service: &ServiceIr,
    shape: &ShapeIr,
    value: &Value,
    child: usize,
) -> Result<(), EncodeError> {
    let (member, inner) = encode::union(shape, value)?;
    let target = service.shape(member.target)?;
    if matches!(target.kind, ShapeKind::Unit) && !matches!(inner, Value::Null) {
        return Err(EncodeError::invalid(encode::UNIT_VARIANT));
    }
    if service.legacy {
        encoder.map(1);
    } else {
        encoder.begin_map();
    }
    encoder.str(&member.name);
    write(encoder, service, target, inner, child)?;
    if !service.legacy {
        encoder.end();
    }
    Ok(())
}

fn element(
    encoder: &mut Encoder,
    service: &ServiceIr,
    (target, value): (&ShapeIr, &Value),
    sparse: bool,
    depth: usize,
) -> Result<(), EncodeError> {
    if matches!(value, Value::Null) && sparse {
        encoder.null();
        Ok(())
    } else {
        write(encoder, service, target, value, depth)
    }
}

#[cfg(test)]
mod invariant_tests;

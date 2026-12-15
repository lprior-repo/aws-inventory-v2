#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use aws_smithy_types::base64;
use aws_smithy_types::date_time::Format;
use aws_smithy_types::primitive::Encoder;

use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Key, Value};

use crate::MAX_DEPTH;
use crate::encode::{self, EncodeError};
use crate::ir::{ListIr, MapIr, MemberIr, OperationIr, ServiceIr, ShapeIr, ShapeKind};

const DEPTH: &str = "input nesting exceeds record depth limit";

pub fn encode_root(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &[(&MemberIr, &Value)],
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let _input = service.shape(operation.input)?;
    out.push(b'{');
    let mut pending = false;
    for (member, field) in members {
        if pending {
            out.push(b',');
        }
        pending = true;
        write_member_key(member, service, out);
        let target = service.shape(member.target)?;
        write_value(service, target, member.timestamp_format, field, out, 0)?;
    }
    out.push(b'}');
    Ok(())
}

pub fn encode_payload(
    service: &ServiceIr,
    member: &MemberIr,
    value: &Value,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let target = service.shape(member.target)?;
    match &target.kind {
        ShapeKind::Structure | ShapeKind::Union | ShapeKind::Document => {
            write_value(service, target, member.timestamp_format, value, out, 0)
        }
        _ => Err(EncodeError::invalid(format!(
            "unsupported payload shape {}",
            target.name
        ))),
    }
}

fn write_value(
    service: &ServiceIr,
    target: &ShapeIr,
    near: Option<TimestampFormat>,
    value: &Value,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    match &target.kind {
        ShapeKind::String | ShapeKind::Enum => {
            let text = encode::text(target, value)?;
            write_quoted(text, out);
        }
        ShapeKind::Boolean => {
            let flag = encode::boolean(target, value)?;
            let text: &[u8] = if flag { b"true" } else { b"false" };
            out.extend_from_slice(text);
        }
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => {
            write_integer(encode::integer(target, value)?, out);
        }
        ShapeKind::Float => write_float_value(service, target, value, out)?,
        ShapeKind::Double => {
            let number = encode::float64(target, value)?;
            let mut encoder = Encoder::from(number);
            write_float_text(encoder.encode(), number.is_finite(), out);
        }
        ShapeKind::Blob => {
            let bytes = encode::blob(target, value)?;
            let encoded = base64::encode(bytes);
            write_quoted(&encoded, out);
        }
        ShapeKind::Timestamp => write_timestamp_value(target, near, value, out)?,
        ShapeKind::Unit => {
            encode::unit(target, value)?;
            out.extend_from_slice(b"{}");
        }
        ShapeKind::Document => write_document_value(value, out, depth)?,
        ShapeKind::Structure => write_structure_value(service, target, value, out, deeper(depth)?)?,
        ShapeKind::Union => write_union_value(service, target, value, out, deeper(depth)?)?,
        ShapeKind::List(list) => {
            write_list_value(service, target, list, value, out, deeper(depth)?)?
        }
        ShapeKind::Map(map) => write_map_value(service, target, map, value, out, deeper(depth)?)?,
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
            return Err(EncodeError::invalid(format!(
                "unsupported input shape {}",
                target.name
            )));
        }
    }
    Ok(())
}

fn write_structure_value(
    service: &ServiceIr,
    target: &ShapeIr,
    value: &Value,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    if depth > MAX_DEPTH {
        return Err(EncodeError::invalid(DEPTH));
    }
    let members = encode::structure(target, value)?;
    out.push(b'{');
    let mut pending = false;
    for (member, field) in members {
        if pending {
            out.push(b',');
        }
        pending = true;
        write_member_key(member, service, out);
        let member_shape = service.shape(member.target)?;
        write_value(
            service,
            member_shape,
            member.timestamp_format,
            field,
            out,
            depth,
        )?;
    }
    out.push(b'}');
    Ok(())
}

fn write_union_value(
    service: &ServiceIr,
    target: &ShapeIr,
    value: &Value,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    if depth > MAX_DEPTH {
        return Err(EncodeError::invalid(DEPTH));
    }
    let (member, inner) = encode::union(target, value)?;
    out.push(b'{');
    write_member_key(member, service, out);
    let variant = service.shape(member.target)?;
    match &variant.kind {
        ShapeKind::Unit => match inner {
            Value::Null => out.extend_from_slice(b"{}"),
            _ => return Err(EncodeError::invalid(encode::UNIT_VARIANT)),
        },
        _ => write_value(service, variant, member.timestamp_format, inner, out, depth)?,
    }
    out.push(b'}');
    Ok(())
}

fn write_list_value(
    service: &ServiceIr,
    target: &ShapeIr,
    list: &ListIr,
    value: &Value,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    if depth > MAX_DEPTH {
        return Err(EncodeError::invalid(DEPTH));
    }
    let items = encode::list(target, value)?;
    let element = service.shape(list.element.target)?;
    out.push(b'[');
    let mut pending = false;
    for item in items {
        if pending {
            out.push(b',');
        }
        pending = true;
        if list.sparse && matches!(item, Value::Null) {
            out.extend_from_slice(b"null");
        } else {
            write_value(
                service,
                element,
                list.element.timestamp_format,
                item,
                out,
                depth,
            )?;
        }
    }
    out.push(b']');
    Ok(())
}

fn write_map_value(
    service: &ServiceIr,
    target: &ShapeIr,
    map: &MapIr,
    value: &Value,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    if depth > MAX_DEPTH {
        return Err(EncodeError::invalid(DEPTH));
    }
    let entries = encode::map(target, value)?;
    let value_shape = service.shape(map.value.target)?;
    out.push(b'{');
    let mut pending = false;
    for (key, field) in entries {
        if pending {
            out.push(b',');
        }
        pending = true;
        write_key(key, out);
        if map.sparse && matches!(field, Value::Null) {
            out.extend_from_slice(b"null");
        } else {
            write_value(
                service,
                value_shape,
                map.value.timestamp_format,
                field,
                out,
                depth,
            )?;
        }
    }
    out.push(b'}');
    Ok(())
}

fn write_document_value(value: &Value, out: &mut Vec<u8>, depth: usize) -> Result<(), EncodeError> {
    if depth > MAX_DEPTH {
        return Err(EncodeError::invalid(DEPTH));
    }
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(flag) => {
            let text: &[u8] = if *flag { b"true" } else { b"false" };
            out.extend_from_slice(text);
        }
        Value::Int(number) => write_integer(*number, out),
        Value::Float(number) => {
            let wide = number.to_f64();
            let mut encoder = Encoder::from(wide);
            write_float_text(encoder.encode(), wide.is_finite(), out);
        }
        Value::Text(text) => write_quoted(text, out),
        Value::List(items) => write_document_array(items, out, deeper(depth)?)?,
        Value::Map(entries) => write_document_object(entries, out, deeper(depth)?)?,
        Value::Bytes(_) | Value::Time(_) => {
            return Err(EncodeError::invalid(
                "document cannot contain bytes or time",
            ));
        }
    }
    Ok(())
}

fn write_document_array(
    items: &[Value],
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    out.push(b'[');
    let mut pending = false;
    for item in items {
        if pending {
            out.push(b',');
        }
        pending = true;
        write_document_value(item, out, depth)?;
    }
    out.push(b']');
    Ok(())
}

fn write_document_object(
    entries: &BTreeMap<Key, Value>,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), EncodeError> {
    out.push(b'{');
    let mut pending = false;
    for (key, value) in entries {
        if pending {
            out.push(b',');
        }
        pending = true;
        match key {
            Key::Name(name) => write_key(name, out),
            Key::Field(_) => return Err(EncodeError::invalid("document map keys must be names")),
        }
        write_document_value(value, out, depth)?;
    }
    out.push(b'}');
    Ok(())
}

fn write_timestamp_value(
    target: &ShapeIr,
    near: Option<TimestampFormat>,
    value: &Value,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let date_time = encode::timestamp(target, value)?;
    let format = near
        .or(target.timestamp_format)
        .map_or(TimestampFormat::EpochSeconds, |format| format);
    let smithy = smithy_format(format);
    let formatted = date_time
        .fmt(smithy)
        .map_err(|error| EncodeError::invalid(format!("failed to format timestamp: {error}")))?;
    match smithy {
        Format::EpochSeconds => out.extend_from_slice(formatted.as_bytes()),
        _ => {
            out.push(b'"');
            out.extend_from_slice(formatted.as_bytes());
            out.push(b'"');
        }
    }
    Ok(())
}

fn smithy_format(format: TimestampFormat) -> Format {
    match format {
        TimestampFormat::DateTime => Format::DateTime,
        TimestampFormat::HttpDate => Format::HttpDate,
        TimestampFormat::EpochSeconds => Format::EpochSeconds,
    }
}

fn deeper(depth: usize) -> Result<usize, EncodeError> {
    depth
        .checked_add(1)
        .ok_or_else(|| EncodeError::invalid(DEPTH))
}

fn write_member_key(member: &MemberIr, service: &ServiceIr, out: &mut Vec<u8>) {
    let name: &str = match service.protocol {
        RuntimeProtocol::RestJson1 => member.json_name(),
        _ => member.name.as_ref(),
    };
    write_key(name, out);
}

fn write_key(key: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    write_escaped(key, out);
    out.extend_from_slice(b"\":");
}

fn write_escaped(value: &str, out: &mut Vec<u8>) {
    let mut bytes = value.as_bytes();
    while let Some(position) = bytes
        .iter()
        .position(|b| *b < 0x20 || matches!(b, b'"' | b'\\'))
    {
        let (plain, escaped) = bytes.split_at(position);
        out.extend_from_slice(plain);
        let Some((&byte, rest)) = escaped.split_first() else {
            return;
        };
        bytes = rest;
        match byte {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x09 => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            0x0C => out.extend_from_slice(b"\\f"),
            _ => write_control(byte, out),
        }
    }
    out.extend_from_slice(bytes);
}

fn write_control(byte: u8, out: &mut Vec<u8>) {
    out.extend_from_slice(b"\\u00");
    out.push(hex_digit(byte >> 4));
    out.push(hex_digit(byte & 0x0f));
}

fn hex_digit(value: u8) -> u8 {
    if value < 10 {
        b'0'.saturating_add(value)
    } else {
        (b'a' - 10).saturating_add(value)
    }
}

fn write_quoted(value: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    write_escaped(value, out);
    out.push(b'"');
}

fn write_integer(value: i64, out: &mut Vec<u8>) {
    let mut encoder = Encoder::from(value);
    out.extend_from_slice(encoder.encode().as_bytes());
}

fn write_float_text(encoded: &str, finite: bool, out: &mut Vec<u8>) {
    if finite {
        out.extend_from_slice(encoded.as_bytes());
    } else {
        out.push(b'"');
        out.extend_from_slice(encoded.as_bytes());
        out.push(b'"');
    }
}

fn write_float_value(
    service: &ServiceIr,
    target: &ShapeIr,
    value: &Value,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let number = encode::float32(target, value)?;
    let finite = number.is_finite();
    let mut encoder = if service.legacy {
        Encoder::from(f64::from(number))
    } else {
        Encoder::from(number)
    };
    write_float_text(encoder.encode(), finite, out);
    Ok(())
}

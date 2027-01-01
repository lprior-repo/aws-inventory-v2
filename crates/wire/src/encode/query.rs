#[cfg(test)]
mod tests;

use aws_smithy_types::date_time::Format;
use aws_smithy_types::primitive::Encoder;
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::Value;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use super::{EncodeError, guard, smithy_format, unsupported};
use crate::ir::{
    ElementIr, ListIr, MapIr, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind,
};

const LIST_ITEM: &str = "member";
const MAP_ENTRY: &str = ".entry";
const MAP_KEY: &str = "key";
const MAP_VALUE: &str = "value";
const RESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

type Members<'a> = [(&'a MemberIr, &'a Value)];

struct Slot<'a> {
    name: &'a str,
    target: ShapeId,
    format: Option<TimestampFormat>,
    flattened: bool,
    element: bool,
}

impl<'a> Slot<'a> {
    fn member(member: &'a MemberIr) -> Self {
        Self {
            name: member.query_name(),
            target: member.target,
            format: member.timestamp_format,
            flattened: member.xml_flattened,
            element: false,
        }
    }

    fn element(element: &'a ElementIr, fallback: &'a str) -> Self {
        Self {
            name: element.xml_name_or(fallback),
            target: element.target,
            format: element.timestamp_format,
            flattened: false,
            element: true,
        }
    }
}

struct Writer<'a, 'o> {
    service: &'a ServiceIr,
    ec2: bool,
    out: &'o mut Vec<u8>,
    prefix: String,
}

pub fn encode_root(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    out.extend_from_slice(b"Action=");
    escape(&operation.name, out);
    out.extend_from_slice(b"&Version=");
    escape(&service.version, out);
    let mut writer = Writer {
        service,
        ec2: service.protocol == RuntimeProtocol::Ec2Query,
        out,
        prefix: String::new(),
    };
    writer.fields(members, 0)
}

fn escape(text: &str, out: &mut Vec<u8>) {
    for chunk in utf8_percent_encode(text, RESERVED) {
        out.extend_from_slice(chunk.as_bytes());
    }
}

fn ordinal(index: usize) -> Encoder {
    Encoder::from(u64::try_from(index).map_or(u64::MAX, |item_index| item_index.saturating_add(1)))
}

impl<'a> Writer<'a, '_> {
    fn shape(&self, id: ShapeId) -> Result<&'a ShapeIr, EncodeError> {
        Ok(self.service.shape(id)?)
    }

    fn descend(&mut self, name: &str, capitalize: bool) -> usize {
        let mark = self.prefix.len();
        if mark != 0 {
            self.prefix.push('.');
        }
        let mut letters = name.chars();
        match letters.next() {
            Some(first) if capitalize => self.prefix.extend(first.to_uppercase()),
            Some(first) => self.prefix.push(first),
            None => {}
        }
        self.prefix.push_str(letters.as_str());
        mark
    }

    fn param(&mut self, text: &str) {
        self.out.push(b'&');
        self.out.extend_from_slice(self.prefix.as_bytes());
        self.out.push(b'=');
        escape(text, self.out);
    }

    fn fields(&mut self, members: &Members<'_>, depth: usize) -> Result<(), EncodeError> {
        guard(depth)?;
        for (member, value) in members {
            let mark = self.descend(member.query_name(), false);
            let written = self.value(&Slot::member(member), value, depth);
            self.prefix.truncate(mark);
            written?;
        }
        Ok(())
    }

    fn value(&mut self, slot: &Slot<'_>, value: &Value, depth: usize) -> Result<(), EncodeError> {
        let target = self.shape(slot.target)?;
        let deeper = depth.saturating_add(1);
        match &target.kind {
            ShapeKind::Structure => self.fields(&super::structure(target, value)?, deeper),
            ShapeKind::Union => {
                let mark = self.descend(slot.name, self.ec2 && slot.element);
                let written = self.union(target, value, deeper);
                self.prefix.truncate(mark);
                written
            }
            ShapeKind::List(list) => self.list(slot, list, target, value, deeper),
            ShapeKind::Map(map) => self.map(slot, map, target, value, deeper),
            ShapeKind::Blob
            | ShapeKind::Boolean
            | ShapeKind::String
            | ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::Float
            | ShapeKind::Double
            | ShapeKind::Timestamp
            | ShapeKind::Enum
            | ShapeKind::IntEnum => self.write_scalar(slot.format, target, value),
            ShapeKind::BigInteger
            | ShapeKind::BigDecimal
            | ShapeKind::Document
            | ShapeKind::Unit
            | ShapeKind::Other => Err(unsupported(target)),
        }
    }

    fn union(&mut self, shape: &ShapeIr, value: &Value, depth: usize) -> Result<(), EncodeError> {
        guard(depth)?;
        let (member, resolved_value) = super::union(shape, value)?;
        self.value(&Slot::member(member), resolved_value, depth)
    }

    fn list(
        &mut self,
        slot: &Slot<'_>,
        list: &ListIr,
        target: &ShapeIr,
        value: &Value,
        depth: usize,
    ) -> Result<(), EncodeError> {
        let items = super::list(target, value)?;
        if items.is_empty() {
            if !self.ec2 {
                self.param("");
            }
            return Ok(());
        }
        let flat = self.ec2 || slot.flattened;
        let item = Slot::element(&list.element, LIST_ITEM);
        for (index, entry) in items.iter().enumerate() {
            let mark = self.prefix.len();
            if !flat {
                self.prefix.push('.');
                self.prefix.push_str(item.name);
            }
            self.prefix.push('.');
            self.prefix.push_str(ordinal(index).encode());
            let written = self.value(&item, entry, depth);
            self.prefix.truncate(mark);
            written?;
        }
        Ok(())
    }

    fn map(
        &mut self,
        slot: &Slot<'_>,
        map: &MapIr,
        target: &ShapeIr,
        value: &Value,
        depth: usize,
    ) -> Result<(), EncodeError> {
        let flat = self.ec2 || slot.flattened;
        let key_name = if self.ec2 {
            MAP_KEY
        } else {
            map.key.xml_name_or(MAP_KEY)
        };
        let item = if self.ec2 {
            Slot {
                name: MAP_VALUE,
                ..Slot::element(&map.value, MAP_VALUE)
            }
        } else {
            Slot::element(&map.value, MAP_VALUE)
        };
        for (index, (key, entry)) in super::map(target, value)?.into_iter().enumerate() {
            let mark = self.prefix.len();
            if !flat {
                self.prefix.push_str(MAP_ENTRY);
            }
            self.prefix.push('.');
            self.prefix.push_str(ordinal(index).encode());
            self.prefix.push('.');
            let stem = self.prefix.len();
            self.prefix.push_str(key_name);
            self.param(key);
            self.prefix.truncate(stem);
            self.prefix.push_str(item.name);
            let written = self.value(&item, entry, depth);
            self.prefix.truncate(mark);
            written?;
        }
        Ok(())
    }

    fn write_scalar(
        &mut self,
        format: Option<TimestampFormat>,
        target: &ShapeIr,
        value: &Value,
    ) -> Result<(), EncodeError> {
        match &target.kind {
            ShapeKind::String | ShapeKind::Enum => self.param(super::text(target, value)?),
            ShapeKind::Boolean => self.param(if super::boolean(target, value)? {
                "true"
            } else {
                "false"
            }),
            ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::IntEnum => {
                let mut encoder = Encoder::from(super::integer(target, value)?);
                self.param(encoder.encode());
            }
            ShapeKind::Float => {
                let mut encoder = Encoder::from(f64::from(super::float32(target, value)?));
                self.param(encoder.encode());
            }
            ShapeKind::Double => {
                let mut encoder = Encoder::from(super::float64(target, value)?);
                self.param(encoder.encode());
            }
            ShapeKind::Blob => {
                let encoded = aws_smithy_types::base64::encode(super::blob(target, value)?);
                self.param(&encoded);
            }
            ShapeKind::Timestamp => {
                let inner_format = format
                    .or(target.timestamp_format)
                    .map_or(Format::DateTime, smithy_format);
                let encoded = super::timestamp(target, value)?
                    .fmt(inner_format)
                    .map_err(|error| EncodeError::invalid(error.to_string()))?;
                self.param(&encoded);
            }
            ShapeKind::BigInteger
            | ShapeKind::BigDecimal
            | ShapeKind::Document
            | ShapeKind::Unit
            | ShapeKind::Structure
            | ShapeKind::Union
            | ShapeKind::List(_)
            | ShapeKind::Map(_)
            | ShapeKind::Other => return Err(unsupported(target)),
        }
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;

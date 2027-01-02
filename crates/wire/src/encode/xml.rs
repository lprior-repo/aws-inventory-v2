use aws_smithy_types::date_time::Format;
use aws_smithy_types::primitive::Encoder;
use aws_smithy_xml::encode::{ElWriter, ScopeWriter, XmlWriter};
use inventory_core::catalog::TimestampFormat;
use inventory_core::record::Value;

use super::{EncodeError, guard, smithy_format};
use crate::ir::{
    ElementIr, MapIr, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind, XmlNamespaceIr,
};

const LIST_ITEM: &str = "member";
const MAP_ENTRY: &str = "entry";
const MAP_KEY: &str = "key";
const MAP_VALUE: &str = "value";

type Members<'a> = [(&'a MemberIr, &'a Value)];

struct Element<'a> {
    name: &'a str,
    namespace: Option<&'a XmlNamespaceIr>,
    format: Option<TimestampFormat>,
    target: ShapeId,
    flattened: bool,
}

impl<'a> Element<'a> {
    fn member(member: &'a MemberIr) -> Self {
        Self {
            name: member.xml_name(),
            namespace: member.xml_namespace.as_ref(),
            format: member.timestamp_format,
            target: member.target,
            flattened: member.xml_flattened,
        }
    }

    const fn item(element: &'a ElementIr, name: &'a str) -> Self {
        Self {
            name,
            namespace: element.xml_namespace.as_ref(),
            format: element.timestamp_format,
            target: element.target,
            flattened: false,
        }
    }
}

struct Encoding<'a> {
    service: &'a ServiceIr,
}

pub fn encode_root(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let shape = service.shape(operation.input)?;
    let namespace = shape
        .xml_namespace
        .as_ref()
        .or(service.xml_namespace.as_ref());
    let mut document = String::new();
    {
        let mut writer = XmlWriter::new(&mut document);
        let root = qualified(writer.start_el(shape.xml_name()), namespace);
        Encoding { service }.fields(members, root, true, 0)?;
    }
    out.extend_from_slice(document.as_bytes());
    Ok(())
}

pub fn encode_payload(
    service: &ServiceIr,
    member: &MemberIr,
    value: &Value,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let target = service.shape(member.target)?;
    let name = member
        .xml_name
        .as_deref()
        .map_or_else(|| target.xml_name(), |name| name);
    let namespace = target
        .xml_namespace
        .as_ref()
        .or(service.xml_namespace.as_ref());
    let encoding = Encoding { service };
    let mut document = String::new();
    {
        let mut writer = XmlWriter::new(&mut document);
        let root = qualified(writer.start_el(name), namespace);
        if matches!(target.kind, ShapeKind::Structure) {
            encoding.fields(&super::structure(target, value)?, root, false, 0)?;
        } else if matches!(target.kind, ShapeKind::Union) {
            encoding.union(target, value, root, 0)?;
        } else {
            return Err(unsupported(target));
        }
    }
    out.extend_from_slice(document.as_bytes());
    Ok(())
}

fn unsupported(target: &ShapeIr) -> EncodeError {
    EncodeError::invalid(format!(
        "unsupported XML input shape {} of kind {}",
        target.name,
        target.kind.name()
    ))
}

fn qualified<'a, 'b>(
    element: ElWriter<'a, 'b>,
    namespace: Option<&XmlNamespaceIr>,
) -> ElWriter<'a, 'b> {
    match namespace {
        Some(present_namespace) => {
            element.write_ns(&present_namespace.uri, present_namespace.prefix.as_deref())
        }
        None => element,
    }
}

fn zero(target: &ShapeIr, value: &Value) -> bool {
    match (&target.kind, value) {
        (ShapeKind::Boolean, Value::Bool(flag)) => !flag,
        (
            ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::IntEnum
            | ShapeKind::Float
            | ShapeKind::Double,
            Value::Int(number),
        ) => *number == 0,
        (ShapeKind::Float | ShapeKind::Double, Value::Float(number)) => number.to_f64() == 0.0,
        _ => false,
    }
}

impl Encoding<'_> {
    fn shape(&self, id: ShapeId) -> Result<&ShapeIr, EncodeError> {
        Ok(self.service.shape(id)?)
    }

    fn omitted(&self, member: &MemberIr, value: &Value) -> Result<bool, EncodeError> {
        let defaulted = member.always_emitted && !member.required && !member.client_optional;
        Ok(defaulted && zero(self.shape(member.target)?, value))
    }

    fn fields(
        &self,
        members: &Members<'_>,
        mut element: ElWriter<'_, '_>,
        input: bool,
        depth: usize,
    ) -> Result<(), EncodeError> {
        guard(depth)?;
        for (member, value) in members.iter().filter(|(member, _)| member.xml_attribute) {
            let target = self.shape(member.target)?;
            let text = self.scalar(member.timestamp_format, target, value)?;
            element.write_attribute(member.xml_name(), &text);
        }
        let mut scope = element.finish();
        for (member, value) in members.iter().filter(|(member, _)| !member.xml_attribute) {
            if !input && self.omitted(member, value)? {
                continue;
            }
            self.element(&mut scope, &Element::member(member), value, depth)?;
        }
        scope.finish();
        Ok(())
    }

    fn union(
        &self,
        shape: &ShapeIr,
        value: &Value,
        element: ElWriter<'_, '_>,
        depth: usize,
    ) -> Result<(), EncodeError> {
        guard(depth)?;
        let (member, resolved_value) = super::union(shape, value)?;
        let mut scope = element.finish();
        self.element(&mut scope, &Element::member(member), resolved_value, depth)?;
        scope.finish();
        Ok(())
    }

    fn element(
        &self,
        scope: &mut ScopeWriter<'_, '_>,
        element: &Element<'_>,
        value: &Value,
        depth: usize,
    ) -> Result<(), EncodeError> {
        let target = self.shape(element.target)?;
        let deeper = depth.saturating_add(1);
        match &target.kind {
            ShapeKind::Structure => {
                let inner = qualified(scope.start_el(element.name), element.namespace);
                self.fields(&super::structure(target, value)?, inner, false, deeper)
            }
            ShapeKind::Union => {
                let inner = qualified(scope.start_el(element.name), element.namespace);
                self.union(target, value, inner, deeper)
            }
            ShapeKind::List(list) if element.flattened => {
                let item = Element::item(&list.element, element.name);
                super::list(target, value)?
                    .iter()
                    .try_for_each(|entry| self.element(scope, &item, entry, deeper))
            }
            ShapeKind::List(list) => {
                let mut inner = qualified(scope.start_el(element.name), element.namespace).finish();
                let item = Element::item(&list.element, list.element.xml_name_or(LIST_ITEM));
                super::list(target, value)?
                    .iter()
                    .try_for_each(|entry| self.element(&mut inner, &item, entry, deeper))
            }
            ShapeKind::Map(map) if element.flattened => {
                self.entries(scope, (element.name, map), (target, value), deeper)
            }
            ShapeKind::Map(map) => {
                let mut inner = qualified(scope.start_el(element.name), element.namespace).finish();
                self.entries(&mut inner, (MAP_ENTRY, map), (target, value), deeper)
            }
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
            | ShapeKind::IntEnum => {
                let text = self.scalar(element.format, target, value)?;
                let mut inner = qualified(scope.start_el(element.name), element.namespace).finish();
                inner.data(&text);
                Ok(())
            }
            ShapeKind::BigInteger
            | ShapeKind::BigDecimal
            | ShapeKind::Document
            | ShapeKind::Unit
            | ShapeKind::Other => Err(unsupported(target)),
        }
    }

    fn entries(
        &self,
        scope: &mut ScopeWriter<'_, '_>,
        (name, map): (&str, &MapIr),
        (target, value): (&ShapeIr, &Value),
        depth: usize,
    ) -> Result<(), EncodeError> {
        let item = Element::item(&map.value, map.value.xml_name_or(MAP_VALUE));
        for (key, entry) in super::map(target, value)? {
            let mut inner = scope.start_el(name).finish();
            {
                let label = inner.start_el(map.key.xml_name_or(MAP_KEY));
                let mut label_ref = qualified(label, map.key.xml_namespace.as_ref()).finish();
                label_ref.data(key);
            }
            self.element(&mut inner, &item, entry, depth)?;
        }
        Ok(())
    }

    fn scalar(
        &self,
        format: Option<TimestampFormat>,
        target: &ShapeIr,
        value: &Value,
    ) -> Result<String, EncodeError> {
        Ok(match &target.kind {
            ShapeKind::String | ShapeKind::Enum => super::text(target, value)?.to_owned(),
            ShapeKind::Boolean => super::boolean(target, value)?.to_string(),
            ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::IntEnum => super::integer(target, value)?.to_string(),
            ShapeKind::Float => Encoder::from(super::float32(target, value)?)
                .encode()
                .to_owned(),
            ShapeKind::Double => Encoder::from(super::float64(target, value)?)
                .encode()
                .to_owned(),
            ShapeKind::Blob => aws_smithy_types::base64::encode(super::blob(target, value)?),
            ShapeKind::Timestamp => {
                let inner_format = format
                    .or(target.timestamp_format)
                    .map_or(Format::DateTime, smithy_format);
                super::timestamp(target, value)?
                    .fmt(inner_format)
                    .map_err(|error| EncodeError::invalid(error.to_string()))?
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
        })
    }
}

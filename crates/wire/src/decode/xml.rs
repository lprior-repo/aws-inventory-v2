#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::str::FromStr;

use aws_smithy_types::DateTime;
use aws_smithy_types::base64;
use aws_smithy_types::date_time::Format;
use aws_smithy_types::primitive::Parse;
use aws_smithy_xml::decode::{Document, ScopedDecoder, StartEl, XmlDecodeError, try_data};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Float, Key, Time, Value};

use super::{DecodeContext, DecodeError, defaults, single};
use crate::ir::{
    Binding, ElementIr, ListIr, MapIr, MemberIr, OperationIr, ServiceIr, ShapeIr, ShapeKind,
};

const UNCHECKED_ROOT_SERVICE: &str = "s3";
const UNCHECKED_ROOT_OPERATIONS: [&str; 3] = [
    "CreateSession",
    "GetObjectAttributes",
    "ListDirectoryBuckets",
];
const MIXED_VARIANTS: &str = "invalid input: encountered mixed variants in union";
const ABSENT_VARIANT: &str = "expected a union variant";

pub fn decode_root(
    context: &DecodeContext<'_>,
    operation: &OperationIr,
    body: &[u8],
) -> Result<BTreeMap<Key, Value>, DecodeError> {
    let xml = Xml::new(context);
    let shape = context.shape(operation.output)?;
    let protocol = context.service.protocol;
    let document_only = match protocol {
        RuntimeProtocol::RestXml => true,
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => false,
        RuntimeProtocol::AwsJson10
        | RuntimeProtocol::AwsJson11
        | RuntimeProtocol::RpcV2Cbor
        | RuntimeProtocol::RestJson1 => return Err(foreign(context.service)),
    };
    let mut fields = BTreeMap::new();
    if !shape
        .members
        .iter()
        .any(|member| !document_only || member.binding == Binding::Document)
    {
        return Ok(fields);
    }
    let mut document = xml.document(body)?;
    let mut root = document.root_element().map_err(library)?;
    match protocol {
        RuntimeProtocol::RestXml if operation.s3_unwrapped_xml_output => {
            xml.unwrapped(shape, &mut root, &mut fields)?;
        }
        RuntimeProtocol::RestXml => {
            xml.document_root(operation, shape, root.start_el())?;
            xml.members(shape, &mut root, (0, true), &mut fields)?;
        }
        RuntimeProtocol::AwsQuery => xml.result(operation, shape, &mut root, &mut fields)?,
        RuntimeProtocol::Ec2Query => {
            response_root(operation, root.start_el())?;
            xml.members(shape, &mut root, (0, false), &mut fields)?;
        }
        RuntimeProtocol::AwsJson10
        | RuntimeProtocol::AwsJson11
        | RuntimeProtocol::RpcV2Cbor
        | RuntimeProtocol::RestJson1 => return Err(foreign(context.service)),
    }
    Ok(fields)
}

pub fn decode_payload(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    body: &[u8],
) -> Result<Option<Value>, DecodeError> {
    if body.is_empty() || context.excluded(member) {
        return Ok(None);
    }
    let xml = Xml::new(context);
    let target = context.shape(member.target)?;
    if !matches!(target.kind, ShapeKind::Structure | ShapeKind::Union) {
        return Err(DecodeError::unsupported(target));
    }
    context.enter_member(target, 0)?;
    let mut document = xml.document(body)?;
    let mut root = document.root_element().map_err(library)?;
    let name = member
        .xml_name
        .as_deref()
        .or(target.xml_name.as_deref())
        .map_or(&*target.name, |name| name);
    if !xml.lenient && !root.start_el().matches(name) {
        return Err(custom(format!(
            "invalid root, expected {name} got {:?}",
            root.start_el()
        )));
    }
    xml.value(target, None, &mut root, 0).map(Some)
}

struct Xml<'c, 'a> {
    context: &'c DecodeContext<'a>,
    lenient: bool,
}

enum Variant {
    Absent,
    Unknown,
    Known(BTreeMap<Key, Value>),
}

impl Variant {
    fn record_unknown(&mut self, lenient: bool) {
        if !lenient || matches!(self, Self::Absent) {
            *self = Self::Unknown;
        }
    }
}

impl<'c, 'a> Xml<'c, 'a> {
    fn new(context: &'c DecodeContext<'a>) -> Self {
        Self {
            context,
            lenient: !context.service.legacy,
        }
    }

    fn document<'b>(&self, body: &'b [u8]) -> Result<Document<'b>, DecodeError> {
        match Document::try_from(body) {
            Ok(document) => Ok(document),
            Err(_) if self.lenient => Err(custom("no root element")),
            Err(error) => Err(library(error)),
        }
    }

    fn document_root(
        &self,
        operation: &OperationIr,
        shape: &ShapeIr,
        element: &StartEl<'_>,
    ) -> Result<(), DecodeError> {
        let name = shape.xml_name();
        if self.lenient || unchecked_root(self.context.service, operation) || element.matches(name)
        {
            return Ok(());
        }
        Err(custom(format!(
            "encountered invalid XML root: expected {name} but got {element:?}. This is likely a bug in the SDK."
        )))
    }

    fn result(
        &self,
        operation: &OperationIr,
        shape: &ShapeIr,
        root: &mut ScopedDecoder<'_, '_>,
        fields: &mut BTreeMap<Key, Value>,
    ) -> Result<(), DecodeError> {
        response_root(operation, root.start_el())?;
        let Some(mut result) = root.next_tag() else {
            return Err(custom(format!("expected {}Result tag", operation.name)));
        };
        if !wraps(result.start_el(), operation, "Result") {
            return Err(custom(format!(
                "invalid result, expected {}Result got {:?}",
                operation.name,
                result.start_el()
            )));
        }
        self.members(shape, &mut result, (0, false), fields)
    }

    fn unwrapped(
        &self,
        shape: &ShapeIr,
        root: &mut ScopedDecoder<'_, '_>,
        fields: &mut BTreeMap<Key, Value>,
    ) -> Result<(), DecodeError> {
        match find(shape, root.start_el(), true, self.lenient) {
            Some(member) if self.context.excluded(member) => Ok(()),
            Some(member) => self.member(member, root, 0, fields),
            None => {
                let name = shape
                    .members
                    .iter()
                    .find(|member| element_member(member, true))
                    .map_or("", MemberIr::xml_name);
                Err(custom(format!("expected {name} tag")))
            }
        }
    }

    fn members(
        &self,
        shape: &ShapeIr,
        decoder: &mut ScopedDecoder<'_, '_>,
        (depth, document_only): (usize, bool),
        fields: &mut BTreeMap<Key, Value>,
    ) -> Result<(), DecodeError> {
        self.attributes(shape, decoder.start_el(), (depth, document_only), fields)?;
        while let Some(mut tag) = decoder.next_tag() {
            let Some(member) = find(shape, tag.start_el(), document_only, self.lenient) else {
                continue;
            };
            let from_attribute =
                member.xml_attribute && fields.contains_key(&Key::Field(member.field));
            if from_attribute || self.context.excluded(member) {
                continue;
            }
            self.member(member, &mut tag, depth, fields)?;
        }
        Ok(())
    }

    fn attributes(
        &self,
        shape: &ShapeIr,
        element: &StartEl<'_>,
        (depth, document_only): (usize, bool),
        fields: &mut BTreeMap<Key, Value>,
    ) -> Result<(), DecodeError> {
        for member in shape.members.iter().filter(|member| member.xml_attribute) {
            if (document_only && member.binding != Binding::Document)
                || self.context.excluded(member)
            {
                continue;
            }
            let Some(text) = element.attr(member.xml_name()) else {
                continue;
            };
            let target = self.context.shape(member.target)?;
            self.context.enter_member(target, depth)?;
            let value = self.scalar(target, member.timestamp_format, Cow::Borrowed(text))?;
            fields.insert(Key::Field(member.field), value);
        }
        Ok(())
    }

    fn member(
        &self,
        member: &MemberIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
        fields: &mut BTreeMap<Key, Value>,
    ) -> Result<(), DecodeError> {
        let target = self.context.shape(member.target)?;
        self.context.enter_member(target, depth)?;
        let key = Key::Field(member.field);
        match (&target.kind, member.xml_flattened) {
            (ShapeKind::List(list), true) => {
                let item = self.element(&list.element, tag, self.context.deeper(depth)?)?;
                let slot = fields.entry(key).or_insert_with(|| Value::List(Vec::new()));
                if let Value::List(items) = slot {
                    items.push(item);
                }
            }
            (ShapeKind::Map(map), true) => {
                let slot = fields
                    .entry(key)
                    .or_insert_with(|| Value::Map(BTreeMap::new()));
                if let Value::Map(entries) = slot {
                    self.entry(map, tag, depth, entries)?;
                }
            }
            _ => {
                let value = self.value(target, member.timestamp_format, tag, depth)?;
                fields.insert(key, value);
            }
        }
        Ok(())
    }

    fn element(
        &self,
        element: &ElementIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let target = self.context.shape(element.target)?;
        self.context.enter(depth)?;
        self.value(target, element.timestamp_format, tag, depth)
    }

    fn value(
        &self,
        target: &ShapeIr,
        format: Option<TimestampFormat>,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        match &target.kind {
            ShapeKind::Structure => self.structure(target, tag, depth),
            ShapeKind::Union => self.union(target, tag, depth),
            ShapeKind::List(list) => self.list(list, tag, depth),
            ShapeKind::Map(map) => self.map(map, tag, depth),
            ShapeKind::Unit => Ok(Value::Null),
            ShapeKind::Document
            | ShapeKind::BigInteger
            | ShapeKind::BigDecimal
            | ShapeKind::Other => Err(DecodeError::unsupported(target)),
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
            | ShapeKind::IntEnum => self.scalar(target, format, try_data(tag).map_err(library)?),
        }
    }

    fn structure(
        &self,
        shape: &ShapeIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let child = self.context.deeper(depth)?;
        let mut fields = BTreeMap::new();
        self.members(shape, tag, (child, false), &mut fields)?;
        defaults::fill(self.context, shape, &mut fields, child)?;
        Ok(Value::Map(fields))
    }

    fn union(
        &self,
        shape: &ShapeIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let child = self.context.deeper(depth)?;
        let mut variant = Variant::Absent;
        while let Some(mut inner) = tag.next_tag() {
            let Some(member) = find(shape, inner.start_el(), false, self.lenient) else {
                variant.record_unknown(self.lenient);
                continue;
            };
            if self.lenient && matches!(variant, Variant::Known(_)) {
                return Err(DecodeError::malformed(MIXED_VARIANTS));
            }
            let mut fields = BTreeMap::new();
            if !self.context.excluded(member) {
                let target = self.context.shape(member.target)?;
                self.context.enter_member(target, child)?;
                let value = self.value(target, member.timestamp_format, &mut inner, child)?;
                fields.insert(Key::Field(member.field), value);
            }
            variant = Variant::Known(fields);
        }
        match variant {
            Variant::Known(fields) => Ok(Value::Map(fields)),
            Variant::Unknown => Err(DecodeError::UnknownUnion(shape.name.clone())),
            Variant::Absent if self.lenient => Err(DecodeError::malformed(ABSENT_VARIANT)),
            Variant::Absent => Err(custom("expected union, got nothing")),
        }
    }

    fn list(
        &self,
        list: &ListIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let child = self.context.deeper(depth)?;
        let name = list.element.xml_name_or("member");
        let mut items = Vec::new();
        while let Some(mut item) = tag.next_tag() {
            if self.lenient || item.start_el().matches(name) {
                items.push(self.element(&list.element, &mut item, child)?);
            }
        }
        Ok(Value::List(items))
    }

    fn map(
        &self,
        map: &MapIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let mut entries = BTreeMap::new();
        while let Some(mut entry) = tag.next_tag() {
            if self.lenient || entry.start_el().matches("entry") {
                self.entry(map, &mut entry, depth, &mut entries)?;
            }
        }
        Ok(Value::Map(entries))
    }

    fn entry(
        &self,
        map: &MapIr,
        tag: &mut ScopedDecoder<'_, '_>,
        depth: usize,
        entries: &mut BTreeMap<Key, Value>,
    ) -> Result<(), DecodeError> {
        let child = self.context.deeper(depth)?;
        let key_name = map.key.xml_name_or("key");
        let value_name = map.value.xml_name_or("value");
        let mut key = None;
        let mut value = None;
        while let Some(mut field) = tag.next_tag() {
            if field.start_el().matches(key_name) {
                key = Some(try_data(&mut field).map_err(library)?.into_owned());
                continue;
            }
            if field.start_el().matches(value_name) {
                value = Some(self.element(&map.value, &mut field, child)?);
            }
        }
        match (key, value) {
            (Some(present_key), Some(present_value)) => {
                entries.insert(Key::Name(present_key), present_value);
                Ok(())
            }
            _ if self.lenient => Ok(()),
            (None, _) => Err(custom("missing key map entry")),
            (_, None) => Err(custom("missing value map entry")),
        }
    }

    fn scalar(
        &self,
        target: &ShapeIr,
        format: Option<TimestampFormat>,
        text: Cow<'_, str>,
    ) -> Result<Value, DecodeError> {
        Ok(match &target.kind {
            ShapeKind::String | ShapeKind::Enum => Value::Text(text.into_owned()),
            ShapeKind::Boolean => Value::Bool(self.boolean(target, &text)?),
            ShapeKind::Byte => Value::Int(i64::from(self.number::<i8>(target, &text)?)),
            ShapeKind::Short => Value::Int(i64::from(self.number::<i16>(target, &text)?)),
            ShapeKind::Integer | ShapeKind::IntEnum => {
                Value::Int(i64::from(self.number::<i32>(target, &text)?))
            }
            ShapeKind::Long => Value::Int(self.number(target, &text)?),
            ShapeKind::Float => {
                let narrow = self.float::<f32>(target, &text)?;
                Value::Float(Float::new(single(f64::from(narrow))))
            }
            ShapeKind::Double => Value::Float(Float::new(self.float(target, &text)?)),
            ShapeKind::Blob => Value::Bytes(self.blob(&text)?),
            ShapeKind::Timestamp => self.timestamp(target, format, &text)?,
            ShapeKind::BigInteger
            | ShapeKind::BigDecimal
            | ShapeKind::Document
            | ShapeKind::Unit
            | ShapeKind::Structure
            | ShapeKind::Union
            | ShapeKind::List(_)
            | ShapeKind::Map(_)
            | ShapeKind::Other => return Err(DecodeError::unsupported(target)),
        })
    }

    fn boolean(&self, target: &ShapeIr, text: &str) -> Result<bool, DecodeError> {
        if !self.lenient {
            return bool::parse_smithy_primitive(text).map_err(|_| expected(target));
        }
        match text {
            "true" => Ok(true),
            "false" => Ok(false),
            other => Err(DecodeError::malformed(format!("invalid boolean: {other}"))),
        }
    }

    fn number<T>(&self, target: &ShapeIr, text: &str) -> Result<T, DecodeError>
    where
        T: Parse + FromStr,
        T::Err: Display,
    {
        if self.lenient {
            return text
                .parse()
                .map_err(|error: T::Err| DecodeError::malformed(error.to_string()));
        }
        T::parse_smithy_primitive(text).map_err(|_| expected(target))
    }

    fn float<T>(&self, target: &ShapeIr, text: &str) -> Result<T, DecodeError>
    where
        T: Parse + FromStr + Copy + Into<f64>,
        T::Err: Display,
    {
        if self.lenient && !matches!(text, "NaN" | "Infinity" | "-Infinity") {
            let parsed: T = text
                .parse()
                .map_err(|error: T::Err| DecodeError::malformed(error.to_string()))?;
            return if parsed.into().is_finite() {
                Ok(parsed)
            } else {
                Err(DecodeError::malformed(format!("invalid float: {text}")))
            };
        }
        T::parse_smithy_primitive(text).map_err(|_| expected(target))
    }

    fn blob(&self, text: &str) -> Result<Vec<u8>, DecodeError> {
        base64::decode(text).map_err(|error| {
            if self.lenient {
                DecodeError::malformed(error.to_string())
            } else {
                custom(format!("invalid base64: {error:?}"))
            }
        })
    }

    fn timestamp(
        &self,
        target: &ShapeIr,
        format: Option<TimestampFormat>,
        text: &str,
    ) -> Result<Value, DecodeError> {
        let inner_format = match format.or(target.timestamp_format) {
            Some(TimestampFormat::EpochSeconds) => Format::EpochSeconds,
            Some(TimestampFormat::HttpDate) => Format::HttpDate,
            Some(TimestampFormat::DateTime) | None => Format::DateTimeWithOffset,
        };
        let parsed = DateTime::from_str(text, inner_format).map_err(|error| {
            if self.lenient {
                DecodeError::malformed(error.to_string())
            } else {
                expected(target)
            }
        })?;
        Ok(Value::Time(Time::new(
            parsed.secs(),
            parsed.subsec_nanos(),
        )?))
    }
}

fn find<'s>(
    shape: &'s ShapeIr,
    element: &StartEl<'_>,
    document_only: bool,
    lenient: bool,
) -> Option<&'s MemberIr> {
    let local = element.local();
    let exact = indexed_find(shape, local, document_only, lenient);
    if exact.is_some() || lenient || element.prefix().is_empty() {
        return exact;
    }
    shape
        .members
        .iter()
        .find(|member| element_member(member, document_only) && element.matches(member.xml_name()))
}

fn indexed_find<'s>(
    shape: &'s ShapeIr,
    name: &str,
    document_only: bool,
    lenient: bool,
) -> Option<&'s MemberIr> {
    let eligible = |member: &&MemberIr| {
        (!document_only || member.binding == Binding::Document)
            && (lenient || !member.xml_attribute)
    };
    let order = shape.xml_order();
    if order.is_empty() {
        let start = shape
            .members
            .partition_point(|member| member.xml_name() < name);
        return shape
            .members
            .get(start..)?
            .iter()
            .take_while(|member| member.xml_name() == name)
            .find(eligible);
    }
    let start = order
        .partition_point(|position| shape.member(*position).map_or("", MemberIr::xml_name) < name);
    order
        .get(start..)?
        .iter()
        .filter_map(|position| shape.member(*position))
        .take_while(|member| member.xml_name() == name)
        .find(eligible)
}

fn element_member(member: &MemberIr, document_only: bool) -> bool {
    !member.xml_attribute && (!document_only || member.binding == Binding::Document)
}

fn unchecked_root(service: &ServiceIr, operation: &OperationIr) -> bool {
    service.name.as_ref() == UNCHECKED_ROOT_SERVICE
        && UNCHECKED_ROOT_OPERATIONS.contains(&operation.name.as_ref())
}

fn response_root(operation: &OperationIr, element: &StartEl<'_>) -> Result<(), DecodeError> {
    if wraps(element, operation, "Response") {
        return Ok(());
    }
    Err(custom(format!(
        "invalid root, expected {}Response got {element:?}",
        operation.name
    )))
}

fn wraps(element: &StartEl<'_>, operation: &OperationIr, suffix: &str) -> bool {
    element.local().strip_suffix(suffix) == Some(operation.name.as_ref())
}

fn expected(target: &ShapeIr) -> DecodeError {
    custom(format!(
        "expected ({}: `{}`)",
        target.kind.name(),
        target.name
    ))
}

fn custom(detail: impl Into<Cow<'static, str>>) -> DecodeError {
    library(XmlDecodeError::custom(detail))
}

fn library(error: XmlDecodeError) -> DecodeError {
    DecodeError::malformed(error.to_string())
}

fn foreign(service: &ServiceIr) -> DecodeError {
    DecodeError::malformed(format!(
        "service {} does not answer with an XML body",
        service.name
    ))
}

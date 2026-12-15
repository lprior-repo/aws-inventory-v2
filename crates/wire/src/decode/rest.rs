use std::collections::BTreeMap;

use aws_smithy_runtime_api::http::header_parse::{self, ParseError};
use aws_smithy_types::date_time::Format;
use aws_smithy_types::error::display::DisplayErrorContext;
use aws_smithy_types::primitive::Parse;
use aws_smithy_types::{DateTime, base64};
use http::HeaderMap;
use http::header::{AsHeaderName, HeaderValue};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Float, Key, RecordError, Time, Value};

use super::{DecodeContext, DecodeError, json, xml};
use crate::ir::{Binding, ListIr, MemberIr, OperationIr, ShapeIr, ShapeKind};
use crate::mirror::SerdeError;

const HEADER: &str = "header";
const PREFIX_HEADER: &str = "prefix header";

pub struct Response<'a> {
    pub status: u16,
    pub headers: &'a HeaderMap,
    pub body: &'a [u8],
}

enum Fault {
    Parse(ParseError),
    Serde(SerdeError),
    Decode(DecodeError),
}

impl From<ParseError> for Fault {
    fn from(error: ParseError) -> Self {
        Self::Parse(error)
    }
}

impl From<SerdeError> for Fault {
    fn from(error: SerdeError) -> Self {
        Self::Serde(error)
    }
}

impl From<DecodeError> for Fault {
    fn from(error: DecodeError) -> Self {
        Self::Decode(error)
    }
}

impl From<RecordError> for Fault {
    fn from(error: RecordError) -> Self {
        Self::Decode(DecodeError::Record(error))
    }
}

struct Bound<'a> {
    legacy: bool,
    member: &'a MemberIr,
    name: &'a str,
}

pub fn decode_root(
    context: &DecodeContext<'_>,
    operation: &OperationIr,
    response: &Response<'_>,
) -> Result<BTreeMap<Key, Value>, DecodeError> {
    let shape = context.shape(operation.output)?;
    let mut fields = BTreeMap::new();
    let mut owned = false;
    let mut document = false;
    for member in &shape.members {
        let value = match &member.binding {
            Binding::Header(name) => header(context, member, name.as_str(), response.headers)?,
            Binding::PrefixHeaders(prefix) => {
                Some(prefixed(context, member, prefix, response.headers)?)
            }
            Binding::ResponseCode => Some(Value::Int(i64::from(response.status))),
            Binding::Payload => {
                owned = true;
                payload(context, member, response.body)?
            }
            Binding::Document => {
                document = true;
                continue;
            }
            _ => continue,
        };
        if let Some(value) = value
            && !context.excluded(member)
        {
            fields.insert(Key::Field(member.field), value);
        }
    }
    if !owned && document {
        let mut body = match context.service.protocol {
            RuntimeProtocol::RestJson1 => json::decode_root(context, operation, response.body)?,
            RuntimeProtocol::RestXml => xml::decode_root(context, operation, response.body)?,
            _ => return Err(DecodeError::unsupported(shape)),
        };
        fields.append(&mut body);
    }
    Ok(fields)
}

fn values<K: AsHeaderName>(headers: &HeaderMap, name: K) -> impl Iterator<Item = &[u8]> {
    headers.get_all(name).iter().map(HeaderValue::as_bytes)
}

fn wrap(member: &MemberIr, kind: &str, name: &str, fault: Fault) -> DecodeError {
    let inner = match fault {
        Fault::Decode(error) => return error,
        Fault::Parse(error) => parse_failed(&error),
        Fault::Serde(error) => error,
    };
    let outer = SerdeError::invalid_input(format!(
        "failed to parse {} from {kind} `{name}`: {}",
        member.name,
        DisplayErrorContext(&inner)
    ));
    DecodeError::malformed(outer.to_string())
}

fn parse_failed(error: &ParseError) -> SerdeError {
    SerdeError::invalid_input(DisplayErrorContext(error).to_string())
}

fn held_no_value(expected: &str, name: &str) -> Fault {
    Fault::Serde(SerdeError::invalid_input(format!(
        "expected {expected} in header `{name}` but it held no value"
    )))
}

fn several(count: usize) -> Fault {
    Fault::Parse(ParseError::new(format!(
        "expected one item but found {count}"
    )))
}

fn whole(target: &ShapeIr) -> bool {
    matches!(target.kind, ShapeKind::String | ShapeKind::Enum) && target.media_type.is_none()
}

fn header(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    name: &str,
    headers: &HeaderMap,
) -> Result<Option<Value>, DecodeError> {
    let target = context.shape(member.target)?;
    let mut found = values(headers, name);
    let Some(first) = found.next() else {
        return Ok(None);
    };
    let bound = Bound {
        legacy: context.service.legacy,
        member,
        name,
    };
    if !bound.legacy && !whole(target) && first.is_empty() {
        if found.all(<[u8]>::is_empty) {
            return Ok(None);
        }
        return bound
            .value(context, target, values(headers, name))
            .map_err(|fault| wrap(member, HEADER, name, fault));
    }
    bound
        .value(context, target, std::iter::once(first).chain(found))
        .map_err(|fault| wrap(member, HEADER, name, fault))
}

fn prefixed(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    prefix: &str,
    headers: &HeaderMap,
) -> Result<Value, DecodeError> {
    let target = context.shape(member.target)?;
    if !matches!(target.kind, ShapeKind::Map(_)) {
        return Err(DecodeError::unsupported(target));
    }
    let names = headers.keys().map(http::HeaderName::as_str);
    let mut entries = BTreeMap::new();
    for (key, name) in header_parse::headers_for_prefix(names, prefix) {
        let text = header_parse::one_or_none_bytes::<String>(values(headers, name))
            .map_err(|error| wrap(member, PREFIX_HEADER, prefix, Fault::Parse(error)))?;
        if let Some(text) = text {
            entries.insert(Key::Name(key.to_owned()), Value::Text(text));
        }
    }
    Ok(Value::Map(entries))
}

fn media(token: &str) -> Result<String, Fault> {
    let bytes =
        base64::decode(token).map_err(|_| SerdeError::invalid_input("failed to decode base64"))?;
    Ok(String::from_utf8(bytes)
        .map_err(|_| SerdeError::invalid_input("base64 encoded data was not valid utf-8"))?)
}

fn blob(token: &str) -> Result<Value, Fault> {
    base64::decode(token)
        .map(Value::Bytes)
        .map_err(|_| Fault::Serde(SerdeError::invalid_input("failed to decode base64")))
}

fn time(value: DateTime) -> Result<Value, Fault> {
    Ok(Value::Time(Time::new(value.secs(), value.subsec_nanos())?))
}

fn primitive<T: Parse>(text: &str) -> Result<T, Fault> {
    T::parse_smithy_primitive(text).map_err(|error| {
        Fault::Serde(SerdeError::invalid_input(
            DisplayErrorContext(&error).to_string(),
        ))
    })
}

fn integer<T: Into<i64>>(value: T) -> Value {
    Value::Int(value.into())
}

fn float<T: Into<f64>>(value: T) -> Value {
    Value::Float(Float::new(value.into()))
}

fn token(target: &ShapeIr, text: &str) -> Result<Value, Fault> {
    Ok(match &target.kind {
        ShapeKind::String | ShapeKind::Enum if target.media_type.is_some() => {
            Value::Text(media(text)?)
        }
        ShapeKind::String | ShapeKind::Enum => Value::Text(text.to_owned()),
        ShapeKind::Boolean => Value::Bool(primitive(text)?),
        ShapeKind::Byte => integer(primitive::<i8>(text)?),
        ShapeKind::Short => integer(primitive::<i16>(text)?),
        ShapeKind::Integer | ShapeKind::IntEnum => integer(primitive::<i32>(text)?),
        ShapeKind::Long => integer(primitive::<i64>(text)?),
        ShapeKind::Float => float(primitive::<f32>(text)?),
        ShapeKind::Double => float(primitive::<f64>(text)?),
        ShapeKind::Blob => blob(text)?,
        _ => return Err(DecodeError::unsupported(target).into()),
    })
}

impl Bound<'_> {
    fn format(&self, target: &ShapeIr) -> Format {
        match self.member.timestamp_format.or(target.timestamp_format) {
            Some(TimestampFormat::EpochSeconds) => Format::EpochSeconds,
            Some(TimestampFormat::DateTime) if self.legacy => Format::DateTimeWithOffset,
            Some(TimestampFormat::DateTime) => Format::DateTime,
            Some(TimestampFormat::HttpDate) | None => Format::HttpDate,
        }
    }

    fn number<'a, T: Parse>(
        &self,
        expected: &str,
        found: impl Iterator<Item = &'a [u8]>,
    ) -> Result<Option<T>, Fault> {
        if self.legacy {
            let mut parsed = header_parse::read_many_primitive_bytes::<T>(found)?;
            if parsed.len() > 1 {
                return Err(several(parsed.len()));
            }
            return Ok(parsed.pop());
        }
        header_parse::one_primitive_or_none_bytes::<T>(found)?
            .map(Some)
            .ok_or_else(|| held_no_value(expected, self.name))
    }

    fn text<'a>(
        &self,
        target: &ShapeIr,
        found: impl Iterator<Item = &'a [u8]>,
    ) -> Result<Option<Value>, Fault> {
        if self.legacy || whole(target) {
            let text = header_parse::one_or_none_bytes::<String>(found)?;
            return match text {
                Some(text) if target.media_type.is_some() => Ok(Some(Value::Text(media(&text)?))),
                other => Ok(other.map(Value::Text)),
            };
        }
        let text = header_parse::one_from_str_or_none_bytes::<String>(found)?
            .ok_or_else(|| held_no_value("a string", self.name))?;
        Ok(Some(Value::Text(media(&text)?)))
    }

    fn bytes<'a>(&self, found: impl Iterator<Item = &'a [u8]>) -> Result<Option<Value>, Fault> {
        let text = if self.legacy {
            header_parse::one_or_none_bytes::<String>(found)?
        } else {
            Some(
                header_parse::one_from_str_or_none_bytes::<String>(found)?
                    .ok_or_else(|| held_no_value("a blob", self.name))?,
            )
        };
        text.as_deref().map(blob).transpose()
    }

    fn timestamp<'a>(
        &self,
        target: &ShapeIr,
        found: impl Iterator<Item = &'a [u8]>,
    ) -> Result<Option<Value>, Fault> {
        let format = self.format(target);
        let parsed = if self.legacy {
            let mut dates = header_parse::many_dates_bytes(found, format)?;
            if dates.len() > 1 {
                return Err(several(dates.len()));
            }
            dates.pop()
        } else {
            Some(
                header_parse::one_date_or_none_bytes(found, format)?
                    .ok_or_else(|| held_no_value("a timestamp", self.name))?,
            )
        };
        parsed.map(time).transpose()
    }

    fn list<'a>(
        &self,
        context: &DecodeContext<'_>,
        target: &ShapeIr,
        list: &ListIr,
        found: impl Iterator<Item = &'a [u8]>,
    ) -> Result<Option<Value>, Fault> {
        let element = context.shape(list.element.target)?;
        let items = match &element.kind {
            ShapeKind::Timestamp => header_parse::many_dates_bytes(found, self.format(target))?
                .into_iter()
                .map(time)
                .collect::<Result<Vec<_>, Fault>>()?,
            ShapeKind::Integer | ShapeKind::IntEnum => {
                header_parse::read_many_primitive_bytes::<i32>(found)?
                    .into_iter()
                    .map(integer)
                    .collect()
            }
            ShapeKind::Long => header_parse::read_many_primitive_bytes::<i64>(found)?
                .into_iter()
                .map(integer)
                .collect(),
            _ => header_parse::read_many_from_str_bytes::<String>(found)?
                .iter()
                .map(|text| token(element, text))
                .collect::<Result<Vec<_>, Fault>>()?,
        };
        if self.legacy && items.is_empty() {
            return Ok(None);
        }
        Ok(Some(Value::List(items)))
    }

    fn value<'a>(
        &self,
        context: &DecodeContext<'_>,
        target: &ShapeIr,
        found: impl Iterator<Item = &'a [u8]>,
    ) -> Result<Option<Value>, Fault> {
        Ok(match &target.kind {
            ShapeKind::String | ShapeKind::Enum => self.text(target, found)?,
            ShapeKind::Boolean => self.number("a boolean", found)?.map(Value::Bool),
            ShapeKind::Byte => self.number::<i8>("a byte", found)?.map(integer),
            ShapeKind::Short => self.number::<i16>("a short", found)?.map(integer),
            ShapeKind::Integer | ShapeKind::IntEnum => {
                self.number::<i32>("an integer", found)?.map(integer)
            }
            ShapeKind::Long => self.number::<i64>("a long", found)?.map(integer),
            ShapeKind::Float => self.number::<f32>("a float", found)?.map(float),
            ShapeKind::Double => self.number::<f64>("a double", found)?.map(float),
            ShapeKind::Blob => self.bytes(found)?,
            ShapeKind::Timestamp => self.timestamp(target, found)?,
            ShapeKind::List(list) => self.list(context, target, list, found)?,
            _ => return Err(DecodeError::unsupported(target).into()),
        })
    }
}

fn payload(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    body: &[u8],
) -> Result<Option<Value>, DecodeError> {
    if context.excluded(member) {
        return Ok(None);
    }
    let target = context.shape(member.target)?;
    if member.streaming || target.streaming {
        return Err(DecodeError::unsupported(target));
    }
    if body.is_empty() {
        return Ok(None);
    }
    let legacy = context.service.legacy;
    match &target.kind {
        ShapeKind::Blob => Ok(Some(Value::Bytes(body.to_vec()))),
        ShapeKind::String | ShapeKind::Enum if legacy => std::str::from_utf8(body)
            .map(|text| Some(Value::Text(text.to_owned())))
            .map_err(|error| DecodeError::malformed(error.to_string())),
        ShapeKind::String => Ok(Some(Value::Text(
            String::from_utf8_lossy(body).into_owned(),
        ))),
        _ => match context.service.protocol {
            RuntimeProtocol::RestJson1 => json::decode_payload(context, member, body),
            RuntimeProtocol::RestXml => xml::decode_payload(context, member, body),
            _ => Err(DecodeError::unsupported(target)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Response, decode_root};
    use crate::decode::{DecodeContext, DecodeError};
    use crate::ir::{Binding, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern};
    use http::{HeaderMap, HeaderValue, Method};
    use inventory_core::catalog::runtime::RuntimeProtocol;
    use inventory_core::record::{FieldId, Key, Value};

    fn service() -> Result<ServiceIr, Box<dyn std::error::Error>> {
        let member = crate::ir::MemberIr {
            field: FieldId::new(1)?,
            target: ShapeId::new(1),
            name: "count".into(),
            json_name: None,
            xml_name: None,
            query_name: None,
            binding: Binding::Header(http::HeaderName::from_static("x-count")),
            xml_namespace: None,
            default: None,
            timestamp_format: None,
            xml_flattened: false,
            xml_attribute: false,
            host_label: false,
            streaming: false,
            required: false,
            client_optional: false,
            idempotency_token: false,
            always_emitted: false,
        };
        let root = ShapeIr {
            name: "Output".into(),
            kind: ShapeKind::Structure,
            xml_name: None,
            xml_namespace: None,
            timestamp_format: None,
            media_type: None,
            streaming: false,
            members: vec![member].into_boxed_slice(),
            error: None,
            always_emitted: Box::default(),
            by_name: Box::default(),
            by_json_name: Box::default(),
            by_xml_name: Box::default(),
        };
        let integer = ShapeIr {
            name: "Count".into(),
            kind: ShapeKind::Integer,
            xml_name: None,
            xml_namespace: None,
            timestamp_format: None,
            media_type: None,
            streaming: false,
            members: Box::default(),
            error: None,
            always_emitted: Box::default(),
            by_name: Box::default(),
            by_json_name: Box::default(),
            by_xml_name: Box::default(),
        };
        let operation = OperationIr {
            name: "Get".into(),
            input: ShapeId::new(0),
            output: ShapeId::new(0),
            method: Method::GET,
            uri: UriPattern::default(),
            success_code: 200,
            host_prefix: Box::default(),
            checksum_required: false,
            s3_unwrapped_xml_output: false,
            request_compression_gzip: false,
            errors: Box::default(),
        };
        Ok(ServiceIr {
            name: "test".into(),
            protocol: RuntimeProtocol::RestJson1,
            version: "1".into(),
            target_prefix: "test".into(),
            sdk_id: None,
            legacy: false,
            signing_name: None,
            endpoint_prefix: None,
            xml_namespace: None,
            aws_query_compatible: false,
            no_error_wrapping: false,
            operations: vec![operation].into_boxed_slice(),
            shapes: vec![root, integer].into_boxed_slice(),
        })
    }

    fn decode(
        headers: &HeaderMap,
    ) -> Result<std::collections::BTreeMap<Key, Value>, DecodeError> {
        let service = service().map_err(|_| DecodeError::malformed("test service setup failed"))?;
        let context = DecodeContext::new(&service, Default::default());
        let operation = service
            .operation("Get")
            .ok_or_else(|| DecodeError::malformed("test operation absent"))?;
        decode_root(
            &context,
            operation,
            &Response {
                status: 200,
                headers,
                body: b"",
            },
        )
    }

    fn add_header(headers: &mut HeaderMap, value: &'static str) {
        match headers.append("x-count", HeaderValue::from_static(value)) {
            None => {}
            Some(_) => {}
        }
    }

    #[test]
    fn empty_then_nonempty_header_decodes_the_nonempty_value(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut headers = HeaderMap::new();
        add_header(&mut headers, "");
        add_header(&mut headers, "7");
        let decoded = decode(&headers).map_err(|error| error.to_string())?;
        let field = FieldId::new(1)?;
        assert_eq!(decoded.get(&Key::Field(field)), Some(&Value::Int(7)));
        Ok(())
    }

    #[test]
    fn entirely_empty_header_values_remain_absent() {
        let mut headers = HeaderMap::new();
        add_header(&mut headers, "");
        add_header(&mut headers, "");
        let decoded = decode(&headers);
        assert!(matches!(decoded, Ok(fields) if fields.is_empty()));
    }

    #[test]
    fn multiple_header_items_remain_malformed() {
        let mut headers = HeaderMap::new();
        add_header(&mut headers, "7");
        add_header(&mut headers, "8");
        let decoded = decode(&headers);
        assert!(matches!(decoded, Err(DecodeError::Malformed(detail)) if detail.contains("expected one item but found 2")));
    }
}
}

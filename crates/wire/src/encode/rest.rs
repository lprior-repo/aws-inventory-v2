#[cfg(test)]
mod tests;

use std::borrow::Cow;

use aws_smithy_runtime_api::http::header_parse::quote_header_value;
use aws_smithy_types::date_time::Format;
use aws_smithy_types::primitive::Encoder;
use http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use http::{HeaderMap, HeaderName, HeaderValue};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::Value;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use super::{EncodeError, smithy_format};
use crate::ir::{
    Binding, MemberIr, OperationIr, QueryLiteral, ServiceIr, ShapeId, ShapeIr, ShapeKind,
    UriSegment,
};
use crate::mirror::{BuildError, SerdeError, snake_case};

const STRICT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
const GREEDY: &AsciiSet = &STRICT.remove(b'/');

const S3: &str = "S3";
const BUCKET: &str = "Bucket";
const OCTET_STREAM: &str = "application/octet-stream";
const TEXT_PLAIN: &str = "text/plain";

struct Query<'a> {
    target: &'a mut String,
    separator: char,
}

impl Query<'_> {
    fn key(&mut self, key: &str, encode: bool) {
        self.target.push(self.separator);
        self.separator = '&';
        if encode {
            self.target.extend(utf8_percent_encode(key, STRICT));
        } else {
            self.target.push_str(key);
        }
    }

    fn pair(&mut self, key: &str, value: &str) {
        self.key(key, true);
        self.target.push('=');
        self.target.extend(utf8_percent_encode(value, STRICT));
    }
}

type Members<'a> = [(&'a MemberIr, &'a Value)];

#[derive(Debug, Default)]
pub struct RestParts {
    pub target: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub bucket: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Label,
    Query,
    Header,
}

struct Dialect<'a> {
    service: &'a ServiceIr,
    schema: bool,
}

#[must_use]
pub fn strict(text: &str) -> String {
    utf8_percent_encode(text, STRICT).to_string()
}

pub fn encode(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
) -> Result<RestParts, EncodeError> {
    let dialect = Dialect {
        service,
        schema: !service.legacy,
    };
    let shape = service.shape(operation.input)?;
    let mut parts = RestParts::default();
    dialect.path(operation, shape, members, &mut parts)?;
    dialect.query(&operation.uri.query, shape, members, &mut parts.target)?;
    for (member, value) in members {
        dialect.header(member, value, &mut parts.headers)?;
    }
    dialect.body(operation, shape, members, &mut parts)?;
    Ok(parts)
}

pub fn append_query(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    target: &mut String,
) -> Result<(), EncodeError> {
    let dialect = Dialect {
        service,
        schema: !service.legacy,
    };
    let shape = service.shape(operation.input)?;
    dialect.query(&[], shape, members, target)
}

fn value_of<'v>(members: &[(&MemberIr, &'v Value)], wanted: &MemberIr) -> Option<&'v Value> {
    members
        .iter()
        .find(|(member, _)| member.field == wanted.field)
        .map(|(_, value)| *value)
}

fn unsupported(target: &ShapeIr) -> EncodeError {
    EncodeError::invalid(format!(
        "unsupported HTTP binding for input shape {}",
        target.name
    ))
}

fn missing(member: &MemberIr) -> EncodeError {
    EncodeError::Build(BuildError::missing_field(snake_case(&member.name)))
}

fn textual(kind: &ShapeKind) -> bool {
    matches!(kind, ShapeKind::String | ShapeKind::Enum)
}

fn remove_trailing_slash(target: &mut String) {
    if target.ends_with('/') {
        target.pop();
    }
}

impl Dialect<'_> {
    fn shape(&self, id: ShapeId) -> Result<&ShapeIr, EncodeError> {
        Ok(self.service.shape(id)?)
    }

    fn path(
        &self,
        operation: &OperationIr,
        shape: &ShapeIr,
        members: &Members<'_>,
        parts: &mut RestParts,
    ) -> Result<(), EncodeError> {
        let strip_bucket = self.service.sdk_id.as_deref() == Some(S3);
        for segment in &operation.uri.segments {
            let (position, greedy) = match segment {
                UriSegment::Literal(text) => {
                    parts.target.push_str(text);
                    continue;
                }
                UriSegment::Label { member, greedy } => (*member, *greedy),
            };
            let member = shape
                .member(position)
                .ok_or_else(|| EncodeError::shape(shape))?;
            let value = value_of(members, member).ok_or_else(|| EncodeError::missing(member))?;
            let text = self.scalar(member.timestamp_format, member.target, value, Slot::Label)?;
            if text.is_empty() {
                return Err(missing(member));
            }
            if strip_bucket && member.name.as_ref() == BUCKET {
                remove_trailing_slash(&mut parts.target);
                parts.bucket = Some(text.into_owned());
                continue;
            }
            let set = if greedy { GREEDY } else { STRICT };
            parts.target.extend(utf8_percent_encode(&text, set));
        }
        if !parts.target.starts_with('/') {
            parts.target.insert(0, '/');
        }
        Ok(())
    }

    fn query(
        &self,
        literals: &[QueryLiteral],
        shape: &ShapeIr,
        members: &Members<'_>,
        target: &mut String,
    ) -> Result<(), EncodeError> {
        if literals.is_empty() && members.is_empty() {
            return Ok(());
        }
        let mut query = Query {
            separator: if target.contains('?') { '&' } else { '?' },
            target,
        };
        for literal in literals {
            query.key(&literal.key, false);
            if let Some(value) = &literal.value {
                query.target.push('=');
                query.target.push_str(value);
            }
        }
        for (member, value) in members {
            match &member.binding {
                Binding::Query(name) => self.query_member(member, name, value, &mut query)?,
                Binding::QueryParams => self.query_params(shape, member, value, &mut query)?,
                Binding::Document
                | Binding::Label
                | Binding::Header(_)
                | Binding::PrefixHeaders(_)
                | Binding::Payload
                | Binding::ResponseCode => {}
            }
        }
        Ok(())
    }

    fn query_member(
        &self,
        member: &MemberIr,
        name: &str,
        value: &Value,
        query: &mut Query<'_>,
    ) -> Result<(), EncodeError> {
        let target = self.shape(member.target)?;
        let ShapeKind::List(list) = &target.kind else {
            let text = self.scalar(member.timestamp_format, member.target, value, Slot::Query)?;
            if member.required && textual(&target.kind) && text.is_empty() {
                return Err(missing(member));
            }
            query.pair(name, &text);
            return Ok(());
        };
        for item in super::list(target, value)? {
            let text = self.scalar(
                list.element.timestamp_format,
                list.element.target,
                item,
                Slot::Query,
            )?;
            query.pair(name, &text);
        }
        Ok(())
    }

    fn query_params(
        &self,
        shape: &ShapeIr,
        member: &MemberIr,
        value: &Value,
        query: &mut Query<'_>,
    ) -> Result<(), EncodeError> {
        let target = self.shape(member.target)?;
        let ShapeKind::Map(map) = &target.kind else {
            return Err(unsupported(target));
        };
        let element = self.shape(map.value.target)?;
        let explicit = |key: &str| {
            shape
                .members
                .iter()
                .any(|other| matches!(&other.binding, Binding::Query(name) if name.as_ref() == key))
        };
        for (key, item) in super::map(target, value)? {
            if explicit(key) {
                continue;
            }
            let ShapeKind::List(list) = &element.kind else {
                query.pair(key, super::text(element, item)?);
                continue;
            };
            let inner = self.shape(list.element.target)?;
            for entry in super::list(element, item)? {
                query.pair(key, super::text(inner, entry)?);
            }
        }
        Ok(())
    }

    fn scalar<'v>(
        &self,
        format: Option<TimestampFormat>,
        target: ShapeId,
        value: &'v Value,
        slot: Slot,
    ) -> Result<Cow<'v, str>, EncodeError> {
        let resolved_target = self.shape(target)?;
        Ok(match &resolved_target.kind {
            ShapeKind::String | ShapeKind::Enum => {
                let text = super::text(resolved_target, value)?;
                if slot == Slot::Header && resolved_target.media_type.is_some() {
                    Cow::Owned(aws_smithy_types::base64::encode(text))
                } else {
                    Cow::Borrowed(text)
                }
            }
            ShapeKind::Boolean => Cow::Borrowed(if super::boolean(resolved_target, value)? {
                "true"
            } else {
                "false"
            }),
            ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::IntEnum => Cow::Owned(super::integer(resolved_target, value)?.to_string()),
            ShapeKind::Float => Cow::Owned(self.float32(super::float32(resolved_target, value)?)),
            ShapeKind::Double => Cow::Owned(self.float64(super::float64(resolved_target, value)?)),
            ShapeKind::Timestamp => {
                let fallback = match slot {
                    Slot::Header => Format::HttpDate,
                    Slot::Label | Slot::Query => Format::DateTime,
                };
                let inner_format = format
                    .or(resolved_target.timestamp_format)
                    .map_or(fallback, smithy_format);
                super::timestamp(resolved_target, value)?
                    .fmt(inner_format)
                    .map_err(|error| EncodeError::invalid(error.to_string()))?
                    .into()
            }
            ShapeKind::Blob if slot == Slot::Header => Cow::Owned(
                aws_smithy_types::base64::encode(super::blob(resolved_target, value)?),
            ),
            ShapeKind::Blob
            | ShapeKind::BigInteger
            | ShapeKind::BigDecimal
            | ShapeKind::Document
            | ShapeKind::Unit
            | ShapeKind::Structure
            | ShapeKind::Union
            | ShapeKind::List(_)
            | ShapeKind::Map(_)
            | ShapeKind::Other => return Err(unsupported(resolved_target)),
        })
    }

    fn float32(&self, value: f32) -> String {
        if self.schema && value.is_finite() {
            value.to_string()
        } else {
            Encoder::from(value).encode().to_owned()
        }
    }

    fn float64(&self, value: f64) -> String {
        if self.schema && value.is_finite() {
            value.to_string()
        } else {
            Encoder::from(value).encode().to_owned()
        }
    }

    fn header(
        &self,
        member: &MemberIr,
        value: &Value,
        headers: &mut HeaderMap,
    ) -> Result<(), EncodeError> {
        match &member.binding {
            Binding::Header(name) => self.header_member(member, name, value, headers),
            Binding::PrefixHeaders(prefix) => self.prefix_headers(member, prefix, value, headers),
            Binding::Document
            | Binding::Label
            | Binding::Query(_)
            | Binding::QueryParams
            | Binding::Payload
            | Binding::ResponseCode => Ok(()),
        }
    }

    fn value_error(&self, member: &MemberIr, place: &str, text: &str) -> EncodeError {
        if self.schema {
            EncodeError::Serde(SerdeError::invalid_input(format!(
                "cannot serialize {} to {place}: invalid header value",
                member.name
            )))
        } else {
            EncodeError::Build(BuildError::invalid_field(
                snake_case(&member.name),
                format!("`{text}` cannot be used as a header value: failed to parse header value"),
            ))
        }
    }

    fn put(
        &self,
        (member, place): (&MemberIr, &str),
        name: HeaderName,
        text: &str,
        headers: &mut HeaderMap,
    ) -> Result<(), EncodeError> {
        let parsed =
            HeaderValue::from_str(text).map_err(|_| self.value_error(member, place, text))?;
        if self.schema {
            headers.insert(name, parsed);
        } else {
            headers.append(name, parsed);
        }
        Ok(())
    }

    fn header_member(
        &self,
        member: &MemberIr,
        name: &HeaderName,
        value: &Value,
        headers: &mut HeaderMap,
    ) -> Result<(), EncodeError> {
        let place = format!("header `{name}`");
        let target = self.shape(member.target)?;
        let ShapeKind::List(list) = &target.kind else {
            let text = self.scalar(member.timestamp_format, member.target, value, Slot::Header)?;
            return self.put((member, &place), name.clone(), &text, headers);
        };
        let element = self.shape(list.element.target)?;
        let quoted = !matches!(element.kind, ShapeKind::Timestamp);
        let texts = super::list(target, value)?
            .iter()
            .map(|item| {
                let text = self.scalar(
                    list.element.timestamp_format,
                    list.element.target,
                    item,
                    Slot::Header,
                )?;
                Ok(if quoted {
                    quote_header_value(text)
                } else {
                    text
                })
            })
            .collect::<Result<Vec<_>, EncodeError>>()?;
        if self.schema || texts.is_empty() {
            return self.put((member, &place), name.clone(), &texts.join(", "), headers);
        }
        texts
            .iter()
            .try_for_each(|text| self.put((member, &place), name.clone(), text, headers))
    }

    fn name_error(&self, member: &MemberIr, place: &str, key: &str) -> EncodeError {
        if self.schema {
            EncodeError::Serde(SerdeError::invalid_input(format!(
                "cannot serialize {} to {place}: invalid header name",
                member.name
            )))
        } else {
            EncodeError::Build(BuildError::invalid_field(
                snake_case(&member.name),
                format!("`{key}` cannot be used as a header name: invalid HTTP header name"),
            ))
        }
    }

    fn prefix_headers(
        &self,
        member: &MemberIr,
        prefix: &str,
        value: &Value,
        headers: &mut HeaderMap,
    ) -> Result<(), EncodeError> {
        let place = format!("headers with prefix `{prefix}`");
        let target = self.shape(member.target)?;
        let ShapeKind::Map(map) = &target.kind else {
            return Err(unsupported(target));
        };
        let element = self.shape(map.value.target)?;
        for (key, item) in super::map(target, value)? {
            let name = HeaderName::try_from(format!("{prefix}{key}"))
                .map_err(|_| self.name_error(member, &place, key))?;
            self.put((member, &place), name, super::text(element, item)?, headers)?;
        }
        Ok(())
    }

    fn structured(&self) -> &'static str {
        if self.service.protocol == RuntimeProtocol::RestXml {
            "application/xml"
        } else {
            "application/json"
        }
    }

    fn body(
        &self,
        operation: &OperationIr,
        shape: &ShapeIr,
        members: &Members<'_>,
        parts: &mut RestParts,
    ) -> Result<(), EncodeError> {
        let payload = shape
            .members
            .iter()
            .find(|member| member.binding == Binding::Payload);
        let modeled = shape
            .members
            .iter()
            .any(|member| member.binding == Binding::Document);
        let (content_type, always_length) = match payload {
            Some(member) => self.payload(member, value_of(members, member), &mut parts.body)?,
            None if modeled => {
                if members
                    .iter()
                    .all(|(member, _)| member.binding == Binding::Document)
                {
                    self.document(operation, members, &mut parts.body)?;
                } else {
                    let document: Vec<_> = members
                        .iter()
                        .filter(|(member, _)| member.binding == Binding::Document)
                        .copied()
                        .collect();
                    self.document(operation, &document, &mut parts.body)?;
                }
                (Some(self.structured()), true)
            }
            None => (None, false),
        };
        if let Some(present_content_type) = content_type
            && !parts.headers.contains_key(CONTENT_TYPE)
        {
            parts
                .headers
                .insert(CONTENT_TYPE, HeaderValue::from_static(present_content_type));
        }
        if (always_length || !parts.body.is_empty()) && !parts.headers.contains_key(CONTENT_LENGTH)
        {
            parts
                .headers
                .insert(CONTENT_LENGTH, HeaderValue::from(parts.body.len()));
        }
        Ok(())
    }

    fn document(
        &self,
        operation: &OperationIr,
        members: &Members<'_>,
        body: &mut Vec<u8>,
    ) -> Result<(), EncodeError> {
        if self.service.protocol == RuntimeProtocol::RestXml {
            super::xml::encode_root(self.service, operation, members, body)
        } else {
            super::json::encode_root(self.service, operation, members, body)
        }
    }

    fn payload(
        &self,
        member: &MemberIr,
        value: Option<&Value>,
        body: &mut Vec<u8>,
    ) -> Result<(Option<&'static str>, bool), EncodeError> {
        let target = self.shape(member.target)?;
        if matches!(target.kind, ShapeKind::Blob) {
            if let Some(present_value) = value {
                body.extend_from_slice(super::blob(target, present_value)?);
            }
            let sent = !self.schema || value.is_some();
            return Ok((sent.then_some(OCTET_STREAM), sent));
        }
        if textual(&target.kind) {
            if let Some(present_value) = value {
                body.extend_from_slice(super::text(target, present_value)?.as_bytes());
            }
            return Ok(((!self.schema).then_some(TEXT_PLAIN), !self.schema));
        }
        let json = self.service.protocol != RuntimeProtocol::RestXml;
        match value {
            Some(present_value) if json => {
                super::json::encode_payload(self.service, member, present_value, body)?;
            }
            Some(present_value) => {
                super::xml::encode_payload(self.service, member, present_value, body)?
            }
            None if json && !self.schema && matches!(target.kind, ShapeKind::Structure) => {
                body.extend_from_slice(b"{}");
            }
            None => {}
        }
        Ok((Some(self.structured()), true))
    }
}

use std::borrow::Cow;
use std::collections::BTreeMap;

use aws_smithy_json::deserialize::error::DeserializeError;
use aws_smithy_json::deserialize::{EscapedStr, JsonTokenIterator, Token, json_token_iter};
use aws_smithy_types::date_time::Format;
use aws_smithy_types::{DateTime, Number, base64};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Float, Key, Time, Value};

use super::{DecodeContext, DecodeError, defaults, single};
use crate::ir::{Binding, ListIr, MapIr, MemberIr, OperationIr, ShapeIr, ShapeKind};

#[cfg(test)]
mod tests;

const MAX_NESTING: usize = 128;
const NESTING: &str = "maximum nesting depth exceeded";
const MIXED: &str = "encountered mixed variants in union";
const NO_VARIANT: &str = "expected a union variant";
const TRAILING: &str = "unexpected trailing characters after the JSON value";
const TYPE_KEY: &str = "__type";

pub fn decode_root(
    context: &DecodeContext<'_>,
    operation: &OperationIr,
    body: &[u8],
) -> Result<BTreeMap<Key, Value>, DecodeError> {
    let shape = context.shape(operation.output)?;
    if matches!(shape.kind, ShapeKind::Unit) || blank(body) {
        return Ok(BTreeMap::new());
    }
    let mut decoder = Decoder::new(context, body, 1);
    let first = decoder.next()?;
    let fields = decoder.members(shape, &first, 0, true)?;
    decoder.finish()?;
    Ok(fields)
}

pub fn decode_payload(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    body: &[u8],
) -> Result<Option<Value>, DecodeError> {
    if blank(body) {
        return Ok(None);
    }
    let target = context.shape(member.target)?;
    context.enter_member(target, 0)?;
    let mut decoder = Decoder::new(context, body, 0);
    let first = decoder.next()?;
    let format = member.timestamp_format.or(target.timestamp_format);
    let value = decoder.value(target, format, &first, 0)?;
    decoder.finish()?;
    Ok(Some(value))
}

fn blank(body: &[u8]) -> bool {
    body.iter()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
}

enum Variant {
    Absent,
    Unknown,
    Known(BTreeMap<Key, Value>),
}

struct Decoder<'a, 'b> {
    context: DecodeContext<'a>,
    tokens: JsonTokenIterator<'b>,
    json_names: bool,
    base: usize,
}

impl<'a, 'b> Decoder<'a, 'b> {
    fn new(context: &DecodeContext<'a>, body: &'b [u8], base: usize) -> Self {
        Self {
            context: *context,
            tokens: json_token_iter(body),
            json_names: matches!(context.service.protocol, RuntimeProtocol::RestJson1),
            base,
        }
    }

    fn next(&mut self) -> Result<Token<'b>, DecodeError> {
        match self.tokens.next() {
            Some(Ok(token)) => Ok(token),
            Some(Err(error)) => Err(syntax(&error)),
            None => Err(invalid("unexpected end of input")),
        }
    }

    fn finish(&mut self) -> Result<(), DecodeError> {
        match self.tokens.next() {
            None => Ok(()),
            Some(Err(error)) => Err(syntax(&error)),
            Some(Ok(_)) => Err(invalid(TRAILING)),
        }
    }

    fn key(&mut self) -> Result<Option<EscapedStr<'b>>, DecodeError> {
        match self.next()? {
            Token::EndObject { .. } => Ok(None),
            Token::ObjectKey { key, .. } => Ok(Some(key)),
            _ => Err(invalid("expected object key")),
        }
    }

    fn find(&self, shape: &'a ShapeIr, name: &str) -> Option<&'a MemberIr> {
        let found = if self.json_names {
            shape.member_by_json_name(name)
        } else {
            shape.member_by_name(name)
        };
        found.map(|(_, member)| member)
    }

    fn value(
        &mut self,
        target: &'a ShapeIr,
        format: Option<TimestampFormat>,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        match &target.kind {
            ShapeKind::String | ShapeKind::Enum => text(token).map(Value::Text),
            ShapeKind::Boolean => boolean(token).map(Value::Bool),
            ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::IntEnum => integer(&target.kind, token).map(Value::Int),
            ShapeKind::Float => float(token).map(|value| Value::Float(Float::new(single(value)))),
            ShapeKind::Double => float(token).map(|value| Value::Float(Float::new(value))),
            ShapeKind::Blob => blob(token).map(Value::Bytes),
            ShapeKind::Timestamp => timestamp(format, token),
            ShapeKind::Document => self.document(token, depth),
            ShapeKind::Unit => self.skip(token, depth).map(|()| Value::Null),
            ShapeKind::Structure => self.structure(target, token, depth),
            ShapeKind::Union => self.union(target, token, depth),
            ShapeKind::List(list) => self.list(list, token, depth),
            ShapeKind::Map(map) => self.map(map, token, depth),
            ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
                Err(DecodeError::unsupported(target))
            }
        }
    }

    fn member_value(
        &mut self,
        member: &'a MemberIr,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let target = self.context.shape(member.target)?;
        self.context.enter_member(target, depth)?;
        let format = member.timestamp_format.or(target.timestamp_format);
        self.value(target, format, token, depth)
    }

    fn structure(
        &mut self,
        shape: &'a ShapeIr,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        let inner = self.context.deeper(depth)?;
        let mut fields = self.members(shape, token, inner, false)?;
        defaults::fill(&self.context, shape, &mut fields, inner)?;
        Ok(Value::Map(fields))
    }

    fn members(
        &mut self,
        shape: &'a ShapeIr,
        token: &Token<'b>,
        depth: usize,
        root: bool,
    ) -> Result<BTreeMap<Key, Value>, DecodeError> {
        if !matches!(token, Token::StartObject { .. }) {
            return Err(mismatch("expected object"));
        }
        let body_only = root && self.json_names;
        let mut fields = BTreeMap::new();
        while let Some(key) = self.key()? {
            let token = self.next()?;
            let name = unescape(key)?;
            let member = self
                .find(shape, &name)
                .filter(|member| !body_only || member.binding == Binding::Document)
                .filter(|member| !self.context.excluded(member));
            match member {
                Some(member) if !matches!(token, Token::ValueNull { .. }) => {
                    let value = self.member_value(member, &token, depth)?;
                    fields.insert(Key::Field(member.field), value);
                }
                _ => self.skip(&token, depth)?,
            }
        }
        Ok(fields)
    }

    fn union(
        &mut self,
        shape: &'a ShapeIr,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        if !matches!(token, Token::StartObject { .. }) {
            return Err(mismatch("expected object"));
        }
        let inner = self.context.deeper(depth)?;
        let mut variant = Variant::Absent;
        while let Some(key) = self.key()? {
            let token = self.next()?;
            let name = unescape(key)?;
            let member = self.find(shape, &name);
            if matches!(token, Token::ValueNull { .. }) && !self.document_member(member)? {
                continue;
            }
            if member.is_none() && name == TYPE_KEY {
                self.skip(&token, inner)?;
                continue;
            }
            if !matches!(variant, Variant::Absent) {
                return Err(invalid(MIXED));
            }
            variant = self.variant(member, &token, inner)?;
        }
        match variant {
            Variant::Absent => Err(DecodeError::malformed(NO_VARIANT)),
            Variant::Unknown => Err(DecodeError::UnknownUnion(shape.name.clone())),
            Variant::Known(fields) => Ok(Value::Map(fields)),
        }
    }

    fn document_member(&self, member: Option<&'a MemberIr>) -> Result<bool, DecodeError> {
        match member {
            Some(member) => {
                let target = self.context.shape(member.target)?;
                Ok(matches!(target.kind, ShapeKind::Document))
            }
            None => Ok(false),
        }
    }

    fn variant(
        &mut self,
        member: Option<&'a MemberIr>,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Variant, DecodeError> {
        let Some(member) = member else {
            self.skip(token, depth)?;
            return Ok(Variant::Unknown);
        };
        if self.context.excluded(member) {
            self.skip(token, depth)?;
            return Ok(Variant::Known(BTreeMap::new()));
        }
        let value = self.member_value(member, token, depth)?;
        Ok(Variant::Known(BTreeMap::from([(
            Key::Field(member.field),
            value,
        )])))
    }

    fn list(
        &mut self,
        list: &'a ListIr,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        if !matches!(token, Token::StartArray { .. }) {
            return Err(mismatch("expected array"));
        }
        let inner = self.context.deeper(depth)?;
        let target = self.context.shape(list.element.target)?;
        let mut items = Vec::new();
        loop {
            let token = self.next()?;
            if matches!(token, Token::EndArray { .. }) {
                break;
            }
            self.context.enter(inner)?;
            if list.sparse && matches!(token, Token::ValueNull { .. }) {
                items.push(Value::Null);
            } else {
                items.push(self.value(target, None, &token, inner)?);
            }
        }
        Ok(Value::List(items))
    }

    fn map(
        &mut self,
        map: &'a MapIr,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Value, DecodeError> {
        if !matches!(token, Token::StartObject { .. }) {
            return Err(mismatch("expected object"));
        }
        let inner = self.context.deeper(depth)?;
        let target = self.context.shape(map.value.target)?;
        let mut entries = BTreeMap::new();
        while let Some(key) = self.key()? {
            let token = self.next()?;
            let name = unescape(key)?.into_owned();
            self.context.enter(inner)?;
            let value = if map.sparse && matches!(token, Token::ValueNull { .. }) {
                Value::Null
            } else {
                self.value(target, None, &token, inner)?
            };
            entries.insert(Key::Name(name), value);
        }
        Ok(Value::Map(entries))
    }

    fn document(&mut self, token: &Token<'b>, depth: usize) -> Result<Value, DecodeError> {
        self.context.enter_document(depth)?;
        match token {
            Token::ValueNull { .. } => Ok(Value::Null),
            Token::ValueBool { value, .. } => Ok(Value::Bool(*value)),
            Token::ValueNumber { value, .. } => document_number(*value),
            Token::ValueString { value, .. } => Ok(Value::Text(unescape(*value)?.into_owned())),
            Token::StartArray { .. } => self.document_array(depth),
            Token::StartObject { .. } => self.document_object(depth),
            Token::EndArray { .. } | Token::EndObject { .. } | Token::ObjectKey { .. } => {
                Err(invalid("unexpected token in document"))
            }
        }
    }

    fn document_array(&mut self, depth: usize) -> Result<Value, DecodeError> {
        let inner = self.context.deeper_document(depth)?;
        let mut items = Vec::new();
        loop {
            let token = self.next()?;
            if matches!(token, Token::EndArray { .. }) {
                break;
            }
            items.push(self.document(&token, inner)?);
        }
        Ok(Value::List(items))
    }

    fn document_object(&mut self, depth: usize) -> Result<Value, DecodeError> {
        let inner = self.context.deeper_document(depth)?;
        let mut entries = BTreeMap::new();
        while let Some(key) = self.key()? {
            let name = unescape(key)?.into_owned();
            let token = self.next()?;
            let value = self.document(&token, inner)?;
            entries.insert(Key::Name(name), value);
        }
        Ok(Value::Map(entries))
    }

    fn skip(&mut self, token: &Token<'b>, depth: usize) -> Result<(), DecodeError> {
        let mut open = match token {
            Token::StartObject { .. } | Token::StartArray { .. } => 1_usize,
            Token::EndObject { .. } | Token::EndArray { .. } | Token::ObjectKey { .. } => {
                return Err(invalid("unexpected token in skip_value"));
            }
            _ => return Ok(()),
        };
        let limit = MAX_NESTING.saturating_sub(depth.saturating_add(self.base));
        while open > 0 {
            if open > limit {
                return Err(DecodeError::malformed(NESTING));
            }
            match self.next()? {
                Token::StartObject { .. } | Token::StartArray { .. } => {
                    open = open.saturating_add(1);
                }
                Token::EndObject { .. } | Token::EndArray { .. } => {
                    open = open.saturating_sub(1);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn syntax(error: &DeserializeError) -> DecodeError {
    DecodeError::malformed(error.to_string())
}

fn mismatch(detail: &str) -> DecodeError {
    DecodeError::malformed(format!("type mismatch: {detail}"))
}

fn invalid(detail: impl std::fmt::Display) -> DecodeError {
    DecodeError::malformed(format!("invalid input: {detail}"))
}

fn unescape(value: EscapedStr<'_>) -> Result<Cow<'_, str>, DecodeError> {
    value.to_unescaped().map_err(invalid)
}

fn string<'b>(token: &Token<'b>) -> Result<Cow<'b, str>, DecodeError> {
    match token {
        Token::ValueString { value, .. } => unescape(*value),
        _ => Err(mismatch("expected string")),
    }
}

fn text(token: &Token<'_>) -> Result<String, DecodeError> {
    string(token).map(Cow::into_owned)
}

fn boolean(token: &Token<'_>) -> Result<bool, DecodeError> {
    match token {
        Token::ValueBool { value, .. } => Ok(*value),
        _ => Err(mismatch("expected boolean")),
    }
}

fn integer(kind: &ShapeKind, token: &Token<'_>) -> Result<i64, DecodeError> {
    let Token::ValueNumber { value, .. } = token else {
        return Err(mismatch("expected integer"));
    };
    let wide = match value {
        Number::PosInt(value) => i64::try_from(*value)
            .map_err(|_| invalid("number too large to fit in target type"))?,
        Number::NegInt(value) => *value,
        Number::Float(_) => {
            return Err(mismatch("expected integer, found floating-point number"));
        }
    };
    let fits = match kind {
        ShapeKind::Byte => i8::try_from(wide).is_ok(),
        ShapeKind::Short => i16::try_from(wide).is_ok(),
        ShapeKind::Integer | ShapeKind::IntEnum => i32::try_from(wide).is_ok(),
        _ => true,
    };
    if fits {
        Ok(wide)
    } else {
        let name = if matches!(kind, ShapeKind::IntEnum) {
            "integer"
        } else {
            kind.name()
        };
        Err(invalid(format!("value out of range for {name}")))
    }
}

fn float(token: &Token<'_>) -> Result<f64, DecodeError> {
    match token {
        Token::ValueNumber { value, .. } => Ok(value.to_f64_lossy()),
        Token::ValueString { value, .. } => {
            let text = unescape(*value)?;
            let parsed = match text.as_ref() {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                other => other.parse::<f64>().map_err(invalid)?,
            };
            if parsed.is_finite() {
                return Err(mismatch(&format!(
                    "only `Infinity`, `-Infinity`, `NaN` can represent a float as a string but found `{text}`"
                )));
            }
            Ok(parsed)
        }
        _ => Err(mismatch("expected number")),
    }
}

fn blob(token: &Token<'_>) -> Result<Vec<u8>, DecodeError> {
    let encoded = string(token)?;
    base64::decode(encoded.as_ref()).map_err(|error| invalid(format!("invalid base64: {error}")))
}

fn timestamp(format: Option<TimestampFormat>, token: &Token<'_>) -> Result<Value, DecodeError> {
    let stamp = match token {
        Token::ValueNumber { value, .. } => epoch(*value)?,
        Token::ValueString { value, .. } => {
            let text = unescape(*value)?;
            let format = match format {
                Some(TimestampFormat::HttpDate) => Format::HttpDate,
                Some(TimestampFormat::EpochSeconds) => Format::EpochSeconds,
                Some(TimestampFormat::DateTime) | None => Format::DateTimeWithOffset,
            };
            DateTime::from_str(&text, format).map_err(|error| {
                DecodeError::malformed(format!("invalid timestamp string: {error}"))
            })?
        }
        _ => return Err(mismatch("expected timestamp")),
    };
    Ok(Value::Time(Time::new(stamp.secs(), stamp.subsec_nanos())?))
}

fn epoch(number: Number) -> Result<DateTime, DecodeError> {
    match number {
        Number::Float(seconds) => Ok(DateTime::from_secs_f64(seconds)),
        Number::NegInt(seconds) => Ok(DateTime::from_secs(seconds)),
        Number::PosInt(seconds) => i64::try_from(seconds)
            .map(DateTime::from_secs)
            .map_err(|_| {
                invalid(format!(
                    "epoch-seconds value {seconds} overflows i64; cannot construct DateTime"
                ))
            }),
    }
}

fn document_number(number: Number) -> Result<Value, DecodeError> {
    match number {
        Number::PosInt(value) => i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| DecodeError::DocumentInteger),
        Number::NegInt(value) => Ok(Value::Int(value)),
        Number::Float(value) => Ok(Value::Float(Float::new(value))),
    }
}

use std::borrow::Cow;
use std::collections::BTreeMap;

use aws_smithy_json::deserialize::error::DeserializeError;
use aws_smithy_json::deserialize::{EscapedStr, JsonTokenIterator, Offset, Token, json_token_iter};
use aws_smithy_types::date_time::Format;
use aws_smithy_types::{DateTime, Number, base64};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Float, Key, Time, Value};

use super::{DecodeContext, DecodeError, defaults, single};
use crate::ir::{Binding, ElementIr, ListIr, MapIr, MemberIr, OperationIr, ShapeIr, ShapeKind};

#[cfg(test)]
mod tests;

const MAX_NESTING: usize = 128;
const MAX_LEGACY_SKIP: usize = 512;
const I64_LIMIT: f64 = 9_223_372_036_854_775_808.0;
const NESTING: &str = "maximum nesting depth exceeded";
const LEGACY_SKIP: &str = "exceeded max recursion depth while skipping value";
const MIXED: &str = "encountered mixed variants in union";
const NO_VARIANT: &str = "expected a union variant";
const LEGACY_NO_VARIANT: &str = "Union did not contain a valid variant.";
const TRAILING: &str = "unexpected trailing characters after the JSON value";
const LEGACY_TRAILING: &str = "found more JSON tokens after completing parsing";
const END_OF_INPUT: &str = "unexpected end of input";
const STRING_OR_NULL: &str = "expected ValueString or ValueNull";
const OBJECT_OR_NULL: &str = "expected start object or null";
const TYPE_KEY: &str = "__type";
const END: Token<'static> = Token::EndObject { offset: Offset(0) };

pub fn decode_root(
    context: &DecodeContext<'_>,
    operation: &OperationIr,
    body: &[u8],
) -> Result<BTreeMap<Key, Value>, DecodeError> {
    let shape = context.shape(operation.output)?;
    let legacy = context.service.legacy;
    if matches!(shape.kind, ShapeKind::Unit) || absent(body, legacy) {
        return Ok(BTreeMap::new());
    }
    let mut decoder = Decoder::new(context, body, 1);
    let first = match decoder.raw()? {
        Some(token) => token,
        None if legacy => return Err(parse("expected StartObject")),
        None => return Err(invalid(END_OF_INPUT)),
    };
    if legacy && !matches!(first, Token::StartObject { .. }) {
        return Err(located(first.offset().0, "expected StartObject"));
    }
    let fields = decoder.members(shape, &first, 0, true)?;
    decoder.finish()?;
    Ok(fields)
}

pub fn decode_payload(
    context: &DecodeContext<'_>,
    member: &MemberIr,
    body: &[u8],
) -> Result<Option<Value>, DecodeError> {
    let legacy = context.service.legacy;
    if absent(body, legacy) {
        return Ok(None);
    }
    let target = context.shape(member.target)?;
    context.enter_member(target, 0)?;
    let mut decoder = Decoder::new(context, body, 0);
    let first = decoder.next()?;
    let format = member.timestamp_format.or(target.timestamp_format);
    let value = decoder.value(target, format, &first, 0)?;
    decoder.finish()?;
    match value {
        None => Err(parse("expected payload member value")),
        matched_value => Ok(matched_value),
    }
}

fn absent(body: &[u8], legacy: bool) -> bool {
    if legacy {
        return body.is_empty();
    }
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
    legacy: bool,
    base: usize,
}

impl<'a, 'b> Decoder<'a, 'b> {
    fn new(context: &DecodeContext<'a>, body: &'b [u8], base: usize) -> Self {
        Self {
            context: *context,
            tokens: json_token_iter(body),
            json_names: matches!(context.service.protocol, RuntimeProtocol::RestJson1),
            legacy: context.service.legacy,
            base,
        }
    }

    fn raw(&mut self) -> Result<Option<Token<'b>>, DecodeError> {
        match self.tokens.next() {
            Some(Ok(token)) => Ok(Some(token)),
            Some(Err(error)) => Err(syntax(&error)),
            None => Ok(None),
        }
    }

    fn next(&mut self) -> Result<Token<'b>, DecodeError> {
        match self.raw()? {
            Some(token) => Ok(token),
            None if self.legacy => Ok(END),
            None => Err(invalid(END_OF_INPUT)),
        }
    }

    fn finish(&mut self) -> Result<(), DecodeError> {
        match self.tokens.next() {
            None => Ok(()),
            Some(_) if self.legacy => Err(parse(LEGACY_TRAILING)),
            Some(Err(error)) => Err(syntax(&error)),
            Some(Ok(_)) => Err(invalid(TRAILING)),
        }
    }

    fn key(&mut self) -> Result<Option<EscapedStr<'b>>, DecodeError> {
        match self.raw()? {
            Some(Token::EndObject { .. }) => Ok(None),
            Some(Token::ObjectKey { key, .. }) => Ok(Some(key)),
            other if self.legacy => Err(parse(&format!(
                "expected object key or end object, found: {other:?}"
            ))),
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
    ) -> Result<Option<Value>, DecodeError> {
        let legacy = self.legacy;
        let null = matches!(token, Token::ValueNull { .. });
        if legacy && null && !matches!(target.kind, ShapeKind::Document) {
            return Ok(None);
        }
        let value = match &target.kind {
            ShapeKind::String | ShapeKind::Enum => Value::Text(string(token, legacy)?.into_owned()),
            ShapeKind::Boolean => Value::Bool(boolean(token, legacy)?),
            ShapeKind::Byte
            | ShapeKind::Short
            | ShapeKind::Integer
            | ShapeKind::Long
            | ShapeKind::IntEnum => Value::Int(integer(target, token, legacy)?),
            ShapeKind::Float => Value::Float(Float::new(single(float(token, legacy)?))),
            ShapeKind::Double => Value::Float(Float::new(float(token, legacy)?)),
            ShapeKind::Blob => Value::Bytes(blob(token, legacy)?),
            ShapeKind::Timestamp => timestamp(format, token, legacy)?,
            ShapeKind::Document => self.document(token, depth)?,
            ShapeKind::Unit => {
                self.skip(token, depth)?;
                Value::Null
            }
            ShapeKind::Structure => self.structure(target, token, depth)?,
            ShapeKind::Union => self.union(target, token, depth)?,
            ShapeKind::List(list) => self.list(list, token, depth)?,
            ShapeKind::Map(map) => self.map(map, token, depth)?,
            ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
                return Err(DecodeError::unsupported(target));
            }
        };
        Ok(Some(value))
    }

    fn member_value(
        &mut self,
        member: &'a MemberIr,
        token: &Token<'b>,
        depth: usize,
    ) -> Result<Option<Value>, DecodeError> {
        let target = self.context.shape(member.target)?;
        self.context.enter_member(target, depth)?;
        let format = member.timestamp_format.or(target.timestamp_format);
        self.value(target, format, token, depth)
    }

    fn element_format(&self, element: &ElementIr, target: &ShapeIr) -> Option<TimestampFormat> {
        if self.legacy {
            element.timestamp_format.or(target.timestamp_format)
        } else {
            None
        }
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
            return Err(expected(self.legacy, OBJECT_OR_NULL, "expected object"));
        }
        let body_only = root && self.json_names;
        let mut fields = BTreeMap::new();
        while let Some(key) = self.key()? {
            let name = unescape(key, self.legacy)?;
            let resolved_token = self.next()?;
            let dropped = !self.legacy && matches!(resolved_token, Token::ValueNull { .. });
            let member = self
                .find(shape, &name)
                .filter(|member| {
                    !body_only
                        || matches!(
                            member.binding,
                            Binding::Document | Binding::Query(_) | Binding::QueryParams
                        )
                })
                .filter(|member| !dropped && !self.context.excluded(member));
            let Some(present_member) = member else {
                self.skip(&resolved_token, depth)?;
                continue;
            };
            if let Some(value) = self.member_value(present_member, &resolved_token, depth)? {
                fields.insert(Key::Field(present_member.field), value);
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
            return Err(expected(self.legacy, OBJECT_OR_NULL, "expected object"));
        }
        let legacy = self.legacy;
        let inner = self.context.deeper(depth)?;
        let mut variant = Variant::Absent;
        while let Some(key) = self.key()? {
            let resolved_token = self.next()?;
            let null = matches!(resolved_token, Token::ValueNull { .. });
            if legacy && null {
                continue;
            }
            let name = unescape(key, legacy)?;
            let member = self.find(shape, &name);
            if null && !self.document_member(member)? {
                continue;
            }
            if name == TYPE_KEY && (legacy || member.is_none()) {
                self.skip(&resolved_token, inner)?;
                continue;
            }
            if !matches!(variant, Variant::Absent) {
                return Err(mixed_union_error(legacy));
            }
            variant = self.variant(member, &resolved_token, inner)?;
        }
        match variant {
            Variant::Absent if legacy => Err(parse(LEGACY_NO_VARIANT)),
            Variant::Absent => Err(DecodeError::malformed(NO_VARIANT)),
            Variant::Unknown => Err(DecodeError::UnknownUnion(shape.name.clone())),
            Variant::Known(fields) => Ok(Value::Map(fields)),
        }
    }

    fn document_member(&self, member: Option<&'a MemberIr>) -> Result<bool, DecodeError> {
        match member {
            Some(present_member) => {
                let target = self.context.shape(present_member.target)?;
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
        let Some(present_member) = member else {
            self.skip(token, depth)?;
            return Ok(Variant::Unknown);
        };
        if self.context.excluded(present_member) {
            self.skip(token, depth)?;
            return Ok(Variant::Known(BTreeMap::new()));
        }
        let value = self
            .member_value(present_member, token, depth)?
            .ok_or_else(|| {
                parse(&format!(
                    "value for '{}' cannot be null",
                    if self.json_names {
                        present_member.json_name()
                    } else {
                        &present_member.name
                    }
                ))
            })?;
        Ok(Variant::Known(BTreeMap::from([(
            Key::Field(present_member.field),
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
            return Err(expected(
                self.legacy,
                "expected start array or null",
                "expected array",
            ));
        }
        let mut resolved_token = self.next()?;
        if matches!(resolved_token, Token::EndArray { .. }) {
            return Ok(Value::List(Vec::new()));
        }
        let inner = self.context.deeper(depth)?;
        let target = self.context.shape(list.element.target)?;
        let format = self.element_format(&list.element, target);
        let mut items = Vec::new();
        loop {
            self.context.enter(inner)?;
            let value = if list.sparse && matches!(resolved_token, Token::ValueNull { .. }) {
                Value::Null
            } else {
                self.value(target, format, &resolved_token, inner)?
                    .ok_or_else(|| parse("dense list cannot contain null values"))?
            };
            items.push(value);
            resolved_token = self.next()?;
            if matches!(resolved_token, Token::EndArray { .. }) {
                break;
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
            return Err(expected(self.legacy, OBJECT_OR_NULL, "expected object"));
        }
        let inner = self.context.deeper(depth)?;
        let target = self.context.shape(map.value.target)?;
        let format = self.element_format(&map.value, target);
        let mut entries = BTreeMap::new();
        while let Some(key) = self.key()? {
            let name = unescape(key, self.legacy)?.into_owned();
            let resolved_token = self.next()?;
            self.context.enter(inner)?;
            let value = if map.sparse && matches!(resolved_token, Token::ValueNull { .. }) {
                Value::Null
            } else {
                self.value(target, format, &resolved_token, inner)?
                    .ok_or_else(|| parse("dense map cannot contain null values"))?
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
            Token::ValueString { value, .. } => {
                Ok(Value::Text(unescape(*value, self.legacy)?.into_owned()))
            }
            Token::StartArray { .. } => self.document_array(depth),
            Token::StartObject { .. } => self.document_object(depth),
            Token::EndArray { .. } | Token::EndObject { .. } | Token::ObjectKey { .. } => {
                Err(self.misplaced())
            }
        }
    }

    fn misplaced(&self) -> DecodeError {
        if self.legacy {
            parse("expected value")
        } else {
            invalid("unexpected token")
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
            let name = unescape(key, self.legacy)?.into_owned();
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
                return Err(self.misplaced());
            }
            Token::ValueNull { .. }
            | Token::ValueNumber { .. }
            | Token::ValueString { .. }
            | Token::ValueBool { .. } => return Ok(()),
        };
        let limit = if self.legacy {
            MAX_LEGACY_SKIP
        } else {
            MAX_NESTING.saturating_sub(depth.saturating_add(self.base))
        };
        while open > 0 {
            if open > limit {
                return Err(skip_limit_error(self.legacy));
            }
            match self.raw()? {
                Some(Token::StartObject { .. } | Token::StartArray { .. }) => {
                    open = open.saturating_add(1);
                }
                Some(Token::EndObject { .. } | Token::EndArray { .. }) => {
                    open = open.saturating_sub(1);
                }
                Some(_) => {}
                None if self.legacy => return Err(parse("expected value")),
                None => return Err(invalid(END_OF_INPUT)),
            }
        }
        Ok(())
    }
}

fn mixed_union_error(legacy: bool) -> DecodeError {
    if legacy { parse(MIXED) } else { invalid(MIXED) }
}

fn skip_limit_error(legacy: bool) -> DecodeError {
    if legacy {
        parse(LEGACY_SKIP)
    } else {
        DecodeError::malformed(NESTING)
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

fn parse(detail: &str) -> DecodeError {
    DecodeError::malformed(format!("failed to parse JSON: {detail}"))
}

fn located(offset: usize, detail: &str) -> DecodeError {
    DecodeError::malformed(format!(
        "Error at offset {offset}: failed to parse JSON: {detail}"
    ))
}

fn expected(legacy: bool, old: &str, new: &str) -> DecodeError {
    if legacy { parse(old) } else { mismatch(new) }
}

fn unescape(value: EscapedStr<'_>, legacy: bool) -> Result<Cow<'_, str>, DecodeError> {
    value.to_unescaped().map_err(|error| {
        if legacy {
            DecodeError::malformed("failed to unescape JSON string")
        } else {
            invalid(error)
        }
    })
}

fn string<'b>(token: &Token<'b>, legacy: bool) -> Result<Cow<'b, str>, DecodeError> {
    let Token::ValueString { value, .. } = token else {
        return Err(expected(legacy, STRING_OR_NULL, "expected string"));
    };
    unescape(*value, legacy)
}

fn boolean(token: &Token<'_>, legacy: bool) -> Result<bool, DecodeError> {
    let Token::ValueBool { value, .. } = token else {
        return Err(expected(
            legacy,
            "expected ValueBool or ValueNull",
            "expected boolean",
        ));
    };
    Ok(*value)
}

fn integer(target: &ShapeIr, token: &Token<'_>, legacy: bool) -> Result<i64, DecodeError> {
    let bounds = target
        .kind
        .integer_bounds()
        .ok_or_else(|| DecodeError::unsupported(target))?;
    if legacy {
        let wide = match legacy_number(token)? {
            Number::PosInt(value) => i64::try_from(value).ok(),
            Number::NegInt(value) => Some(value),
            Number::Float(value) => lossless(value, *bounds.range.end()),
        };
        return wide
            .filter(|item_wide| bounds.range.contains(item_wide))
            .ok_or_else(|| DecodeError::malformed("invalid number"));
    }
    let Token::ValueNumber { value, .. } = token else {
        return Err(mismatch("expected integer"));
    };
    let wide = match value {
        Number::PosInt(pos_int_value) => i64::try_from(*pos_int_value)
            .map_err(|_| invalid("number too large to fit in target type"))?,
        Number::NegInt(neg_int_value) => *neg_int_value,
        Number::Float(_) => {
            return Err(mismatch("expected integer, found floating-point number"));
        }
    };
    if bounds.range.contains(&wide) {
        Ok(wide)
    } else {
        Err(invalid(format!("value out of range for {}", bounds.name)))
    }
}

fn lossless(value: f64, max: i64) -> Option<i64> {
    if !value.is_finite() || value.fract() != 0.0 {
        return None;
    }
    if value >= I64_LIMIT {
        return (value <= I64_LIMIT && max == i64::MAX).then_some(i64::MAX);
    }
    format!("{value:.0}").parse::<i64>().ok()
}

fn parse_float(text: &str) -> Result<f64, std::num::ParseFloatError> {
    match text {
        "NaN" => Ok(f64::NAN),
        "Infinity" => Ok(f64::INFINITY),
        "-Infinity" => Ok(f64::NEG_INFINITY),
        other => other.parse::<f64>(),
    }
}

fn finite_string(text: &str) -> String {
    format!(
        "only `Infinity`, `-Infinity`, `NaN` can represent a float as a string but found `{text}`"
    )
}

fn legacy_number(token: &Token<'_>) -> Result<Number, DecodeError> {
    match token {
        Token::ValueNumber {
            value: Number::Float(value),
            offset,
        } if !value.is_finite() => Err(located(offset.0, "number must be finite")),
        Token::ValueNumber { value, .. } => Ok(*value),
        Token::ValueString { value, offset } => {
            let text = value
                .to_unescaped()
                .map_err(|_| located(offset.0, "expected a valid string, escape was invalid"))?;
            parse_float(&text)
                .ok()
                .filter(|parsed| !parsed.is_finite())
                .map(Number::Float)
                .ok_or_else(|| located(offset.0, &finite_string(&text)))
        }
        Token::ValueNull { .. }
        | Token::ValueBool { .. }
        | Token::StartObject { .. }
        | Token::EndObject { .. }
        | Token::StartArray { .. }
        | Token::EndArray { .. }
        | Token::ObjectKey { .. } => Err(parse("expected ValueString, ValueNumber, or ValueNull")),
    }
}

fn float(token: &Token<'_>, legacy: bool) -> Result<f64, DecodeError> {
    if legacy {
        return legacy_number(token).map(Number::to_f64_lossy);
    }
    match token {
        Token::ValueNumber { value, .. } => Ok(value.to_f64_lossy()),
        Token::ValueString { value, .. } => {
            let text = unescape(*value, false)?;
            let parsed = parse_float(&text).map_err(invalid)?;
            if parsed.is_finite() {
                return Err(mismatch(&finite_string(&text)));
            }
            Ok(parsed)
        }
        Token::ValueNull { .. }
        | Token::ValueBool { .. }
        | Token::StartObject { .. }
        | Token::EndObject { .. }
        | Token::StartArray { .. }
        | Token::EndArray { .. }
        | Token::ObjectKey { .. } => Err(mismatch("expected number")),
    }
}

fn blob(token: &Token<'_>, legacy: bool) -> Result<Vec<u8>, DecodeError> {
    if legacy {
        let Token::ValueString { value, .. } = token else {
            return Err(parse(STRING_OR_NULL));
        };
        return base64::decode(value.as_escaped_str())
            .map_err(|_| parse("failed to decode base64"));
    }
    let encoded = string(token, false)?;
    base64::decode(encoded.as_ref()).map_err(|error| invalid(format!("invalid base64: {error}")))
}

fn timestamp(
    format: Option<TimestampFormat>,
    token: &Token<'_>,
    legacy: bool,
) -> Result<Value, DecodeError> {
    let stamp = if legacy {
        legacy_timestamp(format, token)?
    } else {
        schema_timestamp(format, token)?
    };
    Ok(Value::Time(Time::new(stamp.secs(), stamp.subsec_nanos())?))
}

fn schema_timestamp(
    format: Option<TimestampFormat>,
    token: &Token<'_>,
) -> Result<DateTime, DecodeError> {
    match token {
        Token::ValueNumber { value, .. } => epoch(*value),
        Token::ValueString { value, .. } => {
            let text = unescape(*value, false)?;
            let inner_format = match format {
                Some(TimestampFormat::HttpDate) => Format::HttpDate,
                Some(TimestampFormat::EpochSeconds) => Format::EpochSeconds,
                Some(TimestampFormat::DateTime) | None => Format::DateTimeWithOffset,
            };
            DateTime::from_str(&text, inner_format).map_err(|error| {
                DecodeError::malformed(format!("invalid timestamp string: {error}"))
            })
        }
        Token::ValueNull { .. }
        | Token::ValueBool { .. }
        | Token::StartObject { .. }
        | Token::EndObject { .. }
        | Token::StartArray { .. }
        | Token::EndArray { .. }
        | Token::ObjectKey { .. } => Err(mismatch("expected timestamp")),
    }
}

fn legacy_timestamp(
    format: Option<TimestampFormat>,
    token: &Token<'_>,
) -> Result<DateTime, DecodeError> {
    let inner_format = match format {
        Some(TimestampFormat::DateTime) => Format::DateTimeWithOffset,
        Some(TimestampFormat::HttpDate) => Format::HttpDate,
        Some(TimestampFormat::EpochSeconds) | None => {
            let seconds = legacy_number(token)?.to_f64_lossy();
            if seconds.is_nan() {
                return Err(parse("NaN is not a valid epoch"));
            }
            if seconds.is_infinite() {
                return Err(parse("infinity is not a valid epoch"));
            }
            return Ok(DateTime::from_secs_f64(seconds));
        }
    };
    let Token::ValueString { value, .. } = token else {
        return Err(parse(STRING_OR_NULL));
    };
    DateTime::from_str(value.as_escaped_str(), inner_format)
        .map_err(|_| parse("failed to parse timestamp"))
}

fn epoch(number: Number) -> Result<DateTime, DecodeError> {
    match number {
        Number::Float(seconds) if (-I64_LIMIT..I64_LIMIT).contains(&seconds) => {
            Ok(DateTime::from_secs_f64(seconds))
        }
        Number::Float(_) => Err(invalid("epoch-seconds value out of range")),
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

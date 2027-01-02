use serde::{Serialize, Serializer};
use serde_json::Number;
use std::collections::TryReserveError;

const MAX_JSON_NODES: usize = 1_000_000;
const MAX_JSON_ITEMS: usize = 2_000_000;
const MAX_JSON_TEXT_BYTES: usize = 64 * 1024 * 1024;
const MAX_JSON_DEPTH: usize = 64;
const MAX_LINEAR_KEYS: usize = 8;

#[derive(Debug, thiserror::Error)]
pub(super) enum DecodeError {
    #[error("invalid JSON syntax")]
    Syntax,
    #[error("duplicate JSON object key")]
    DuplicateKey,
    #[error("JSON input exceeds the file byte limit")]
    FileBytes,
    #[error("JSON value exceeds the node budget")]
    Nodes,
    #[error("JSON value exceeds the item budget")]
    Items,
    #[error("offer products map exceeds the SKU limit")]
    Products,
    #[error("offer terms map exceeds the term type limit")]
    TermTypes,
    #[error("offer SKU terms map exceeds the term limit")]
    SkuTerms,
    #[error("offer term priceDimensions map exceeds the dimension limit")]
    PriceDimensions,
    #[error("offer price dimensions exceed the aggregate appliesTo entry limit")]
    AppliesTo,
    #[error("JSON text exceeds the byte budget")]
    TextBytes,
    #[error("JSON value exceeds the nesting depth limit")]
    Depth,
    #[error("JSON decoder storage exceeds available memory")]
    Allocation(#[from] TryReserveError),
}

pub(super) struct StrictValue(pub(super) Value);

pub(super) enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Self>),
    Object(Map<String, Self>),
}

impl Value {
    pub(super) fn as_object(&self) -> Option<&Map<String, Self>> {
        match self {
            Self::Object(object) => Some(object),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array(_) => None,
        }
    }

    pub(super) fn as_array(&self) -> Option<&Vec<Self>> {
        match self {
            Self::Array(values) => Some(values),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Object(_) => {
                None
            }
        }
    }

    pub(super) fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::Array(_) | Self::Object(_) => None,
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(value) => serializer.serialize_bool(*value),
            Self::Number(value) => value.serialize(serializer),
            Self::String(value) => serializer.serialize_str(value),
            Self::Array(values) => values.serialize(serializer),
            Self::Object(entries) => serializer.collect_map(entries),
        }
    }
}

pub(super) struct Map<K, V> {
    entries: Vec<(K, V)>,
    sorted_indices: Vec<usize>,
}

impl<V> Map<String, V> {
    fn from_entries(entries: Vec<(String, V)>) -> Result<Self, DecodeError> {
        let mut sorted_indices = Vec::new();
        let duplicate = if entries.len() <= MAX_LINEAR_KEYS {
            entries
                .iter()
                .enumerate()
                .any(|(index, (key, _))| entries.iter().take(index).any(|(prior, _)| prior == key))
        } else {
            let key = |index| Self::key_at(&entries, index);
            sorted_indices.try_reserve_exact(entries.len())?;
            sorted_indices.extend(0..entries.len());
            sorted_indices.sort_unstable_by_key(|&index| key(index));
            sorted_indices
                .iter()
                .zip(sorted_indices.iter().skip(1))
                .any(|(&left, &right)| key(left) == key(right))
        };
        if duplicate {
            return Err(DecodeError::DuplicateKey);
        }
        Ok(Self {
            entries,
            sorted_indices,
        })
    }

    fn key_at(entries: &[(String, V)], index: usize) -> Option<&str> {
        entries.get(index).map(|(key, _)| key.as_str())
    }

    pub(super) fn position(&self, key: &str) -> Option<usize> {
        if self.sorted_indices.is_empty() {
            return self.iter().position(|(entry, _)| entry.as_str() == key);
        }
        let slot = self
            .sorted_indices
            .binary_search_by(|&index| Self::key_at(&self.entries, index).cmp(&Some(key)))
            .ok()?;
        self.sorted_indices.get(slot).copied()
    }

    pub(super) fn get(&self, key: &str) -> Option<&V> {
        self.entries
            .get(self.position(key)?)
            .map(|(_, value)| value)
    }

    pub(super) fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

impl<K, V> Map<K, V> {
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn iter(&self) -> impl ExactSizeIterator<Item = (&K, &V)> {
        self.into_iter()
    }
}

impl<'a, K, V> IntoIterator for &'a Map<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = std::iter::Map<std::slice::Iter<'a, (K, V)>, fn(&'a (K, V)) -> Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter().map(|(key, value)| (key, value))
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<StrictValue, DecodeError> {
    if bytes.len() > super::MAX_OFFER_FILE_BYTES {
        return Err(DecodeError::FileBytes);
    }
    Decoder {
        remaining: bytes,
        budget: Budget {
            nodes: MAX_JSON_NODES,
            items: MAX_JSON_ITEMS,
            text_bytes: MAX_JSON_TEXT_BYTES,
            applies_to: super::MAX_INDEXED_APPLIES_TO,
        },
    }
    .document()
    .map(StrictValue)
}

enum ArrayContinue {
    More,
    Done,
}

enum ObjectContinue {
    More,
    Done,
}

struct Budget {
    nodes: usize,
    items: usize,
    text_bytes: usize,
    applies_to: usize,
}

fn charge(remaining: &mut usize, count: usize, error: DecodeError) -> Result<(), DecodeError> {
    *remaining = remaining.checked_sub(count).ok_or(error)?;
    Ok(())
}

type ObjectLimit = (usize, fn() -> DecodeError);

#[derive(Clone, Copy)]
enum ValuePath {
    Root,
    Products,
    TermTypes,
    TermSkus,
    SkuTerms,
    Term,
    PriceDimensions,
    PriceDimension,
    AppliesTo,
    Other,
}

impl ValuePath {
    fn object_limit(self) -> Option<ObjectLimit> {
        match self {
            Self::Products | Self::TermSkus => Some((super::MAX_SKUS, || DecodeError::Products)),
            Self::TermTypes => Some((super::MAX_TERM_TYPES, || DecodeError::TermTypes)),
            Self::SkuTerms => Some((super::MAX_TERMS_PER_SKU, || DecodeError::SkuTerms)),
            Self::PriceDimensions => Some((super::MAX_DIMENSIONS_PER_PRODUCT, || {
                DecodeError::PriceDimensions
            })),
            Self::Root | Self::Term | Self::PriceDimension | Self::AppliesTo | Self::Other => None,
        }
    }

    fn object_child(self, key: &str) -> Self {
        match (self, key) {
            (Self::Root, "products") => Self::Products,
            (Self::Root, "terms") => Self::TermTypes,
            (Self::TermTypes, _) => Self::TermSkus,
            (Self::TermSkus, _) => Self::SkuTerms,
            (Self::SkuTerms, _) => Self::Term,
            (Self::Term, "priceDimensions") => Self::PriceDimensions,
            (Self::PriceDimensions, _) => Self::PriceDimension,
            (Self::PriceDimension, "appliesTo") => Self::AppliesTo,
            _ => Self::Other,
        }
    }
}

struct Decoder<'a> {
    remaining: &'a [u8],
    budget: Budget,
}

impl<'a> Decoder<'a> {
    fn document(mut self) -> Result<Value, DecodeError> {
        let value = self.value(0, ValuePath::Root)?;
        self.skip_whitespace();
        if !self.remaining.is_empty() {
            return Err(DecodeError::Syntax);
        }
        Ok(value)
    }

    fn value(&mut self, depth: usize, path: ValuePath) -> Result<Value, DecodeError> {
        charge(&mut self.budget.nodes, 1, DecodeError::Nodes)?;
        charge(&mut self.budget.items, 1, DecodeError::Items)?;
        self.skip_whitespace();
        match self.remaining.first() {
            Some(b'"') => self.string().map(Value::String),
            Some(b'{') => self.object(child_depth(depth)?, path),
            Some(b'[') => self.array(child_depth(depth)?, path),
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(DecodeError::Syntax),
        }
    }

    fn literal(&mut self, literal: &[u8], value: Value) -> Result<Value, DecodeError> {
        self.remaining = self
            .remaining
            .strip_prefix(literal)
            .ok_or(DecodeError::Syntax)?;
        Ok(value)
    }

    fn number(&mut self) -> Result<Value, DecodeError> {
        let mut numbers =
            serde_json::Deserializer::from_slice(self.remaining).into_iter::<Number>();
        let Some(Ok(number)) = numbers.next() else {
            return Err(DecodeError::Syntax);
        };
        self.take(numbers.byte_offset())?;
        Ok(Value::Number(number))
    }

    fn array(&mut self, depth: usize, path: ValuePath) -> Result<Value, DecodeError> {
        self.expect(b'[')?;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.consume(b']') {
            return Ok(Value::Array(values));
        }
        let applies_to = matches!(path, ValuePath::AppliesTo);
        let mut continuation = ArrayContinue::More;
        while let ArrayContinue::More = continuation {
            if applies_to {
                self.charge_applies_to()?;
            }
            continuation = self.push_array_value(&mut values, depth)?;
        }
        Ok(Value::Array(values))
    }

    fn charge_applies_to(&mut self) -> Result<(), DecodeError> {
        if let Err(limit) = charge(&mut self.budget.applies_to, 1, DecodeError::AppliesTo) {
            self.skip_whitespace();
            return Err(match self.remaining.first() {
                Some(b'"' | b'{' | b'[' | b'n' | b't' | b'f' | b'-' | b'0'..=b'9') => limit,
                _ => DecodeError::Syntax,
            });
        }
        Ok(())
    }

    fn push_array_value(
        &mut self,
        values: &mut Vec<Value>,
        depth: usize,
    ) -> Result<ArrayContinue, DecodeError> {
        let value = self.value(depth, ValuePath::Other)?;
        values.try_reserve(1)?;
        values.push(value);
        self.skip_whitespace();
        if self.consume(b']') {
            return Ok(ArrayContinue::Done);
        }
        self.expect(b',')?;
        Ok(ArrayContinue::More)
    }

    fn object(&mut self, depth: usize, path: ValuePath) -> Result<Value, DecodeError> {
        self.expect(b'{')?;
        self.skip_whitespace();
        let mut entries = Vec::new();
        if self.consume(b'}') {
            return Map::from_entries(entries).map(Value::Object);
        }
        let limit = path.object_limit();
        let mut continuation = ObjectContinue::More;
        while let ObjectContinue::More = continuation {
            self.check_object_limit(entries.len(), limit)?;
            continuation = self.push_object_entry(&mut entries, depth, path, limit)?;
        }
        Map::from_entries(entries).map(Value::Object)
    }

    fn check_object_limit(
        &self,
        len: usize,
        limit: Option<ObjectLimit>,
    ) -> Result<(), DecodeError> {
        let Some((max_entries, error)) = limit else {
            return Ok(());
        };
        if len != max_entries {
            return Ok(());
        }
        Err(match self.remaining.first() {
            Some(b'"') => error(),
            _ => DecodeError::Syntax,
        })
    }

    fn push_object_entry(
        &mut self,
        entries: &mut Vec<(String, Value)>,
        depth: usize,
        path: ValuePath,
        limit: Option<ObjectLimit>,
    ) -> Result<ObjectContinue, DecodeError> {
        charge(&mut self.budget.items, 1, DecodeError::Items)?;
        let key = self.string()?;
        self.skip_whitespace();
        self.expect(b':')?;
        let value = self.value(depth, path.object_child(&key))?;
        reserve_entry(entries, limit)?;
        entries.push((key, value));
        self.skip_whitespace();
        if self.consume(b'}') {
            return Ok(ObjectContinue::Done);
        }
        self.expect(b',')?;
        self.skip_whitespace();
        Ok(ObjectContinue::More)
    }

    fn string(&mut self) -> Result<String, DecodeError> {
        self.expect(b'"')?;
        let (mut run, mut escaped) = self.string_run()?;
        let mut text = String::new();
        while escaped {
            let decoded = self.escape()?;
            let len = run
                .len()
                .checked_add(decoded.len_utf8())
                .ok_or(DecodeError::TextBytes)?;
            charge(&mut self.budget.text_bytes, len, DecodeError::TextBytes)?;
            text.try_reserve(len)?;
            text.push_str(run);
            text.push(decoded);
            (run, escaped) = self.string_run()?;
        }
        charge(
            &mut self.budget.text_bytes,
            run.len(),
            DecodeError::TextBytes,
        )?;
        text.try_reserve_exact(run.len())?;
        text.push_str(run);
        Ok(text)
    }

    fn string_run(&mut self) -> Result<(&'a str, bool), DecodeError> {
        let len = self
            .remaining
            .iter()
            .position(|&byte| matches!(byte, b'"' | b'\\' | 0..=0x1f))
            .ok_or(DecodeError::Syntax)?;
        let run = std::str::from_utf8(self.take(len)?).map_err(|_| DecodeError::Syntax)?;
        match self.byte()? {
            b'"' => Ok((run, false)),
            b'\\' => Ok((run, true)),
            _ => Err(DecodeError::Syntax),
        }
    }

    fn escape(&mut self) -> Result<char, DecodeError> {
        match self.byte()? {
            b'"' => Ok('"'),
            b'\\' => Ok('\\'),
            b'/' => Ok('/'),
            b'b' => Ok('\u{0008}'),
            b'f' => Ok('\u{000c}'),
            b'n' => Ok('\n'),
            b'r' => Ok('\r'),
            b't' => Ok('\t'),
            b'u' => self.unicode_escape(),
            _ => Err(DecodeError::Syntax),
        }
    }

    fn unicode_escape(&mut self) -> Result<char, DecodeError> {
        let first = self.hex_quad()?;
        let code_point = if (0xd800..=0xdbff).contains(&first) {
            self.expect(b'\\')?;
            self.expect(b'u')?;
            let second = self.hex_quad()?;
            if !(0xdc00..=0xdfff).contains(&second) {
                return Err(DecodeError::Syntax);
            }
            let offset = ((first & 0x03ff) << 10) | (second & 0x03ff);
            offset.checked_add(0x10000).ok_or(DecodeError::Syntax)?
        } else {
            first
        };
        char::from_u32(code_point).ok_or(DecodeError::Syntax)
    }

    fn hex_quad(&mut self) -> Result<u32, DecodeError> {
        self.take(4)?.iter().try_fold(0, |hex, &byte| {
            let digit = char::from(byte).to_digit(16).ok_or(DecodeError::Syntax)?;
            Ok((hex << 4) | digit)
        })
    }

    fn skip_whitespace(&mut self) {
        while let Some((&byte, rest)) = self.remaining.split_first() {
            if !matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                break;
            }
            self.remaining = rest;
        }
    }

    fn consume(&mut self, byte: u8) -> bool {
        if let Some((&first, rest)) = self.remaining.split_first()
            && first == byte
        {
            self.remaining = rest;
            return true;
        }
        false
    }

    fn expect(&mut self, byte: u8) -> Result<(), DecodeError> {
        if self.consume(byte) {
            Ok(())
        } else {
            Err(DecodeError::Syntax)
        }
    }

    fn byte(&mut self) -> Result<u8, DecodeError> {
        let (&byte, rest) = self.remaining.split_first().ok_or(DecodeError::Syntax)?;
        self.remaining = rest;
        Ok(byte)
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], DecodeError> {
        let (taken, rest) = self
            .remaining
            .split_at_checked(count)
            .ok_or(DecodeError::Syntax)?;
        self.remaining = rest;
        Ok(taken)
    }
}

fn reserve_entry(
    entries: &mut Vec<(String, Value)>,
    limit: Option<ObjectLimit>,
) -> Result<(), DecodeError> {
    let Some((max_entries, error)) = limit else {
        return entries.try_reserve(1).map_err(DecodeError::from);
    };
    if entries.len() == entries.capacity() {
        let remaining = max_entries.checked_sub(entries.len()).ok_or_else(error)?;
        entries.try_reserve_exact(remaining.min(entries.len().max(4)))?;
    }
    Ok(())
}

fn child_depth(depth: usize) -> Result<usize, DecodeError> {
    depth
        .checked_add(1)
        .filter(|&child| child <= MAX_JSON_DEPTH)
        .ok_or(DecodeError::Depth)
}

#[cfg(test)]
mod tests {
    use super::super::{MAX_DIMENSIONS_PER_PRODUCT, MAX_SKUS, MAX_TERM_TYPES, MAX_TERMS_PER_SKU};
    use super::{
        Budget, DecodeError, Decoder, MAX_JSON_DEPTH, MAX_JSON_ITEMS, MAX_JSON_NODES,
        MAX_JSON_TEXT_BYTES, Value, parse,
    };
    use serde_json::json;
    use std::fmt::Write as _;

    #[test]
    fn strings_preserve_escapes_and_utf8() -> Result<(), Box<dyn std::error::Error>> {
        let source =
            r#"{"a\"b":"x\\","":"\u0061","é":"水\uD83D\uDE00","esc":"\/\b\f\n\r\t\u0000"}"#;
        assert_eq!(
            serde_json::to_value(parse(source.as_bytes())?.0)?,
            json!({"a\"b": "x\\", "": "a", "é": "水😀", "esc": "/\u{8}\u{c}\n\r\t\0"})
        );
        for invalid in [
            br#""\uD800"""#.as_slice(),
            br#""\uDC00""#,
            br#""\uD800\u0041""#,
            br#""\u000x""#,
            br#""\x""#,
            b"\"\x80\"",
            b"\"\n\"",
        ] {
            assert!(matches!(parse(invalid), Err(DecodeError::Syntax)));
        }
        Ok(())
    }

    #[test]
    fn supplementary_plane_escapes_preserve_keys_and_values() -> Result<(), DecodeError> {
        let source = br#"{"\uD840\uDC00":"\uDBFF\uDFFF","\uDBFF\uDFFF":"\uD840\uDC00","\uD800\uDC00":"distinct"}"#;
        let decoded = parse(source)?.0;
        let object = decoded.as_object().ok_or(DecodeError::Syntax)?;
        assert_eq!(
            object.get("\u{20000}").and_then(Value::as_str),
            Some("\u{10ffff}")
        );
        assert_eq!(
            object.get("\u{10ffff}").and_then(Value::as_str),
            Some("\u{20000}")
        );
        assert_eq!(
            object.get("\u{10000}").and_then(Value::as_str),
            Some("distinct")
        );
        Ok(())
    }

    #[test]
    fn shared_budgets_charge_keys_and_values_across_collections()
    -> Result<(), Box<dyn std::error::Error>> {
        fn decode(nodes: usize, items: usize, text_bytes: usize) -> Result<Value, DecodeError> {
            Decoder {
                remaining: br#"[{"a":"bc"},{"d":"\u0065"}]"#,
                budget: Budget {
                    nodes,
                    items,
                    text_bytes,
                    applies_to: super::super::MAX_INDEXED_APPLIES_TO,
                },
            }
            .document()
        }

        assert_eq!(
            serde_json::to_value(decode(5, 7, 5)?)?,
            json!([{"a": "bc"}, {"d": "e"}])
        );
        assert!(matches!(decode(4, 7, 5), Err(DecodeError::Nodes)));
        assert!(matches!(decode(5, 6, 5), Err(DecodeError::Items)));
        assert!(matches!(decode(5, 7, 4), Err(DecodeError::TextBytes)));
        Ok(())
    }

    #[test]
    fn nested_arrays_and_objects_obey_the_depth_limit() -> Result<(), DecodeError> {
        for (open, close) in [("[", "]"), ("{\"x\":", "}")] {
            let accepted = format!(
                "{}0{}",
                open.repeat(MAX_JSON_DEPTH),
                close.repeat(MAX_JSON_DEPTH)
            );
            let rejected = format!(
                "{}0{}",
                open.repeat(MAX_JSON_DEPTH + 1),
                close.repeat(MAX_JSON_DEPTH + 1)
            );
            parse(accepted.as_bytes())?;
            assert!(matches!(
                parse(rejected.as_bytes()),
                Err(DecodeError::Depth)
            ));
        }
        Ok(())
    }

    #[test]
    fn only_root_products_obey_the_sku_limit() -> Result<(), Box<dyn std::error::Error>> {
        let mut source = String::from(r#"{"metadata":"#);
        let root = source.len();
        source.push_str(r#"{"produc\u0074s":{"0":null"#);
        for sku in 1..MAX_SKUS {
            write!(source, r#", "{sku}":null"#)?;
        }
        let at_limit = source.len();
        source.push_str("}}");
        {
            let value = parse(source.get(root..).ok_or(DecodeError::Syntax)?.as_bytes())?.0;
            let products = value
                .as_object()
                .and_then(|object| object.get("products"))
                .and_then(Value::as_object)
                .ok_or(DecodeError::Syntax)?;
            assert_eq!(products.len(), MAX_SKUS);
        }

        source.truncate(at_limit);
        source.push_str(",}}");
        let root_bytes = source.get(root..).ok_or(DecodeError::Syntax)?.as_bytes();
        assert!(matches!(parse(root_bytes), Err(DecodeError::Syntax)));

        source.truncate(at_limit);
        source.push_str(r#", "extra":?}}"#);
        let resolved_root_bytes = source.get(root..).ok_or(DecodeError::Syntax)?.as_bytes();
        assert!(matches!(
            parse(resolved_root_bytes),
            Err(DecodeError::Products)
        ));

        source.truncate(at_limit);
        source.push_str(r#", "extra":null}}}"#);
        let value = parse(source.as_bytes())?.0;
        let metadata = value
            .as_object()
            .and_then(|object| object.get("metadata"))
            .and_then(Value::as_object)
            .and_then(|object| object.get("products"))
            .and_then(Value::as_object)
            .ok_or(DecodeError::Syntax)?;
        assert!(matches!(metadata.get("extra"), Some(Value::Null)));
        Ok(())
    }

    #[test]
    fn only_root_terms_obey_the_term_type_limit() -> Result<(), Box<dyn std::error::Error>> {
        let mut source = String::from(r#"{"metadata":"#);
        let root = source.len();
        source.push_str(r#"{"te\u0072ms":{"0":{}"#);
        for term_type in 1..MAX_TERM_TYPES {
            write!(source, r#", "{term_type}":{{}}"#)?;
        }
        let at_limit = source.len();
        source.push_str("}}");
        {
            let value = parse(source.get(root..).ok_or(DecodeError::Syntax)?.as_bytes())?.0;
            let terms = value
                .as_object()
                .and_then(|object| object.get("terms"))
                .and_then(Value::as_object)
                .ok_or(DecodeError::Syntax)?;
            assert_eq!(terms.len(), MAX_TERM_TYPES);
        }

        for excess in [r#", "extra":{}}}"#, r#", "\q":{}}}"#, r#", "extra":?}}"#] {
            source.truncate(at_limit);
            source.push_str(excess);
            let root_bytes = source.get(root..).ok_or(DecodeError::Syntax)?.as_bytes();
            assert!(matches!(parse(root_bytes), Err(DecodeError::TermTypes)));
        }

        source.truncate(at_limit);
        source.push_str(",}}");
        let root_bytes = source.get(root..).ok_or(DecodeError::Syntax)?.as_bytes();
        assert!(matches!(parse(root_bytes), Err(DecodeError::Syntax)));

        source.truncate(at_limit);
        source.push_str(r#", "extra":{}}}}"#);
        let value = parse(source.as_bytes())?.0;
        let extra = ["metadata", "terms", "extra"]
            .into_iter()
            .try_fold(&value, |item_value, key| item_value.as_object()?.get(key))
            .and_then(Value::as_object)
            .ok_or(DecodeError::Syntax)?;
        assert!(extra.is_empty());
        Ok(())
    }

    #[test]
    fn sku_terms_reject_the_excess_member_before_decoding_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut source = String::from(r#"{"te\u0072ms":{"A":{"S":{"0":null"#);
        for term in 1..MAX_TERMS_PER_SKU {
            write!(source, r#","{term}":null"#)?;
        }
        let at_limit = source.len();
        source.push_str(r#"},"T":{"0":null}}}}"#);
        {
            let accepted = parse(source.as_bytes())?.0;
            let terms = ["terms", "A", "S"]
                .into_iter()
                .try_fold(&accepted, |value, key| value.as_object()?.get(key))
                .and_then(Value::as_object)
                .ok_or(DecodeError::Syntax)?;
            assert_eq!(terms.len(), MAX_TERMS_PER_SKU);
        }

        for excess in [r#", "extra":null}}}}"#, r#", "\q":null}}}}"#] {
            source.truncate(at_limit);
            source.push_str(excess);
            assert!(matches!(
                parse(source.as_bytes()),
                Err(DecodeError::SkuTerms)
            ));
        }

        source.truncate(at_limit);
        source.push_str(",}}}}");
        assert!(matches!(parse(source.as_bytes()), Err(DecodeError::Syntax)));
        Ok(())
    }

    fn write_price_dimensions(source: &mut String) -> std::fmt::Result {
        source.push_str(r#""0":null"#);
        for dimension in 1..MAX_DIMENSIONS_PER_PRODUCT {
            write!(source, r#","{dimension}":null"#)?;
        }
        Ok(())
    }

    #[test]
    fn price_dimensions_reject_the_excess_member_before_decoding_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut source = String::from(r#"{"terms":{"A":{"S":{"S.A":{"priceDimensio\u006es":{"#);
        write_price_dimensions(&mut source)?;
        let at_limit = source.len();
        source.push_str("}}}}}}");
        let accepted = parse(source.as_bytes())?.0;
        let dimensions = ["terms", "A", "S", "S.A", "priceDimensions"]
            .into_iter()
            .try_fold(&accepted, |value, key| value.as_object()?.get(key))
            .and_then(Value::as_object)
            .ok_or(DecodeError::Syntax)?;
        assert_eq!(dimensions.len(), MAX_DIMENSIONS_PER_PRODUCT);

        for excess in [r#", "extra":{"appliesTo":["S"]}"#, r#", "\q":null"#] {
            source.truncate(at_limit);
            source.push_str(excess);
            source.push_str("}}}}}}");
            assert!(matches!(
                decode_with_applies_to_limit(source.as_bytes(), 0),
                Err(DecodeError::PriceDimensions)
            ));
        }

        source.truncate(at_limit);
        source.push_str(",}}}}}}");
        assert!(matches!(parse(source.as_bytes()), Err(DecodeError::Syntax)));
        Ok(())
    }

    #[test]
    fn price_dimensions_limit_is_per_term_and_leaves_extension_arrays_generic()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut source = String::from(r#"{"terms":{"A":{"S":{"S.A":{"priceDimensions":{"#);
        write_price_dimensions(&mut source)?;
        source.push_str(r#"}},"S.B":{"extension":{"priceDimensions":["#);
        for _ in 0..MAX_DIMENSIONS_PER_PRODUCT {
            source.push_str("null,");
        }
        source.push_str(r#""retained"]},"priceDimensions":{"#);
        write_price_dimensions(&mut source)?;
        source.push_str("}}}}}}");
        let decoded = parse(source.as_bytes())?.0;
        let array = ["terms", "A", "S", "S.B", "extension", "priceDimensions"]
            .into_iter()
            .try_fold(&decoded, |value, key| value.as_object()?.get(key))
            .and_then(Value::as_array)
            .ok_or(DecodeError::Syntax)?;
        assert_eq!(array.len(), MAX_DIMENSIONS_PER_PRODUCT + 1);
        assert_eq!(array.last().and_then(Value::as_str), Some("retained"));
        Ok(())
    }

    fn decode_with_applies_to_limit(
        source: &[u8],
        applies_to: usize,
    ) -> Result<Value, DecodeError> {
        Decoder {
            remaining: source,
            budget: Budget {
                nodes: MAX_JSON_NODES,
                items: MAX_JSON_ITEMS,
                text_bytes: MAX_JSON_TEXT_BYTES,
                applies_to,
            },
        }
        .document()
    }

    #[test]
    fn applies_to_budget_is_shared_across_term_types_and_counts_duplicates()
    -> Result<(), DecodeError> {
        let source = br#"{
            "te\u0072ms": {
                "First": {"S":{"S.A":{"priceDimensio\u006es":{"D1":{"appl\u0069esTo":["x","x"]}}}}},
                "Second": {"S":{"S.B":{"priceDimensions":{"D2":{"appliesTo":["y"]},"D3":{"appliesTo":[]}}}}}
            }
        }"#;
        decode_with_applies_to_limit(source, 3)?;
        assert!(matches!(
            decode_with_applies_to_limit(source, 2),
            Err(DecodeError::AppliesTo)
        ));
        Ok(())
    }

    #[test]
    fn applies_to_budget_rejects_before_decoding_the_excess_value() {
        let source =
            br#"{"terms":{"A":{"S":{"S.A":{"priceDimensions":{"D":{"appliesTo":["x", "\q"]}}}}}}}"#;
        assert!(matches!(
            decode_with_applies_to_limit(source, 1),
            Err(DecodeError::AppliesTo)
        ));
        assert!(matches!(
            decode_with_applies_to_limit(source, 2),
            Err(DecodeError::Syntax)
        ));
        let trailing_comma =
            br#"{"terms":{"A":{"S":{"S.A":{"priceDimensions":{"D":{"appliesTo":["x", ]}}}}}}}"#;
        assert!(matches!(
            decode_with_applies_to_limit(trailing_comma, 1),
            Err(DecodeError::Syntax)
        ));
    }

    #[test]
    fn applies_to_budget_ignores_other_paths() -> Result<(), DecodeError> {
        let source = br#"{
            "appliesTo": ["x"],
            "metadata": {"terms":{"A":{"S":{"S.A":{"priceDimensions":{"D":{"appliesTo":["x"]}}}}}}},
            "terms": {
                "A": {"S":{"S.A":{"appliesTo":["x"],"priceDimensions":{"D":{"metadata":{"appliesTo":["x"]},"appliesTo":[]}}}}},
                "B": [{"S":{"S.B":{"priceDimensions":{"D":{"appliesTo":["x"]}}}}}]
            }
        }"#;
        decode_with_applies_to_limit(source, 0)?;
        Ok(())
    }

    #[test]
    fn equivalent_escaped_keys_are_duplicates() {
        for source in [
            br#"{"key":0,"\u006bey":1}"#.as_slice(),
            br#"{"key":0,"a":0,"b":0,"c":0,"d":0,"e":0,"f":0,"g":0,"\u006bey":1}"#,
            concat!("{\"\u{20000}\":0,", r#""\uD840\uDC00":1}"#).as_bytes(),
            concat!(
                "{\"a\":0,\"b\":0,\"c\":0,\"d\":0,\"e\":0,\"f\":0,\"g\":0,\"\u{10ffff}\":0,",
                r#""\uDBFF\uDFFF":1}"#
            )
            .as_bytes(),
        ] {
            assert!(matches!(parse(source), Err(DecodeError::DuplicateKey)));
        }
    }

    #[test]
    fn large_objects_keep_source_order_and_find_decoded_keys()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = br#"{"z":0,"y":1,"\u0078":"third","w":3,"v":4,"u":5,"t":6,"s":7,"r":8}"#;
        let value = parse(source)?.0;
        let object = value.as_object().ok_or(DecodeError::Syntax)?;
        assert_eq!(object.get("x").and_then(Value::as_str), Some("third"));
        assert!(!object.contains_key("q"));
        assert_eq!(
            serde_json::to_vec(&value)?.as_slice(),
            br#"{"z":0,"y":1,"x":"third","w":3,"v":4,"u":5,"t":6,"s":7,"r":8}"#.as_slice()
        );
        Ok(())
    }

    #[test]
    fn number_recognizer_accepts_finite_boundaries_and_rejects_overflow() {
        for valid in [
            b"0".as_slice(),
            b"-0",
            b"18446744073709551615",
            b"18446744073709551616",
            b"-9223372036854775808",
            b"-9223372036854775809",
            b"1.7976931348623157e308",
            b"-1.7976931348623157e308",
            b"1e-9999",
            b"-1e-9999",
            b"0e-9999",
        ] {
            assert!(parse(valid).is_ok());
        }
        for invalid in [
            b"01".as_slice(),
            b"1e309",
            b"1e999999999999999999999999999999999999",
            b"-1e309",
        ] {
            assert!(matches!(parse(invalid), Err(DecodeError::Syntax)));
        }
    }

    #[test]
    fn signed_zero_and_subnormal_neighbor_follow_serde() -> Result<(), Box<dyn std::error::Error>> {
        for (source, expected) in [
            ("-0", -0.0),
            ("-0.0", -0.0),
            ("-0E+10", -0.0),
            ("-0e-10", -0.0),
            ("-1e-9999", -0.0),
            ("0e0", 0.0),
            ("-5e-324", -f64::from_bits(1)),
        ] {
            let actual = serde_json::to_value(parse(source.as_bytes())?.0)?;
            assert_eq!(
                actual,
                serde_json::from_str::<serde_json::Value>(source)?,
                "{source}"
            );
            assert!(actual.is_f64(), "{source}");
            assert_eq!(
                actual.as_f64().map(f64::to_bits),
                Some(expected.to_bits()),
                "{source}"
            );
        }
        Ok(())
    }

    #[test]
    fn numbers_and_container_boundaries_follow_json() -> Result<(), Box<dyn std::error::Error>> {
        let source = br#"[true,false,null,-1,-0,18446744073709551615,-9223372036854775809,18446744073709551616,9007199254740993.0,1.2345678901234567e-42,1.7976931348623157e308,-1.7976931348623157e308,1e-9999]"#;
        assert_eq!(
            serde_json::to_value(parse(source)?.0)?,
            serde_json::from_slice::<serde_json::Value>(source)?
        );
        for invalid in [
            b"01".as_slice(),
            b"1e309",
            b"1e999999999999999999999999999999999999",
            b"1e+",
            b"1.",
            b"+1",
            b"1true",
            b"[0-0]",
            b"[1,]",
            b"{\"a\":0,}",
            b"[0\x0b]",
            b"{}{}",
        ] {
            assert!(parse(invalid).is_err());
        }
        Ok(())
    }
}

use super::{DeclaredConfigPreviewError, MAX_PREVIEW_BYTES, MAX_PREVIEW_NODES};
use serde_json::{Map, Number, Value, map::Entry};
use std::ptr;

mod number;

const MAX_DECODE_DEPTH: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::iac) enum DecodeError {
    InputLimitExceeded,
    Malformed,
    DuplicateField,
}

impl From<DecodeError> for DeclaredConfigPreviewError {
    fn from(error: DecodeError) -> Self {
        match error {
            DecodeError::InputLimitExceeded => Self::InputLimitExceeded,
            DecodeError::Malformed | DecodeError::DuplicateField => Self::MalformedSource,
        }
    }
}

struct NumberToken {
    ordinal_or_address: usize,
    bytes: usize,
    unsupported: bool,
}

pub(super) struct Decoded {
    root: Box<Value>,
    number_tokens: Vec<NumberToken>,
}

impl Decoded {
    pub(super) fn root(&self) -> &Value {
        &self.root
    }

    pub(super) fn is_unsupported_number(&self, value: &Value) -> bool {
        self.number_token(value)
            .is_some_and(|token| token.unsupported)
    }

    pub(super) fn number_token_bytes(&self, value: &Value) -> Option<usize> {
        self.number_token(value).map(|token| token.bytes)
    }

    fn number_token(&self, value: &Value) -> Option<&NumberToken> {
        let address = ptr::from_ref(value).addr();
        let index = self
            .number_tokens
            .binary_search_by_key(&address, |entry| entry.ordinal_or_address)
            .ok()?;
        self.number_tokens.get(index)
    }
}

pub(in crate::iac) fn decode_declarations(
    bytes: &[u8],
    nodes: usize,
    max_items: usize,
) -> Result<Value, DecodeError> {
    let mut parser = Parser::<false>::new(bytes, nodes);
    parser.max_items = max_items;
    parser.document()
}

pub(super) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    if bytes.len() > MAX_PREVIEW_BYTES {
        return Err(DecodeError::InputLimitExceeded);
    }
    let mut parser = Parser::<true>::new(bytes, MAX_PREVIEW_NODES);
    let root = Box::new(parser.document()?);
    let mut number_tokens = parser.number_ordinals;
    decode_indexed_number_tokens(&root, &mut number_tokens)?;
    Ok(Decoded {
        root,
        number_tokens,
    })
}

fn decode_indexed_number_tokens(
    root: &Value,
    number_tokens: &mut Vec<NumberToken>,
) -> Result<(), DecodeError> {
    let mut index = NumberIndex {
        remaining: number_tokens,
        ordinal: 0,
    };
    index.visit(&root)?;
    if !index.remaining.is_empty() {
        return Err(DecodeError::Malformed);
    }
    number_tokens.sort_unstable_by_key(|entry| entry.ordinal_or_address);
    Ok(())
}

struct NumberIndex<'a> {
    remaining: &'a mut [NumberToken],
    ordinal: usize,
}

impl NumberIndex<'_> {
    fn visit(&mut self, value: &Value) -> Result<(), DecodeError> {
        let mut pending: Vec<&Value> = vec![value];
        while let Some(current) = pending.pop() {
            self.visit_step(&mut pending, current)?;
        }
        Ok(())
    }

    fn visit_step<'a>(
        &mut self,
        pending: &mut Vec<&'a Value>,
        value: &'a Value,
    ) -> Result<(), DecodeError> {
        let Some(next) = self.remaining.first() else {
            return Ok(());
        };
        if next.ordinal_or_address == self.ordinal {
            let (slot, rest) = std::mem::take(&mut self.remaining)
                .split_first_mut()
                .ok_or(DecodeError::Malformed)?;
            slot.ordinal_or_address = ptr::from_ref(value).addr();
            self.remaining = rest;
        }
        self.ordinal = self.ordinal.checked_add(1).ok_or(DecodeError::Malformed)?;
        match value {
            Value::Array(values) => {
                for matched_value in values.iter().rev() {
                    pending.push(matched_value);
                }
            }
            Value::Object(values) => {
                for matched_value in values.values().rev() {
                    pending.push(matched_value);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
        Ok(())
    }
}

struct Parser<'a, const TRACK_NUMBERS: bool> {
    input: &'a [u8],
    nodes: usize,
    limit: usize,
    max_items: usize,
    number_ordinals: Vec<NumberToken>,
}

impl<'a, const TRACK_NUMBERS: bool> Parser<'a, TRACK_NUMBERS> {
    fn new(input: &'a [u8], limit: usize) -> Self {
        Self {
            input,
            nodes: 0,
            limit,
            max_items: limit,
            number_ordinals: Vec::new(),
        }
    }

    fn document(&mut self) -> Result<Value, DecodeError> {
        let root = self.value(0)?;
        self.skip_whitespace();
        if self.input.is_empty() {
            Ok(root)
        } else {
            Err(DecodeError::Malformed)
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, DecodeError> {
        self.skip_whitespace();
        let first = self.input.first();
        let ordinal = self.charge_node(first)?;
        match first {
            Some(b'{') => self.object(child_depth(depth)?),
            Some(b'[') => self.array(child_depth(depth)?),
            Some(b'"') => self.string().map(Value::String),
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(ordinal),
            _ => Err(DecodeError::Malformed),
        }
    }

    fn charge_node(&mut self, first: Option<&u8>) -> Result<usize, DecodeError> {
        let ordinal = self.nodes;
        self.nodes = ordinal
            .checked_add(1)
            .filter(|nodes| *nodes <= self.limit)
            .ok_or(node_limit_error(first))?;
        Ok(ordinal)
    }

    fn object(&mut self, depth: usize) -> Result<Value, DecodeError> {
        self.require(b'{')?;
        let mut values = Map::new();
        if self.consume(b'}') {
            return Ok(Value::Object(values));
        }
        while self.object_entry_bounded(&mut values, depth)? {
            if self.consume(b'}') {
                return Ok(Value::Object(values));
            }
            self.require(b',')?;
        }
        Ok(Value::Object(values))
    }

    fn object_entry_bounded(
        &mut self,
        values: &mut Map<String, Value>,
        depth: usize,
    ) -> Result<bool, DecodeError> {
        if !TRACK_NUMBERS
            && (values.len() >= self.max_items || self.nodes >= self.limit)
        {
            return Err(DecodeError::InputLimitExceeded);
        }
        self.object_entry(values, depth)
    }

    fn object_entry(
        &mut self,
        values: &mut Map<String, Value>,
        depth: usize,
    ) -> Result<bool, DecodeError> {
        if !TRACK_NUMBERS {
            if values.len() == self.max_items || self.nodes == self.limit {
                return Err(DecodeError::InputLimitExceeded);
            }
            self.nodes = self
                .nodes
                .checked_add(1)
                .ok_or(DecodeError::InputLimitExceeded)?;
        }
        self.skip_whitespace();
        let key = self.string()?;
        self.require(b':')?;
        let Entry::Vacant(slot) = values.entry(key) else {
            return Err(DecodeError::DuplicateField);
        };
        slot.insert(self.value(depth)?);
        Ok(true)
    }

    fn array(&mut self, depth: usize) -> Result<Value, DecodeError> {
        self.require(b'[')?;
        let mut values = Vec::new();
        if self.consume(b']') {
            return Ok(Value::Array(values));
        }
        while self.array_entry_bounded(&mut values, depth)? {
            if self.consume(b']') {
                return Ok(Value::Array(values));
            }
            self.require(b',')?;
        }
        Ok(Value::Array(values))
    }

    fn array_entry_bounded(
        &mut self,
        values: &mut Vec<Value>,
        depth: usize,
    ) -> Result<bool, DecodeError> {
        if !TRACK_NUMBERS && values.len() >= self.max_items {
            return Err(DecodeError::InputLimitExceeded);
        }
        self.array_entry(values, depth)
    }

    fn array_entry(&mut self, values: &mut Vec<Value>, depth: usize) -> Result<bool, DecodeError> {
        if !TRACK_NUMBERS && values.len() == self.max_items {
            return Err(DecodeError::InputLimitExceeded);
        }
        let value = self.value(depth)?;
        values
            .try_reserve(1)
            .map_err(|_| DecodeError::InputLimitExceeded)?;
        values.push(value);
        Ok(true)
    }

    fn string(&mut self) -> Result<String, DecodeError> {
        if self.input.first() != Some(&b'"') {
            return Err(DecodeError::Malformed);
        }
        let mut strings = serde_json::Deserializer::from_slice(self.input).into_iter::<String>();
        let value = strings
            .next()
            .transpose()
            .map_err(|_| DecodeError::Malformed)?
            .ok_or(DecodeError::Malformed)?;
        self.input = self
            .input
            .get(strings.byte_offset()..)
            .ok_or(DecodeError::Malformed)?;
        Ok(value)
    }

    fn literal(&mut self, literal: &[u8], value: Value) -> Result<Value, DecodeError> {
        self.input = self
            .input
            .strip_prefix(literal)
            .ok_or(DecodeError::Malformed)?;
        Ok(value)
    }

    fn number(&mut self, ordinal: usize) -> Result<Value, DecodeError> {
        let before = self.input.len();
        let number = number::parse(&mut self.input)?;
        if TRACK_NUMBERS {
            let bytes = before
                .checked_sub(self.input.len())
                .ok_or(DecodeError::Malformed)?;
            self.number_ordinals
                .try_reserve(1)
                .map_err(|_| DecodeError::InputLimitExceeded)?;
            self.number_ordinals.push(NumberToken {
                ordinal_or_address: ordinal,
                bytes,
                unsupported: number.is_none(),
            });
        }
        number
            .or_else(|| Number::from_f64(0.0))
            .map(Value::Number)
            .ok_or(DecodeError::Malformed)
    }

    fn require(&mut self, expected: u8) -> Result<(), DecodeError> {
        self.consume(expected)
            .then_some(())
            .ok_or(DecodeError::Malformed)
    }

    fn consume(&mut self, expected: u8) -> bool {
        self.skip_whitespace();
        match self.input {
            [byte, rest @ ..] if *byte == expected => {
                self.input = rest;
                true
            }
            _ => false,
        }
    }

    fn skip_whitespace(&mut self) {
        while let [b' ' | b'\t' | b'\r' | b'\n', rest @ ..] = self.input {
            self.input = rest;
        }
    }
}

fn node_limit_error(first: Option<&u8>) -> DecodeError {
    match first {
        Some(b'{' | b'[' | b'"' | b't' | b'f' | b'n' | b'-' | b'0'..=b'9') => {
            DecodeError::InputLimitExceeded
        }
        _ => DecodeError::Malformed,
    }
}

fn child_depth(depth: usize) -> Result<usize, DecodeError> {
    depth
        .checked_add(1)
        .filter(|item_depth| *item_depth < MAX_DECODE_DEPTH)
        .ok_or(DecodeError::InputLimitExceeded)
}

#[cfg(test)]
mod tests {
    use super::super::{
        DeclaredConfigPreviewError, DeclaredConfigPreviewInput, MAX_PREVIEW_VALUE_BYTES,
        preview_declared_configurations,
    };
    use super::{DecodeError, Decoded, MAX_DECODE_DEPTH, MAX_PREVIEW_NODES, decode};
    use crate::iac::declared_config::{DeclaredConfigError, DeclaredPropertyValue, DeclaredValue};
    use crate::iac::pulumi_export::parse_pulumi_export;
    use serde_json::{Number, Value};

    #[test]
    fn exact_numeric_values_are_the_values_that_passed_comparison() -> Result<(), &'static str> {
        let decimals: &[(&[u8], f64)] = &[
            (b"0.5", 0.5),
            (b"-0.1250", -0.125),
            (b"2.5e1", 25.0),
            (b"18446744073709551616", 18_446_744_073_709_551_616.0),
            (b"100000000000000000000", 1e20),
            (
                b"0.1000000000000000055511151231257827021181583404541015625",
                0.1,
            ),
        ];
        for (token, expected) in decimals {
            let decoded = decode(token).map_err(|_| "valid JSON number")?;
            let resolved_expected = Number::from_f64(*expected).ok_or("finite fixture")?;
            assert_eq!(decoded.root(), &Value::Number(resolved_expected));
            assert_eq!(
                decoded.number_token_bytes(decoded.root()),
                Some(token.len())
            );
            assert!(!decoded.is_unsupported_number(decoded.root()));
        }
        for (token, expected) in [
            (b"18446744073709551615".as_slice(), Number::from(u64::MAX)),
            (b"-9223372036854775808".as_slice(), Number::from(i64::MIN)),
        ] {
            let decoded = decode(token).map_err(|_| "valid JSON integer")?;
            assert_eq!(decoded.root(), &Value::Number(expected));
            assert!(!decoded.is_unsupported_number(decoded.root()));
        }
        let padded = format!("0.{}5e2048", "0".repeat(2048));
        let decoded = decode(padded.as_bytes()).map_err(|_| "valid padded number")?;
        assert_eq!(decoded.root().as_f64(), Some(0.5));
        assert!(!decoded.is_unsupported_number(decoded.root()));
        Ok(())
    }

    fn assert_number_token(
        decoded: &Decoded,
        path: &str,
        bytes: usize,
        unsupported: bool,
    ) -> Result<(), &'static str> {
        let value = decoded
            .root()
            .pointer(path)
            .ok_or("missing number fixture")?;
        assert!(value.is_number());
        assert_eq!(decoded.is_unsupported_number(value), unsupported, "{path}");
        assert_eq!(decoded.number_token_bytes(value), Some(bytes), "{path}");
        Ok(())
    }

    fn assert_projected_number_tokens(decoded: &Decoded) -> Result<(), &'static str> {
        for (path, bytes) in [("/z/0", 5), ("/z/2", 6), ("/a/n", 3), ("/tail", 18)] {
            assert_number_token(decoded, path, bytes, true)?;
        }
        for (path, bytes) in [("/z/1", 3), ("/z/3", 7)] {
            assert_number_token(decoded, path, bytes, false)?;
            let zero = decoded.root().pointer(path).ok_or("missing exact zero")?;
            assert_eq!(zero.as_f64(), Some(0.0));
        }
        Ok(())
    }

    fn assert_non_number_tokens(decoded: &Decoded) -> Result<(), &'static str> {
        let root = decoded.root();
        let text = root.pointer("/a/text").ok_or("missing string")?;
        assert_eq!(text.as_str(), Some("0.1"));
        assert_eq!(decoded.number_token_bytes(text), None);
        let null = root.pointer("/a/null").ok_or("missing explicit null")?;
        assert!(null.is_null());
        assert_eq!(decoded.number_token_bytes(null), None);
        assert!(root.pointer("/a/missing").is_none());
        Ok(())
    }

    fn assert_resolved_number_token() -> Result<(), &'static str> {
        let decoded = decode(b" \n-12.30E+400 \t").map_err(|_| "valid JSON number")?;
        assert!(decoded.is_unsupported_number(decoded.root()));
        assert_eq!(decoded.number_token_bytes(decoded.root()), Some(11));
        Ok(())
    }

    #[test]
    fn number_tokens_track_node_identity_not_projected_value() -> Result<(), &'static str> {
        let decoded = decode(
            br#"{"z":[ 1e400 ,0.0,1e-400,0e00000],"a":{"n":0.1,"text":"0.1","null":null},"tail":9007199254740993.0}"#,
        )
        .map_err(|_| "valid JSON document")?;
        assert_projected_number_tokens(&decoded)?;
        assert_non_number_tokens(&decoded)?;
        assert_resolved_number_token()
    }

    #[test]
    fn cloudformation_preview_charges_exact_number_wire_bytes()
    -> Result<(), Box<dyn std::error::Error>> {
        let zeroes = MAX_PREVIEW_VALUE_BYTES
            .checked_sub("number1e".len())
            .ok_or("fixture limit")?;
        let mut input = String::from(
            r#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"number":1e"#,
        );
        input.extend(std::iter::repeat_n('0', zeroes));
        let token_end = input.len();
        input.push_str("}}}}");
        let preview = |text: &str| {
            preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
                text.as_bytes(),
            ))
        };
        let accepted = preview(&input)?;
        let [bucket] = accepted.as_ref() else {
            return Err("expected a single declaration".into());
        };
        let number = DeclaredValue::Number(Number::from_f64(1.0).ok_or("finite fixture")?);
        assert_eq!(
            bucket.configuration().property("number"),
            Ok(DeclaredPropertyValue::Known(&number)),
        );

        input.truncate(token_end);
        input.push_str("0}}}}");
        assert_eq!(
            preview(&input),
            Err(DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )),
        );
        input.truncate(token_end);
        input.push_str("}}}}");
        assert_eq!(preview(&input)?, accepted);
        Ok(())
    }

    #[test]
    fn valid_metadata_does_not_trigger_source_specific_rejection() -> Result<(), &'static str> {
        let input = br#"{"version":4,"serial":0,"lineage":"L","resources":[{"instances":[{"attributes":null}]}],"deployment":{"resources":[],"metadata":{"ratio":0.1}}}"#;
        let decoded = decode(input).map_err(|_| "valid JSON document")?;
        let root = decoded.root();
        assert_eq!(root.get("version").and_then(Value::as_u64), Some(4));
        let ratio = root
            .pointer("/deployment/metadata/ratio")
            .ok_or("missing ratio")?;
        assert!(decoded.is_unsupported_number(ratio));
        assert!(matches!(
            root.pointer("/resources/0/instances/0/attributes"),
            Some(Value::Null)
        ));
        Ok(())
    }

    #[test]
    fn root_and_elements_count_toward_node_limit() -> Result<(), &'static str> {
        let repetitions = MAX_PREVIEW_NODES.checked_sub(2).ok_or("fixture limit")?;
        let values = "0,".repeat(repetitions);
        let at_limit = format!("[{values}0]");
        let decoded = decode(at_limit.as_bytes()).map_err(|_| "exact limit must pass")?;
        assert_eq!(
            decoded.root().as_array().map(Vec::len),
            MAX_PREVIEW_NODES.checked_sub(1)
        );
        let over_limit = format!("[{values}0,0]");
        assert_eq!(
            decode(over_limit.as_bytes()).err(),
            Some(DecodeError::InputLimitExceeded)
        );
        let trailing_comma = format!("[{values}0,]");
        assert_eq!(
            decode(trailing_comma.as_bytes()).err(),
            Some(DecodeError::Malformed)
        );
        Ok(())
    }

    #[test]
    fn decoder_depth_limit_is_not_malformed_json() -> Result<(), &'static str> {
        let depth = MAX_DECODE_DEPTH.checked_sub(1).ok_or("fixture limit")?;
        let at_limit = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
        let decoded = decode(at_limit.as_bytes()).map_err(|_| "exact depth must pass")?;
        let innermost = (0..depth)
            .try_fold(decoded.root(), |value, _| value.as_array()?.first())
            .ok_or("missing nested value")?;
        assert_eq!(innermost.as_u64(), Some(0));
        let over_limit = format!("[{at_limit}]");
        assert_eq!(
            decode(over_limit.as_bytes()).err(),
            Some(DecodeError::InputLimitExceeded)
        );
        Ok(())
    }

    #[test]
    fn pulumi_preview_reports_quota_for_valid_export_with_ignored_padding()
    -> Result<(), DeclaredConfigPreviewError> {
        let mut input = String::from(r#"{"version":3,"deployment":{"resources":[]},"ignored":[0"#);
        input.extend(std::iter::repeat_n(",0", 4_090));
        let last_value_end = input.len();
        input.push_str("]}");
        let exact =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(input.as_bytes()))?;
        assert!(exact.is_empty());

        input.truncate(last_value_end);
        input.push_str(",0]}");
        let export =
            parse_pulumi_export(input.as_bytes()).map_err(DeclaredConfigPreviewError::Pulumi)?;
        assert!(export.resources().is_empty());
        assert_eq!(
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(input.as_bytes())),
            Err(DeclaredConfigPreviewError::InputLimitExceeded)
        );
        Ok(())
    }

    #[test]
    fn invalid_numbers_and_duplicate_fields_are_distinct() {
        let invalid: &[&[u8]] = &[b"01", b"1e+", b"1.", b"--1", b"[1,]", b"0\x0c"];
        for token in invalid {
            assert_eq!(decode(token).err(), Some(DecodeError::Malformed));
        }
        assert_eq!(
            decode(br#"{"meta":{"x":0.1,"\u0078":false}}"#).err(),
            Some(DecodeError::DuplicateField),
        );
    }
}

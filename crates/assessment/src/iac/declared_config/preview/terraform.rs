use super::{
    ConfigBudget, DeclaredConfigError, DeclaredConfigPreviewError, DeclaredConfigSource, Decoded,
    MAX_PREVIEW_DEPTH, UnknownReason,
};
use crate::iac::declared_config::{
    ConfigurationEvidence, DeclaredConfiguration, validate_resource_type_for_source,
};
use crate::iac::terraform_state::{TfInstanceKey, TfMode, TfResource};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::ops::{AddAssign, MulAssign, Shl, ShlAssign};

const MAX_SENSITIVITY_PATH_STEPS: usize = 128;

pub(super) struct IndexBudget<'a> {
    decoded: &'a Decoded,
    remaining: usize,
}

impl<'a> IndexBudget<'a> {
    pub(super) fn new(decoded: &'a Decoded) -> Self {
        Self {
            decoded,
            remaining: super::MAX_PREVIEW_VALUE_BYTES,
        }
    }

    pub(super) fn charge_deposed(
        &mut self,
        metadata: Option<&Value>,
    ) -> Result<(), DeclaredConfigPreviewError> {
        let Some(paths) = metadata.and_then(Value::as_array) else {
            return Ok(());
        };
        for step in paths.iter().filter_map(Value::as_array).flatten() {
            if step.get("type").and_then(Value::as_str) != Some("index") {
                continue;
            }
            if let Some(value) = step.get("value") {
                self.charge_index(value)?;
            }
        }
        Ok(())
    }

    fn charge_index(&mut self, value: &Value) -> Result<(), DeclaredConfigPreviewError> {
        let token = match value {
            Value::Number(_) => value,
            Value::Object(typed) if typed.get("type").and_then(Value::as_str) == Some("number") => {
                match typed.get("value") {
                    Some(Value::String(index)) => return self.charge(index.len()),
                    Some(number @ Value::Number(_)) => number,
                    Some(Value::Null)
                    | Some(Value::Bool(_))
                    | Some(Value::Array(_))
                    | Some(Value::Object(_))
                    | None => return Ok(()),
                }
            }
            Value::Null
            | Value::Bool(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => return Ok(()),
        };
        self.charge(
            self.decoded
                .number_token_bytes(token)
                .ok_or(DeclaredConfigPreviewError::MalformedSource)?,
        )
    }

    fn charge(&mut self, bytes: usize) -> Result<(), DeclaredConfigPreviewError> {
        self.remaining = self
            .remaining
            .checked_sub(bytes)
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        Ok(())
    }
}

#[derive(Default)]
struct Sensitivity<'a> {
    marked: bool,
    attributes: BTreeMap<&'a str, Sensitivity<'a>>,
    indices: BTreeMap<usize, Sensitivity<'a>>,
}

impl<'a> Sensitivity<'a> {
    fn insert_path(
        &mut self,
        indices: &mut IndexBudget<'_>,
        properties: &Map<String, Value>,
        path: &'a Value,
    ) -> Result<(), DeclaredConfigPreviewError> {
        let parts = path
            .as_array()
            .filter(|parts| !self.marked && parts.len() <= MAX_SENSITIVITY_PATH_STEPS)
            .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
        let Some((first, rest)) = parts.split_first() else {
            if !self.attributes.is_empty() {
                return Err(DeclaredConfigPreviewError::MalformedSource);
            }
            self.marked = true;
            return Ok(());
        };
        let PathStep::Attribute(parsed_first) = parse_step(indices, first)? else {
            return Err(DeclaredConfigPreviewError::MalformedSource);
        };
        let mut value = properties
            .get(parsed_first)
            .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
        let mut selected = self.attributes.entry(parsed_first).or_default();
        for step in rest {
            if selected.marked {
                return Err(DeclaredConfigPreviewError::MalformedSource);
            }
            match parse_step(indices, step)? {
                PathStep::Attribute(name) => {
                    value = value
                        .as_object()
                        .and_then(|object| object.get(name))
                        .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
                    selected = selected.attributes.entry(name).or_default();
                }
                PathStep::Index(index) => {
                    value = value
                        .as_array()
                        .and_then(|array| array.get(index))
                        .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
                    selected = selected.indices.entry(index).or_default();
                }
            }
        }
        if selected.marked || !selected.attributes.is_empty() || !selected.indices.is_empty() {
            return Err(DeclaredConfigPreviewError::MalformedSource);
        }
        selected.marked = true;
        Ok(())
    }
}

enum PathStep<'a> {
    Attribute(&'a str),
    Index(usize),
}

pub(super) fn matches_state_instance(
    decoded: &Decoded,
    instance: &Value,
    resource_type: &str,
    mode: TfMode,
    parsed: &TfResource,
) -> bool {
    let deposed = instance
        .get("deposed")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());
    if parsed.resource_type().as_str() != resource_type
        || parsed.mode() != mode
        || parsed.deposed().map(|key| key.as_str()) != deposed
    {
        return false;
    }
    match (instance.get("index_key"), parsed.instance_key()) {
        (None | Some(Value::Null), None) => true,
        (Some(index @ Value::Number(number)), Some(TfInstanceKey::Index(parsed_index))) => {
            !decoded.is_unsupported_number(index) && number.as_u64() == Some(*parsed_index)
        }
        (Some(Value::String(index)), Some(TfInstanceKey::Key(parsed_index))) => {
            index == parsed_index
        }
        _ => false,
    }
}

pub(super) fn normalize_configuration(
    indices: &mut IndexBudget<'_>,
    source: DeclaredConfigSource,
    resource_type: &str,
    properties: &Map<String, Value>,
    metadata: Option<&Value>,
) -> Result<DeclaredConfiguration, DeclaredConfigPreviewError> {
    let mut budget = ConfigBudget::new(indices.decoded, properties)?;
    let sensitivity = validate_sensitivity(indices, properties, metadata)?;
    if sensitivity.marked {
        budget
            .include_node(0)
            .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
    }
    for (key, value) in properties {
        charge_state_nodes(
            value,
            usize::from(sensitivity.marked),
            &mut budget,
            sensitivity.attributes.get(key.as_str()),
        )
        .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
    }
    validate_resource_type_for_source(resource_type, source)?;
    if properties
        .keys()
        .any(|key| key.chars().any(char::is_whitespace))
    {
        let mut paths = crate::try_vec_exact(
            properties.len(),
            DeclaredConfigError::ConfigurationLimitExceeded,
        )?;
        paths.extend(properties.keys().map(String::as_str));
        let compare =
            |a: &&str, b: &&str| a.split('.').map(str::trim).cmp(b.split('.').map(str::trim));
        paths.sort_unstable_by(compare);
        if paths.array_windows().any(|[a, b]| compare(a, b).is_eq()) {
            return Err(DeclaredConfigError::DuplicatePropertyPath.into());
        }
    }
    let mut retained = String::new();
    retained
        .try_reserve_exact(resource_type.len())
        .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
    retained.push_str(resource_type);
    Ok(DeclaredConfiguration {
        resource_type: retained,
        evidence: ConfigurationEvidence::StateOnly,
    })
}

fn validate_sensitivity<'a>(
    indices: &mut IndexBudget<'_>,
    properties: &Map<String, Value>,
    metadata: Option<&'a Value>,
) -> Result<Sensitivity<'a>, DeclaredConfigPreviewError> {
    let mut sensitivity = Sensitivity::default();
    if let Some(present_metadata) = metadata {
        let paths = present_metadata
            .as_array()
            .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
        for path in paths {
            sensitivity.insert_path(indices, properties, path)?;
        }
    }
    Ok(sensitivity)
}

fn parse_step<'a>(
    indices: &mut IndexBudget<'_>,
    value: &'a Value,
) -> Result<PathStep<'a>, DeclaredConfigPreviewError> {
    match value {
        Value::Object(step) if step.len() == 2 => {
            let kind = step.get("type").and_then(Value::as_str);
            let next_value = step.get("value");
            match (kind, next_value) {
                (Some("get_attr"), Some(Value::String(attribute))) if !attribute.is_empty() => {
                    Ok(PathStep::Attribute(attribute.as_str()))
                }
                (Some("index"), Some(present_value)) => parse_index(indices, present_value),
                (Some("get_attr"), _)
                | (Some("index"), _)
                | (Some(_), _)
                | (_, Some(_))
                | (None, None) => Err(DeclaredConfigPreviewError::MalformedSource),
            }
        }
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Object(_)
        | Value::Array(_) => Err(DeclaredConfigPreviewError::MalformedSource),
    }
}

fn parse_index<'a>(
    indices: &mut IndexBudget<'_>,
    value: &'a Value,
) -> Result<PathStep<'a>, DeclaredConfigPreviewError> {
    indices.charge_index(value)?;
    let key = match value {
        Value::Object(typed) => match (
            typed.get("type").and_then(Value::as_str),
            typed.get("value"),
        ) {
            (Some("string"), Some(Value::String(key))) => return Ok(PathStep::Attribute(key)),
            (Some("number"), Some(Value::String(index))) => {
                return parse_cty_index(index)
                    .map(PathStep::Index)
                    .ok_or(DeclaredConfigPreviewError::MalformedSource);
            }
            (Some("number"), Some(index @ Value::Number(_))) => index,
            _ => return Err(DeclaredConfigPreviewError::MalformedSource),
        },
        Value::String(key) => return Ok(PathStep::Attribute(key)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => value,
    };
    if indices.decoded.is_unsupported_number(key) {
        return Err(DeclaredConfigPreviewError::MalformedSource);
    }
    key.as_u64()
        .and_then(|index| usize::try_from(index).ok())
        .or_else(|| {
            let Value::Number(number) = key else {
                return None;
            };
            parse_cty_index(&number.to_string())
        })
        .map(PathStep::Index)
        .ok_or(DeclaredConfigPreviewError::MalformedSource)
}

struct MantissaScan {
    fractional_digits: usize,
    digit_count: usize,
    seen_dot: bool,
    first_nonzero: Option<usize>,
    trailing_zeros: usize,
}

impl MantissaScan {
    fn new() -> Self {
        Self {
            fractional_digits: 0,
            digit_count: 0,
            seen_dot: false,
            first_nonzero: None,
            trailing_zeros: 0,
        }
    }

    fn push_digit(&mut self, byte: u8) -> Option<()> {
        self.digit_count = self.digit_count.checked_add(1)?;
        if self.seen_dot {
            self.fractional_digits = self.fractional_digits.checked_add(1)?;
        }
        if self.first_nonzero.is_none() && byte != b'0' {
            self.first_nonzero = self.digit_count.checked_sub(1);
        }
        self.trailing_zeros = count_trailing_zero(byte, self.trailing_zeros)?;
        Some(())
    }
}

fn count_trailing_zero(byte: u8, trailing_zeros: usize) -> Option<usize> {
    if byte == b'0' {
        trailing_zeros.checked_add(1)
    } else {
        Some(0)
    }
}

fn parse_cty_index(token: &str) -> Option<usize> {
    let unsigned = match token.strip_prefix(['-', '+']) {
        Some(stripped) => stripped,
        None => token,
    };
    let split = match unsigned.find(['e', 'E', 'p', 'P']) {
        Some(index) => index,
        None => unsigned.len(),
    };
    let (mantissa, suffix) = unsigned.split_at(split);
    let exponent = if suffix.is_empty() {
        0
    } else {
        suffix.get(1..)?.parse::<i64>().ok()?
    };
    let binary = suffix.starts_with(['p', 'P']);
    let mut scan = MantissaScan::new();
    for byte in mantissa.bytes() {
        match byte {
            b'.' if !scan.seen_dot => scan.seen_dot = true,
            b'0'..=b'9' => scan.push_digit(byte)?,
            _ => return None,
        }
    }
    if scan.digit_count == 0 {
        return None;
    }
    let Some(present_first_nonzero) = scan.first_nonzero else {
        return Some(0);
    };
    let magnitude = if binary {
        parse_binary_index(
            mantissa,
            scan.digit_count,
            scan.trailing_zeros,
            scan.fractional_digits,
            exponent,
        )?
    } else {
        let shift = exponent.checked_sub(i64::try_from(scan.fractional_digits).ok()?)?;
        parse_decimal_index(
            mantissa,
            scan.digit_count,
            present_first_nonzero,
            scan.trailing_zeros,
            shift,
        )?
    };
    if token.starts_with('-') && magnitude != 0 {
        None
    } else {
        Some(magnitude)
    }
}

fn parse_decimal_index(
    mantissa: &str,
    digit_count: usize,
    first_nonzero: usize,
    trailing_zeros: usize,
    shift: i64,
) -> Option<usize> {
    let (retained_digits, inner_shift) = if shift < 0 {
        let removed = usize::try_from(shift.unsigned_abs())
            .ok()?
            .min(trailing_zeros);
        (
            digit_count.checked_sub(removed)?,
            shift.checked_add(i64::try_from(removed).ok()?)?,
        )
    } else {
        (digit_count, shift)
    };
    if inner_shift < 0 {
        return None;
    }
    let mut value = 0_usize;
    let mut position = 0_usize;
    for byte in mantissa.bytes().filter(u8::is_ascii_digit) {
        if position >= retained_digits {
            break;
        }
        if position >= first_nonzero {
            value = value
                .checked_mul(10)?
                .checked_add(usize::from(byte.checked_sub(b'0')?))?;
        }
        position = position.checked_add(1)?;
    }
    if inner_shift > 0 {
        let converted_shift = usize::try_from(inner_shift).ok()?;
        if converted_shift >= usize::try_from(usize::BITS).ok()? {
            return None;
        }
        for _ in 0..converted_shift {
            value = value.checked_mul(10)?;
        }
    }
    Some(value)
}

fn parse_binary_index(
    mantissa: &str,
    digit_count: usize,
    trailing_zeros: usize,
    fractional_digits: usize,
    exponent: i64,
) -> Option<usize> {
    use num_bigint::BigUint;

    let removed_zeros = fractional_digits.min(trailing_zeros);
    let retained_digits = digit_count.checked_sub(removed_zeros)?;
    let fractional_power = fractional_digits.checked_sub(removed_zeros)?;
    let shift = exponent.checked_sub(i64::try_from(fractional_power).ok()?)?;
    if (fractional_power != 0 && shift < 0) || shift >= i64::from(usize::BITS) {
        return None;
    }
    let mut significand = BigUint::from(0_u8);
    let mut chunk = 0_u64;
    let mut chunk_digits = 0_u32;
    let mut started = false;
    for byte in mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .take(retained_digits)
    {
        if !started && byte == b'0' {
            continue;
        }
        started = true;
        chunk = chunk
            .checked_mul(10)?
            .checked_add(u64::from(byte.checked_sub(b'0')?))?;
        chunk_digits = chunk_digits.checked_add(1)?;
        if chunk_digits == 9 {
            significand.mul_assign(1_000_000_000_u64);
            significand.add_assign(chunk);
            chunk = 0;
            chunk_digits = 0;
        }
    }
    if chunk_digits > 0 {
        significand.mul_assign(10_u64.checked_pow(chunk_digits)?);
        significand.add_assign(chunk);
    }
    exact_binary_index(significand, u32::try_from(fractional_power).ok()?, shift)
}

fn exact_binary_index(
    significand: num_bigint::BigUint,
    fractional_power: u32,
    shift: i64,
) -> Option<usize> {
    use num_bigint::BigUint;
    use num_integer::Integer;

    let denominator = BigUint::from(5_u8).pow(fractional_power);
    let (mut inner_significand, remainder) = significand.div_rem(&denominator);
    if !remainder.eq(&BigUint::from(0_u8)) {
        return None;
    }
    if shift >= 0 {
        let converted_shift = u32::try_from(shift).ok()?;
        if converted_shift >= usize::BITS
            || inner_significand
                .bits()
                .checked_add(u64::from(converted_shift))?
                > u64::from(usize::BITS)
        {
            return None;
        }
        inner_significand.shl_assign(converted_shift);
    } else {
        let converted_shift = u32::try_from(shift.unsigned_abs()).ok()?;
        if u64::from(converted_shift) > inner_significand.bits() {
            return None;
        }
        let divisor = BigUint::from(1_u8).shl(converted_shift);
        let (quotient, next_remainder) = inner_significand.div_rem(&divisor);
        if !next_remainder.eq(&BigUint::from(0_u8)) {
            return None;
        }
        inner_significand = quotient;
    }
    usize::try_from(&inner_significand).ok()
}

fn charge_state_nodes<'a>(
    value: &'a Value,
    depth: usize,
    budget: &mut ConfigBudget,
    sensitivity: Option<&'a Sensitivity<'a>>,
) -> Result<(), UnknownReason> {
    let mut pending = vec![(value, depth, sensitivity)];
    while let Some((current, current_depth, current_sensitivity)) = pending.pop() {
        charge_state_node(
            &mut pending,
            current,
            current_depth,
            current_sensitivity,
            budget,
        )?;
    }
    Ok(())
}

fn charge_state_node<'a>(
    pending: &mut Vec<(&'a Value, usize, Option<&'a Sensitivity<'a>>)>,
    value: &'a Value,
    depth: usize,
    sensitivity: Option<&'a Sensitivity<'a>>,
    budget: &mut ConfigBudget,
) -> Result<(), UnknownReason> {
    budget.include_node(0)?;
    if depth >= MAX_PREVIEW_DEPTH {
        return Ok(());
    }
    let inner_depth = depth.saturating_add(1);
    if sensitivity.is_some_and(|selected| selected.marked) {
        pending.push((value, inner_depth, None));
        return Ok(());
    }
    match value {
        Value::Object(values) => {
            for (key, matched_value) in values.iter().rev() {
                let child = sensitivity.and_then(|selected| selected.attributes.get(key.as_str()));
                pending.push((matched_value, inner_depth, child));
            }
        }
        Value::Array(values) => {
            for (index, matched_value) in values.iter().enumerate().rev() {
                let child = sensitivity.and_then(|selected| selected.indices.get(&index));
                pending.push((matched_value, inner_depth, child));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{
        DeclaredConfigError, DeclaredConfigPreviewError, DeclaredConfigPreviewInput, TfStateError,
        preview_declared_configurations,
    };
    use crate::iac::declared_config::{
        DeclaredConfigSource, DeclaredPropertyValue, DeclaredValue, RawValue, UnknownReason,
        normalize_declared_configuration_for_source,
    };
    use serde_json::{Map, Value};
    use std::collections::BTreeMap;

    #[test]
    fn cty_index_strings_require_exact_integral_usize_values() {
        for (token, expected) in [
            ("1e0", Some(1)),
            ("+1", Some(1)),
            ("-0", Some(0)),
            ("-1", None),
            ("1.0", Some(1)),
            ("1.20e1", Some(12)),
            ("1e+0", Some(1)),
            (".5p1", Some(1)),
            ("2p-1", Some(1)),
            ("0.5p1", Some(1)),
            ("0e9223372036854775807", Some(0)),
            ("1.5", None),
            ("1.00000000000000000000000000000000000000000000000001", None),
            ("1p-1", None),
            ("1e-1000000", None),
            ("1e1000000", None),
            ("18446744073709551616", None),
            ("1e", None),
            ("1.2.3", None),
            ("1e999999999999999999999999999999", None),
        ] {
            assert_eq!(super::parse_cty_index(token), expected, "{token}");
        }
    }

    #[test]
    fn sensitivity_indices_obey_the_wire_budget_before_conversion() {
        let limit = super::super::MAX_PREVIEW_VALUE_BYTES;
        for (index, accepted) in [limit, limit + 1].into_iter().flat_map(|length| {
            [
                format!(r#""1.{}p0""#, "0".repeat(length - 4)),
                format!("1e{}", "0".repeat(length - 2)),
            ]
            .map(|token| (token, length == limit))
        }) {
            let path = format!(
                r#", "sensitive_attributes":[[{{"type":"get_attr","value":"list"}},{{"type":"index","value":{{"type":"number","value":{index}}}}},{{"type":"get_attr","value":"selected"}}]]"#,
            );
            let document = state(r#"{"list":[{},{"selected":true}]}"#, &path);
            for source in STATE_INPUTS {
                let result = preview_declared_configurations(source(document.as_bytes()));
                if accepted {
                    assert_eq!(result.map(|rows| rows.len()), Ok(1));
                    let misplaced = state(r#"{"list":[{"selected":true},{}]}"#, &path);
                    assert_eq!(
                        preview_declared_configurations(source(misplaced.as_bytes())),
                        Err(DeclaredConfigPreviewError::MalformedSource),
                    );
                } else {
                    assert_eq!(
                        result,
                        Err(DeclaredConfigPreviewError::Configuration(
                            DeclaredConfigError::ConfigurationLimitExceeded,
                        ))
                    );
                }
            }
        }
        assert_eq!(
            super::parse_cty_index(&format!("1.{}1p0", "0".repeat(limit))),
            None
        );
        assert_eq!(super::parse_cty_index("0.125p3"), Some(1));
    }

    #[test]
    fn raw_json_index_bytes_on_deposed_rows_share_the_live_budget() {
        let document = |bytes: usize| {
            let zeros = "0".repeat(bytes - 2);
            format!(
                r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[
                    {{"index_key":0,"deposed":"deadbeef","attributes":{{"old":[false,true]}},"sensitive_attributes":[[{{"type":"get_attr","value":"old"}},{{"type":"index","value":1e{zeros}}}]]}},
                    {{"index_key":0,"attributes":{{"live":[false,true]}},"sensitive_attributes":[[{{"type":"get_attr","value":"live"}},{{"type":"index","value":{{"type":"number","value":"1"}}}}]]}}
                ]}}]}}"#,
            )
        };
        let limit = super::super::MAX_PREVIEW_VALUE_BYTES;
        let exact = document(limit - 1);
        let oversized = document(limit);
        for source in STATE_INPUTS {
            assert_eq!(
                preview_declared_configurations(source(oversized.as_bytes())),
                Err(DeclaredConfigPreviewError::Configuration(
                    DeclaredConfigError::ConfigurationLimitExceeded,
                )),
            );
            let rows = preview_declared_configurations(source(exact.as_bytes()))
                .expect("one live row at the document limit");
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].declaration_id(), "aws_s3_bucket.bucket[0]");
        }
    }

    #[test]
    fn numeric_index_budget_is_shared_across_instances_and_resets_per_document() {
        let half = super::super::MAX_PREVIEW_VALUE_BYTES / 2;
        let instance = |key: usize, length: usize| {
            let zeros = "0".repeat(length - 4);
            format!(
                r#"{{"index_key":{key},"attributes":{{"list":[false,true]}},"sensitive_attributes":[[{{"type":"get_attr","value":"list"}},{{"type":"index","value":{{"type":"number","value":"1.{zeros}p0"}}}}]]}}"#,
            )
        };
        let document = |length| {
            let first = instance(0, half);
            let second = instance(1, length);
            format!(
                r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{first},{second}]}}]}}"#,
            )
        };
        let exact = document(half);
        let oversized = document(half + 1);
        for source in STATE_INPUTS {
            let preview = |bytes| preview_declared_configurations(source(bytes));
            assert_eq!(preview(exact.as_bytes()).map(|rows| rows.len()), Ok(2));
            assert_eq!(
                preview(oversized.as_bytes()),
                Err(DeclaredConfigPreviewError::Configuration(
                    DeclaredConfigError::ConfigurationLimitExceeded,
                )),
            );
            assert_eq!(preview(exact.as_bytes()).map(|rows| rows.len()), Ok(2));
        }
    }

    #[test]
    fn sensitivity_indices_accept_cty_numbers_and_preserve_string_keys()
    -> Result<(), DeclaredConfigPreviewError> {
        let attributes = r#"{"list":[{}, {"selected":true}],"object":{"1":{"selected":true}}}"#;
        let cases = [
            ("list", r#"{"type":"number","value":"1e0"}"#),
            ("list", r#"{"type":"number","value":"1.0"}"#),
            ("list", r#"{"type":"number","value":"2p-1"}"#),
            ("list", "1.0"),
            ("list", "1e0"),
            ("object", r#"{"type":"string","value":"1"}"#),
        ];
        for source in STATE_INPUTS {
            for (property, index) in cases {
                let path = format!(
                    r#"[[{{"type":"get_attr","value":"{property}"}},{{"type":"index","value":{index}}},{{"type":"get_attr","value":"selected"}}]]"#,
                );
                let document = state(attributes, &format!(r#", "sensitive_attributes":{path}"#));
                let previews = preview_declared_configurations(source(document.as_bytes()))?;
                assert_eq!(previews.len(), 1);
                assert_eq!(previews[0].declaration_id(), "aws_s3_bucket.bucket");
            }
        }
        Ok(())
    }

    const STATE_INPUTS: [for<'a> fn(&'a [u8]) -> DeclaredConfigPreviewInput<'a>; 2] = [
        |bytes| DeclaredConfigPreviewInput::Terraform(bytes),
        |bytes| DeclaredConfigPreviewInput::OpenTofu(bytes),
    ];
    const STATE_UNKNOWN: DeclaredPropertyValue<'static> =
        DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression);

    fn state(attributes: &str, instance_fields: &str) -> String {
        format!(
            r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{{"id":"bucket-1","attributes":{attributes}{instance_fields}}}]}}]}}"#,
        )
    }

    #[test]
    fn state_previews_pair_live_attribute_names_with_addresses_in_input_order()
    -> Result<(), DeclaredConfigPreviewError> {
        let bytes = br#"{
            "version":4,"serial":7,"lineage":"L","resources":[{
                "mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws",
                "instances":[
                    {"index_key":9,"attributes":{"id":"first","first_only":false}},
                    {"index_key":2,"deposed":"deadbeef","attributes_flat":{"id":"old"}},
                    {"index_key":2,"attributes":{"id":"new","second_only":true}}
                ]
            }]
        }"#;
        for source in STATE_INPUTS {
            let previews = preview_declared_configurations(source(bytes))?;
            assert_eq!(previews.len(), 2);
            for (preview, (address, present, absent)) in previews.iter().zip([
                ("aws_s3_bucket.bucket[9]", "first_only", "second_only"),
                ("aws_s3_bucket.bucket[2]", "second_only", "first_only"),
            ]) {
                assert_eq!(preview.declaration_id(), address);
                assert_eq!(preview.configuration().property(present), Ok(STATE_UNKNOWN));
                assert_eq!(preview.configuration().property(absent), Ok(STATE_UNKNOWN));
            }
        }
        Ok(())
    }

    #[test]
    fn state_only_attributes_are_unknown_including_computed_values_and_null()
    -> Result<(), DeclaredConfigPreviewError> {
        let baseline = state(r#"{"baseline":true}"#, "");
        let current = state(
            r#"{"id":"bucket-1","arn":"arn:aws:s3:::bucket-1","nullable":null,"enabled":true,"count":0,"overflow":1e400,"list":[1],"object":{"key":false},"secret":"hidden"}"#,
            r#", "sensitive_attributes":[[{"type":"get_attr","value":"secret"}],[{"type":"get_attr","value":"list"},{"type":"index","value":0}],[{"type":"get_attr","value":"object"},{"type":"index","value":"key"}]]"#,
        );
        for source in STATE_INPUTS {
            let accepted = preview_declared_configurations(source(baseline.as_bytes()))?;
            let [prior] = accepted.as_ref() else {
                return Err(DeclaredConfigPreviewError::MalformedSource);
            };
            assert_eq!(
                prior.configuration().property("baseline"),
                Ok(STATE_UNKNOWN)
            );
            for property in ["arn", "nullable"] {
                assert_eq!(prior.configuration().property(property), Ok(STATE_UNKNOWN));
            }
            assert_eq!(
                preview_declared_configurations(source(baseline.as_bytes())).as_ref(),
                Ok(&accepted)
            );
            let previews = preview_declared_configurations(source(current.as_bytes()))?;
            let [preview] = previews.as_ref() else {
                return Err(DeclaredConfigPreviewError::MalformedSource);
            };
            assert_eq!(preview.declaration_id(), "aws_s3_bucket.bucket");
            let configuration = preview.configuration();
            assert_eq!(configuration.resource_type(), "aws_s3_bucket");
            for property in [
                "id", "arn", "nullable", "enabled", "count", "overflow", "list", "object", "secret",
            ] {
                assert_eq!(
                    configuration.property(property),
                    Ok(STATE_UNKNOWN),
                    "{property}"
                );
            }
            for property in ["baseline", "omitted"] {
                assert_eq!(configuration.property(property), Ok(STATE_UNKNOWN));
            }
            assert_eq!(
                preview_declared_configurations(source(baseline.as_bytes())),
                Ok(accepted)
            );
        }
        Ok(())
    }

    #[test]
    fn explicit_raw_configuration_still_distinguishes_known_null_and_omitted()
    -> Result<(), DeclaredConfigError> {
        for source in [
            DeclaredConfigSource::Terraform,
            DeclaredConfigSource::OpenTofu,
        ] {
            let configuration = normalize_declared_configuration_for_source(
                source,
                "aws_s3_bucket",
                BTreeMap::from([
                    (String::from("enabled"), RawValue::boolean(true)),
                    (String::from("nullable"), RawValue::null()),
                ]),
            )?;
            assert_eq!(
                configuration.property("enabled"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
            );
            assert_eq!(
                configuration.property("nullable"),
                Ok(DeclaredPropertyValue::ExplicitNull)
            );
            assert_eq!(
                configuration.property("omitted"),
                Ok(DeclaredPropertyValue::Absent)
            );
        }
        Ok(())
    }

    #[test]
    fn malformed_sensitivity_is_rejected_even_when_all_state_values_are_unknown()
    -> Result<(), DeclaredConfigPreviewError> {
        let attributes = r#"{"list":[{"secret":"hidden"}]}"#;
        let valid = state(
            attributes,
            r#", "sensitive_attributes":[[{"type":"get_attr","value":"list"},{"type":"index","value":0},{"type":"get_attr","value":"secret"}]]"#,
        );
        let malformed_number = state(
            attributes,
            r#", "sensitive_attributes":[[{"type":"get_attr","value":"list"},{"type":"index","value":{"type":"number","value":"1e"}}]]"#,
        );
        let bytes = malformed_number.as_bytes();
        assert_eq!(
            preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(bytes)),
            Err(DeclaredConfigPreviewError::Terraform(
                TfStateError::MalformedState
            )),
        );
        assert_eq!(
            preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(bytes)),
            Err(DeclaredConfigPreviewError::OpenTofu(
                TfStateError::MalformedState
            )),
        );
        for source in STATE_INPUTS {
            let accepted = preview_declared_configurations(source(valid.as_bytes()))?;
            for invalid in [
                r#"null"#,
                r#"[[{"type":"get_attr","value":"missing"}]]"#,
                r#"[[{"type":"get_attr","value":"list"},{"type":"index","value":1}]]"#,
                r#"[[{"type":"get_attr","value":"list"},{"type":"index","value":1e-400}]]"#,
                r#"[[{"type":"get_attr","value":"list"},{"type":"index","value":{"type":"number","value":"1.5"}}]]"#,
                r#"[[{"type":"get_attr","value":"list"},{"type":"index","value":{"type":"number","value":"1e1000000"}}]]"#,
                r#"[[{"type":"get_attr","value":"list"},{"type":"index","value":{"type":"number","value":"18446744073709551616"}}]]"#,
                r#"[[{"type":"get_attr","value":"list"}],[{"type":"get_attr","value":"list"}]]"#,
                r#"[[{"type":"get_attr","value":"list"}],[{"type":"get_attr","value":"list"},{"type":"index","value":0}]]"#,
                r#"[[{"type":"get_attr","value":"list"},{"type":"index","value":0}],[{"type":"get_attr","value":"list"}]]"#,
                r#"[[],[]]"#,
                r#"[[],[{"type":"get_attr","value":"list"}]]"#,
                r#"[[{"type":"get_attr","value":"list"}],[]]"#,
            ] {
                let malformed = state(
                    attributes,
                    &format!(r#", "sensitive_attributes":{invalid}"#),
                );
                assert_eq!(
                    preview_declared_configurations(source(malformed.as_bytes())),
                    Err(DeclaredConfigPreviewError::MalformedSource),
                    "{invalid}"
                );
            }
            assert_eq!(
                preview_declared_configurations(source(valid.as_bytes())),
                Ok(accepted)
            );
        }
        Ok(())
    }

    #[test]
    fn discarded_state_payload_still_counts_against_the_byte_quota()
    -> Result<(), DeclaredConfigPreviewError> {
        for (bytes, fits) in [(16_380, true), (16_381, false)] {
            let attributes = format!(r#"{{"deep":[[[[[[[["{}"]]]]]]]]}}"#, "x".repeat(bytes),);
            let document = state(&attributes, "");
            for source in STATE_INPUTS {
                let result = preview_declared_configurations(source(document.as_bytes()));
                if fits {
                    let previews = result?;
                    let [preview] = previews.as_ref() else {
                        return Err(DeclaredConfigPreviewError::MalformedSource);
                    };
                    assert_eq!(preview.configuration().property("deep"), Ok(STATE_UNKNOWN));
                } else {
                    assert_eq!(
                        result,
                        Err(DeclaredConfigError::ConfigurationLimitExceeded.into())
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn discarded_state_payload_and_sensitivity_still_count_against_the_node_quota()
    -> Result<(), DeclaredConfigPreviewError> {
        for (children, fits) in [(3_837, true), (3_838, false)] {
            let attributes = Map::from_iter(
                (0..128)
                    .map(|index| (format!("p{index}"), Value::Bool(true)))
                    .chain([(
                        String::from("payload"),
                        Value::Array(vec![Value::Null; children]),
                    )]),
            );
            let document = state(
                &Value::Object(attributes).to_string(),
                r#", "sensitive_attributes":[[{"type":"get_attr","value":"payload"},{"type":"index","value":0}]]"#,
            );
            for source in STATE_INPUTS {
                let result = preview_declared_configurations(source(document.as_bytes()));
                if fits {
                    let previews = result?;
                    let [preview] = previews.as_ref() else {
                        return Err(DeclaredConfigPreviewError::MalformedSource);
                    };
                    assert_eq!(
                        preview.configuration().property("payload"),
                        Ok(STATE_UNKNOWN)
                    );
                    assert_eq!(preview.configuration().property("p127"), Ok(STATE_UNKNOWN));
                } else {
                    assert_eq!(
                        result,
                        Err(DeclaredConfigError::ConfigurationLimitExceeded.into())
                    );
                }
            }
        }
        Ok(())
    }
}

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter, Write as FmtWrite};

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::pulumi_export;
use thiserror::Error;

pub mod decision;
pub mod preview;

pub use decision::UnknownReason;
pub use preview::{
    DeclaredConfigPreview, DeclaredConfigPreviewError, DeclaredConfigPreviewInput,
    DeclaredIdentity, DeclaredIdentityAuthority, DeclaredPhysicalId,
    preview_declared_configurations,
};

pub type ConfiguredValue = decision::ConfiguredValue<DeclaredValue>;

type RawValueKind = decision::RawValueKind<
    DeclaredValue,
    Box<[RawValue]>,
    BTreeMap<String, RawValue>,
    Box<RawValue>,
>;

type DeclaredValueDispatch = decision::ValueDispatch<
    DeclaredValue,
    Box<[RawValue]>,
    BTreeMap<String, RawValue>,
    Box<RawValue>,
>;

#[cfg(kani)]
mod kani_proofs;
#[cfg(kani)]
mod proofs;

const MAX_NESTING: usize = 8;
const MAX_TERRAFORM_EXPRESSION_FRAMES: usize = 64;
const MAX_NORMALIZED_NODES: usize = 4096;
const MAX_VALUE_BYTES: usize = 16 * 1024;
const MAX_PROPERTY_PATH_BYTES: usize = 4096;
const MAX_PROPERTY_PATH_SEGMENTS: u8 = 64;
const MAX_RESOURCE_TYPE_BYTES: usize = 1024;
const MAX_INGEST_RESOURCE_TYPE_BYTES: usize = 256;
#[cfg(test)]
const MAX_PULUMI_RESOURCE_TYPE_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredConfigSource {
    CloudFormation,
    Cdk,
    Terraform,
    OpenTofu,
    Pulumi,
    PulumiCustom,
    PulumiComponent,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, PartialEq)]
pub struct RawValue {
    kind: RawValueKind,
    depth: usize,
    nodes: usize,
    bytes: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl RawValue {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result.kind == RawValueKind::Null,))]
    #[must_use]
    pub fn null() -> Self {
        Self::leaf(RawValueKind::Null, 0)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.kind == RawValueKind::Scalar(DeclaredValue::Boolean(value)),
    ))]
    #[must_use]
    pub fn boolean(value: bool) -> Self {
        Self::leaf(RawValueKind::Scalar(DeclaredValue::Boolean(value)), 0)
    }

    #[must_use]
    pub fn number(value: serde_json::Number) -> Self {
        let Some(bytes) = number_byte_len(&value) else {
            return Self::invalid(UnknownReason::ValueLimitExceeded);
        };
        Self::leaf(RawValueKind::Scalar(DeclaredValue::Number(value)), bytes)
    }

    #[must_use]
    pub fn string(mut value: String) -> Self {
        let bytes = value.len();
        if bytes > MAX_VALUE_BYTES || !compact_string_capacity(&mut value) {
            return Self::invalid(UnknownReason::ValueLimitExceeded);
        }
        Self::leaf(RawValueKind::Scalar(DeclaredValue::String(value)), bytes)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.kind == RawValueKind::UnresolvedExpression(reason),
    ))]
    #[must_use]
    pub fn unresolved_expression(reason: UnknownReason) -> Self {
        Self::leaf(RawValueKind::UnresolvedExpression(reason), 0)
    }

    #[must_use]
    pub fn from_terraform_expression(expression: &str) -> Self {
        Self::terraform_expression(expression)
    }

    #[must_use]
    pub fn from_cloudformation_literal(value: String) -> Self {
        if value.len() > MAX_VALUE_BYTES {
            return Self::invalid(UnknownReason::ValueLimitExceeded);
        }
        if value.starts_with("{{resolve:") {
            Self::cloudformation_dynamic_reference(&value)
        } else {
            Self::string(value)
        }
    }

    #[must_use]
    pub fn from_cloudformation_dynamic_reference(reference: &str) -> Self {
        Self::cloudformation_dynamic_reference(reference)
    }

    #[must_use]
    pub fn terraform_expression(expression: &str) -> Self {
        if expression.len() > MAX_VALUE_BYTES {
            return Self::invalid(UnknownReason::ValueLimitExceeded);
        }
        match validate_terraform_expression_encoding(expression) {
            Ok(()) => Self::leaf(
                RawValueKind::UnresolvedExpression(UnknownReason::UnsupportedExpression),
                0,
            ),
            Err(reason) => Self::invalid(reason),
        }
    }

    #[must_use]
    pub fn cloudformation_dynamic_reference(reference: &str) -> Self {
        if reference.len() > MAX_VALUE_BYTES {
            return Self::invalid(UnknownReason::ValueLimitExceeded);
        }
        if valid_cloudformation_dynamic_reference(reference) {
            Self::leaf(
                RawValueKind::UnresolvedExpression(UnknownReason::UnsupportedExpression),
                0,
            )
        } else {
            Self::invalid(UnknownReason::InvalidDeclaration)
        }
    }

    #[must_use]
    pub fn array(values: Box<[RawValue]>) -> Self {
        Self::bounded_aggregate(RawValueKind::Array(values))
    }

    pub fn array_from_iter(values: impl IntoIterator<Item = RawValue>) -> Self {
        let mut bounded = Vec::new();
        let mut budget = RawAggregateBudget::new();
        for value in values {
            if let Err(reason) = budget.include(&value, 0) {
                return Self::invalid(reason);
            }
            if bounded.try_reserve(1).is_err() {
                return Self::invalid(UnknownReason::ValueLimitExceeded);
            }
            bounded.push(value);
        }
        budget.finish(RawValueKind::Array(bounded.into_boxed_slice()))
    }

    #[must_use]
    pub fn object(values: BTreeMap<String, RawValue>) -> Self {
        let mut budget = RawAggregateBudget::new();
        let result = values
            .iter()
            .try_for_each(|(key, value)| budget.include(value, key.len()));
        if let Err(reason) = result {
            return Self::invalid(reason);
        }
        if !values.keys().any(|key| key.capacity() > key.len()) {
            return budget.finish(RawValueKind::Object(values));
        }
        let mut compacted = BTreeMap::new();
        for (mut key, value) in values {
            if !compact_string_capacity(&mut key) {
                return Self::invalid(UnknownReason::ValueLimitExceeded);
            }
            compacted.insert(key, value);
        }
        budget.finish(RawValueKind::Object(compacted))
    }

    #[must_use]
    pub fn sensitive(value: Box<RawValue>) -> Self {
        Self::bounded_aggregate(RawValueKind::Sensitive(value))
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.kind == RawValueKind::UnsupportedExpression,
    ))]
    #[must_use]
    pub fn unsupported_expression() -> Self {
        Self::leaf(RawValueKind::UnsupportedExpression, 0)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result.kind == kind,))]
    fn leaf(kind: RawValueKind, bytes: usize) -> Self {
        Self {
            kind,
            depth: 0,
            nodes: 1,
            bytes,
        }
    }

    fn invalid(reason: UnknownReason) -> Self {
        Self {
            kind: RawValueKind::Invalid(reason),
            depth: 0,
            nodes: 1,
            bytes: 0,
        }
    }

    fn bounded_aggregate(kind: RawValueKind) -> Self {
        let mut budget = RawAggregateBudget::new();
        let result = match &kind {
            RawValueKind::Array(values) => {
                values.iter().try_for_each(|value| budget.include(value, 0))
            }
            RawValueKind::Object(values) => values
                .iter()
                .try_for_each(|(key, value)| budget.include(value, key.len())),
            RawValueKind::Sensitive(value) => budget.include(value, 0),
            RawValueKind::Null
            | RawValueKind::Scalar(_)
            | RawValueKind::UnsupportedExpression
            | RawValueKind::UnresolvedExpression(_)
            | RawValueKind::Invalid(_) => Err(UnknownReason::ValueLimitExceeded),
        };
        match result {
            Ok(()) => budget.finish(kind),
            Err(reason) => Self::invalid(reason),
        }
    }
}

struct RawAggregateBudget {
    depth: usize,
    nodes: usize,
    bytes: usize,
}

impl RawAggregateBudget {
    fn new() -> Self {
        Self {
            depth: 0,
            nodes: 1,
            bytes: 0,
        }
    }

    fn include(&mut self, value: &RawValue, key_bytes: usize) -> Result<(), UnknownReason> {
        self.nodes = self.nodes.saturating_add(value.nodes);
        self.bytes = self
            .bytes
            .saturating_add(key_bytes)
            .saturating_add(value.bytes);
        self.depth = self.depth.max(value.depth.saturating_add(1));
        if self.nodes > MAX_NORMALIZED_NODES || self.bytes > MAX_VALUE_BYTES {
            return Err(UnknownReason::ValueLimitExceeded);
        }
        if self.depth >= MAX_NESTING {
            return Err(UnknownReason::NestingLimitExceeded);
        }
        if let RawValueKind::Invalid(reason) = &value.kind {
            return Err(UnknownReason::InvalidDeclaration);
        }
        Ok(())
    }

    fn finish(self, kind: RawValueKind) -> RawValue {
        RawValue {
            kind,
            depth: self.depth,
            nodes: self.nodes,
            bytes: self.bytes,
        }
    }
}

impl Debug for RawValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match &self.kind {
            RawValueKind::Null => formatter.write_str("Null"),
            RawValueKind::Scalar(value) => Debug::fmt(value, formatter),
            RawValueKind::Array(values) => formatter.debug_tuple("Array").field(values).finish(),
            RawValueKind::Object(values) => formatter.debug_tuple("Object").field(values).finish(),
            RawValueKind::Sensitive(_) => formatter.write_str("Sensitive([REDACTED])"),
            RawValueKind::UnsupportedExpression => formatter.write_str("UnsupportedExpression"),
            RawValueKind::UnresolvedExpression(_) => formatter.write_str("UnresolvedExpression"),
            RawValueKind::Invalid(_) => formatter.write_str("Invalid"),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq)]
pub enum RawProperty {
    Absent,
    Present(RawValue),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, PartialEq, Eq)]
pub enum DeclaredValue {
    Null,
    Boolean(bool),
    Number(serde_json::Number),
    String(String),
    Array(Box<[ConfiguredValue]>),
    Object(BTreeMap<String, ConfiguredValue>),
    Sensitive,
    SensitiveNull,
}

impl Debug for DeclaredValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => formatter.write_str("Null"),
            Self::Boolean(value) => formatter.debug_tuple("Boolean").field(value).finish(),
            Self::Number(value) => formatter.debug_tuple("Number").field(value).finish(),
            Self::String(value) => formatter.debug_tuple("String").field(value).finish(),
            Self::Array(values) => formatter.debug_tuple("Array").field(values).finish(),
            Self::Object(values) => formatter.debug_tuple("Object").field(values).finish(),
            Self::Sensitive => formatter.write_str("Sensitive([REDACTED])"),
            Self::SensitiveNull => formatter.write_str("SensitiveNull"),
        }
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum DeclaredConfigError {
    #[error("resource type is empty")]
    EmptyResourceType,
    #[error("resource type exceeds the configured size limit")]
    ResourceTypeTooLong,
    #[error("resource type contains characters outside the supported type grammar")]
    InvalidResourceType,
    #[error("property path is empty or contains an empty segment")]
    InvalidPropertyPath,
    #[error("property path exceeds the configured size limit")]
    PropertyPathTooLong,
    #[error("property path occurs more than once after normalization")]
    DuplicatePropertyPath,
    #[error("configuration exceeds the configured property limit")]
    TooManyProperties,
    #[error("configuration exceeds the configured value limit")]
    ConfigurationLimitExceeded,
}

record! {
    #[derive(Clone, Debug, PartialEq)]
    pub struct DeclaredProperty {
        resource_type: String => borrow &str,
        property_path: Box<[String]> => borrow &[String],
        value: ConfiguredValue => borrow &ConfiguredValue,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredConfiguration {
    resource_type: String,
    evidence: ConfigurationEvidence,
}

#[derive(Clone, Debug, PartialEq)]
enum ConfigurationEvidence {
    StateOnly,
    Declared(Box<[(Box<[String]>, ConfiguredValue)]>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum DeclaredPropertyValue<'a> {
    Absent,
    ExplicitNull,
    Known(&'a DeclaredValue),
    Unknown(&'a UnknownReason),
}

#[derive(Clone, Copy)]
enum TerraformFrame {
    Expression {
        nested_braces: usize,
        nonempty: bool,
    },
    QuotedTemplate,
}

impl TerraformFrame {
    const EMPTY_EXPRESSION: Self = Self::Expression {
        nested_braces: 0,
        nonempty: false,
    };
}

fn validate_terraform_expression_encoding(expression: &str) -> Result<(), UnknownReason> {
    let mut remaining = expression.as_bytes();
    let mut found_expression = false;
    let mut frames = [TerraformFrame::EMPTY_EXPRESSION; MAX_TERRAFORM_EXPRESSION_FRAMES];
    while let [byte, rest @ ..] = remaining {
        remaining = match (byte, rest) {
            (b'$', [b'$', b'{', tail @ ..]) | (b'%', [b'%', b'{', tail @ ..]) => tail,
            (b'$' | b'%', [b'{', body @ ..]) => {
                let rest = after_terraform_expression(body, &mut frames)?;
                found_expression = true;
                rest
            }
            _ => rest,
        };
    }
    found_expression
        .then_some(())
        .ok_or(UnknownReason::InvalidDeclaration)
}

fn after_terraform_expression<'a>(
    mut body: &'a [u8],
    frames: &mut [TerraformFrame],
) -> Result<&'a [u8], UnknownReason> {
    use UnknownReason::{InvalidDeclaration, NestingLimitExceeded};

    *frames.first_mut().ok_or(NestingLimitExceeded)? = TerraformFrame::EMPTY_EXPRESSION;
    let mut depth = 0usize;
    while let [byte, rest @ ..] = body {
        match terraform_expression_step(frames, &mut depth, *byte, rest)? {
            TerraformStep::Continue(remaining) => body = remaining,
            TerraformStep::Finish(remaining) => return Ok(remaining),
        }
    }
    Err(InvalidDeclaration)
}

enum TerraformStep<'a> {
    Continue(&'a [u8]),
    Finish(&'a [u8]),
}

fn terraform_expression_step<'a>(
    frames: &mut [TerraformFrame],
    depth: &mut usize,
    byte: u8,
    rest: &'a [u8],
) -> Result<TerraformStep<'a>, UnknownReason> {
    use TerraformFrame::QuotedTemplate;
    if matches!(frames.get(*depth), Some(QuotedTemplate)) {
        return quoted_template_step(frames, depth, byte, rest);
    }
    expression_step(frames, depth, byte, rest)
}

fn expression_step<'a>(
    frames: &mut [TerraformFrame],
    depth: &mut usize,
    byte: u8,
    rest: &'a [u8],
) -> Result<TerraformStep<'a>, UnknownReason> {
    use TerraformFrame::{Expression, QuotedTemplate};
    use UnknownReason::{InvalidDeclaration, NestingLimitExceeded};

    let frame = frames.get_mut(*depth).ok_or(NestingLimitExceeded)?;
    let remaining = match (frame, byte, rest) {
        (QuotedTemplate, b'\\', [_, tail @ ..])
        | (QuotedTemplate, b'$', [b'$', b'{', tail @ ..])
        | (QuotedTemplate, b'%', [b'%', b'{', tail @ ..]) => tail,
        (QuotedTemplate, b'$' | b'%', [b'{', tail @ ..]) => {
            *depth = depth.checked_add(1).ok_or(NestingLimitExceeded)?;
            *frames.get_mut(*depth).ok_or(NestingLimitExceeded)? = TerraformFrame::EMPTY_EXPRESSION;
            tail
        }
        (QuotedTemplate, b'"', _) => {
            *depth = depth.checked_sub(1).ok_or(InvalidDeclaration)?;
            rest
        }
        (QuotedTemplate, _, _) => rest,
        (Expression { .. }, b'#', tail) | (Expression { .. }, b'/', [b'/', tail @ ..]) => {
            let end = tail
                .iter()
                .position(|&item_byte| item_byte == b'\n')
                .ok_or(InvalidDeclaration)?;
            tail.get(end..).ok_or(InvalidDeclaration)?
        }
        (Expression { .. }, b'/', [b'*', tail @ ..]) => {
            let end = tail
                .windows(2)
                .position(|pair| pair == b"*/")
                .ok_or(InvalidDeclaration)?;
            tail.get(end.checked_add(2).ok_or(InvalidDeclaration)?..)
                .ok_or(InvalidDeclaration)?
        }
        (Expression { nonempty, .. }, b'"', _) => {
            *nonempty = true;
            *depth = depth.checked_add(1).ok_or(NestingLimitExceeded)?;
            *frames.get_mut(*depth).ok_or(NestingLimitExceeded)? = QuotedTemplate;
            rest
        }
        (
            Expression {
                nested_braces: 0,
                nonempty,
            },
            b'}',
            _,
        ) if !*nonempty => {
            return Err(InvalidDeclaration);
        }
        (
            Expression {
                nested_braces: 0, ..
            },
            b'}',
            _,
        ) if *depth == 0 => {
            return Ok(TerraformStep::Finish(rest));
        }
        (
            Expression {
                nested_braces: 0, ..
            },
            b'}',
            _,
        ) => {
            *depth = depth.checked_sub(1).ok_or(InvalidDeclaration)?;
            rest
        }
        (
            Expression {
                nested_braces,
                nonempty,
            },
            inner_byte,
            _,
        ) => {
            *nested_braces = match inner_byte {
                b'{' => nested_braces.checked_add(1).ok_or(InvalidDeclaration)?,
                b'}' => nested_braces.checked_sub(1).ok_or(InvalidDeclaration)?,
                _ => *nested_braces,
            };
            *nonempty |= !inner_byte.is_ascii_whitespace();
            rest
        }
    };
    Ok(TerraformStep::Continue(remaining))
}

fn quoted_template_step<'a>(
    frames: &mut [TerraformFrame],
    depth: &mut usize,
    byte: u8,
    rest: &'a [u8],
) -> Result<TerraformStep<'a>, UnknownReason> {
    use TerraformFrame::QuotedTemplate;
    use UnknownReason::{InvalidDeclaration, NestingLimitExceeded};

    let frame = frames.get_mut(*depth).ok_or(NestingLimitExceeded)?;
    let remaining = match (frame, byte, rest) {
        (QuotedTemplate, b'\\', [_, tail @ ..])
        | (QuotedTemplate, b'$', [b'$', b'{', tail @ ..])
        | (QuotedTemplate, b'%', [b'%', b'{', tail @ ..]) => tail,
        (QuotedTemplate, b'$' | b'%', [b'{', tail @ ..]) => {
            *depth = depth.checked_add(1).ok_or(NestingLimitExceeded)?;
            *frames.get_mut(*depth).ok_or(NestingLimitExceeded)? = TerraformFrame::EMPTY_EXPRESSION;
            tail
        }
        (QuotedTemplate, b'"', _) => {
            *depth = depth.checked_sub(1).ok_or(InvalidDeclaration)?;
            rest
        }
        (QuotedTemplate, _, _) => rest,
        _ => rest,
    };
    Ok(TerraformStep::Continue(remaining))
}

fn valid_secretsmanager_fields<'a>(mut fields: impl Iterator<Item = &'a str>) -> bool {
    let format = fields.next();
    let _json_key = fields.next();
    let stage = fields.next();
    let version_id = fields.next();
    matches!(format, None | Some("" | "SecretString"))
        && (stage.is_none_or(str::is_empty) || version_id.is_none_or(str::is_empty))
        && fields.next().is_none()
}

fn valid_cloudformation_dynamic_reference(reference: &str) -> bool {
    let Some(body) = reference
        .strip_prefix("{{resolve:")
        .and_then(|value| value.strip_suffix("}}"))
    else {
        return false;
    };
    let Some((kind, target)) = body.split_once(':') else {
        return false;
    };
    if target.is_empty()
        || target.bytes().any(|byte| {
            byte.is_ascii_control() || byte.is_ascii_whitespace() || matches!(byte, b'{' | b'}')
        })
    {
        return false;
    }
    match kind {
        "ssm" | "ssm-secure" => {
            let mut fields = target.split(':');
            fields.next().is_some_and(|path| !path.is_empty())
                && fields.next().is_none_or(|version| {
                    !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_digit())
                })
                && fields.next().is_none()
        }
        "secretsmanager" if target.starts_with("arn:") => {
            let mut fields = target.split(':');
            fields.next() == Some("arn")
                && fields.next().is_some_and(|partition| !partition.is_empty())
                && fields.next() == Some("secretsmanager")
                && fields.next().is_some_and(|region| !region.is_empty())
                && fields.next().is_some_and(|account| !account.is_empty())
                && fields.next() == Some("secret")
                && fields.next().is_some_and(|name| !name.is_empty())
                && valid_secretsmanager_fields(fields)
        }
        "secretsmanager" => {
            let mut fields = target.split(':');
            fields.next().is_some_and(|name| !name.is_empty())
                && valid_secretsmanager_fields(fields)
        }
        _ => false,
    }
}

fn number_byte_len(value: &serde_json::Number) -> Option<usize> {
    struct ByteCounter(usize);

    impl FmtWrite for ByteCounter {
        fn write_str(&mut self, value: &str) -> fmt::Result {
            self.0 = self
                .0
                .checked_add(value.len())
                .filter(|length| *length <= MAX_VALUE_BYTES)
                .ok_or(fmt::Error)?;
            Ok(())
        }
    }

    let mut counter = ByteCounter(0);
    if write!(&mut counter, "{value}").is_err() {
        return None;
    }
    Some(counter.0)
}

fn compact_string_capacity(value: &mut String) -> bool {
    if value.capacity() > value.len() {
        value.shrink_to_fit();
    }
    value.capacity() <= MAX_VALUE_BYTES
}

fn raw_value_bytes(raw: &RawProperty) -> usize {
    match raw {
        RawProperty::Absent => 0,
        RawProperty::Present(value) => value.bytes,
    }
}

fn charge_property_bytes(
    remaining_bytes: usize,
    property: &str,
    value_bytes: usize,
) -> Result<usize, DeclaredConfigError> {
    remaining_bytes
        .checked_sub(property.len())
        .and_then(|remaining| remaining.checked_sub(value_bytes))
        .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)
}

#[must_use]
pub fn parse_declared_value_for_source(
    source: DeclaredConfigSource,
    resource_type: &str,
    property: &str,
    raw: RawProperty,
) -> ConfiguredValue {
    if validate_resource_type_for_source(resource_type, source).is_err()
        || validate_property_path(property).is_err()
    {
        return ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration);
    }
    let mut remaining_nodes = MAX_NORMALIZED_NODES;
    parse_declared_value_after_validation(property, raw, &mut remaining_nodes)
}

#[must_use]
pub fn parse_declared_value(
    resource_type: &str,
    property: &str,
    raw: RawProperty,
) -> ConfiguredValue {
    let mut remaining_nodes = MAX_NORMALIZED_NODES;
    parse_declared_value_with_budget(resource_type, property, raw, &mut remaining_nodes)
}

fn parse_declared_value_with_budget(
    resource_type: &str,
    property: &str,
    raw: RawProperty,
    remaining_nodes: &mut usize,
) -> ConfiguredValue {
    if !decision::declaration_is_valid(
        resource_type.len() <= MAX_RESOURCE_TYPE_BYTES && valid_resource_type(resource_type.trim()),
        validate_property_path(property).is_ok(),
    ) {
        return ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration);
    }
    parse_declared_value_after_validation(property, raw, remaining_nodes)
}

fn parse_declared_value_after_validation(
    property: &str,
    raw: RawProperty,
    remaining_nodes: &mut usize,
) -> ConfiguredValue {
    if charge_property_bytes(MAX_VALUE_BYTES, property, raw_value_bytes(&raw)).is_err() {
        return ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded);
    }
    normalize_raw_property(raw, remaining_nodes)
}

fn normalize_raw_property(raw: RawProperty, remaining_nodes: &mut usize) -> ConfiguredValue {
    match raw {
        RawProperty::Absent => ConfiguredValue::Absent,
        RawProperty::Present(value) => normalize_value(value.kind, 0, remaining_nodes),
    }
}

pub fn normalize_declared_property(
    resource_type: &str,
    property: &str,
    raw: RawProperty,
) -> Result<DeclaredProperty, DeclaredConfigError> {
    let resolved_resource_type = normalize_resource_type(resource_type)?;
    normalize_declared_property_with_type(resolved_resource_type, property, raw)
}

fn normalize_declared_property_with_type(
    resource_type: String,
    property: &str,
    raw: RawProperty,
) -> Result<DeclaredProperty, DeclaredConfigError> {
    let segment_count = validate_property_path(property)?;
    charge_property_bytes(MAX_VALUE_BYTES, property, raw_value_bytes(&raw))?;
    let property_path = materialize_property_path(Cow::Borrowed(property), segment_count)?;
    let mut remaining_nodes = MAX_NORMALIZED_NODES;
    let value = normalize_raw_property(raw, &mut remaining_nodes);
    Ok(DeclaredProperty {
        resource_type,
        property_path,
        value,
    })
}

pub fn normalize_declared_configuration(
    resource_type: &str,
    properties: BTreeMap<String, RawValue>,
) -> Result<DeclaredConfiguration, DeclaredConfigError> {
    let resolved_resource_type = normalize_resource_type(resource_type)?;
    normalize_configuration_with_type(resolved_resource_type, properties)
}

pub fn normalize_declared_configuration_for_source<'a>(
    source: DeclaredConfigSource,
    resource_type: impl Into<Cow<'a, str>>,
    properties: BTreeMap<String, RawValue>,
) -> Result<DeclaredConfiguration, DeclaredConfigError> {
    let inner_resource_type = resource_type.into();
    validate_resource_type_for_source(&inner_resource_type, source)?;
    let inner_resource_type_2 = match inner_resource_type {
        Cow::Owned(value) if value.capacity() > MAX_RESOURCE_TYPE_BYTES => {
            value.into_boxed_str().into_string()
        }
        value @ (Cow::Owned(_) | Cow::Borrowed(_)) => value.into_owned(),
    };
    normalize_configuration_with_type(inner_resource_type_2, properties)
}

fn normalize_configuration_with_type(
    resource_type: String,
    properties: BTreeMap<String, RawValue>,
) -> Result<DeclaredConfiguration, DeclaredConfigError> {
    let mut remaining_input_nodes = MAX_NORMALIZED_NODES
        .checked_sub(properties.len())
        .ok_or(DeclaredConfigError::TooManyProperties)?;
    let mut remaining_bytes = MAX_VALUE_BYTES;
    let mut segment_counts = [0u8; MAX_NORMALIZED_NODES];
    for ((property, value), segment_count) in properties.iter().zip(&mut segment_counts) {
        *segment_count = validate_property_path(property)?;
        remaining_bytes = charge_property_bytes(remaining_bytes, property, value.bytes)?;
        remaining_input_nodes = remaining_input_nodes
            .checked_sub(value.nodes)
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
    }

    let mut remaining_nodes = MAX_NORMALIZED_NODES;
    let mut normalized = crate::try_vec_exact(
        properties.len(),
        DeclaredConfigError::ConfigurationLimitExceeded,
    )?;
    for ((property, raw), &segment_count) in properties.into_iter().zip(&segment_counts) {
        let path = materialize_property_path(Cow::Owned(property), segment_count)?;
        let value = normalize_value(raw.kind, 0, &mut remaining_nodes);
        normalized.push((path, value));
    }
    normalized.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    if normalized
        .windows(2)
        .any(|entries| matches!(entries, [(left, _), (right, _)] if left == right))
    {
        return Err(DeclaredConfigError::DuplicatePropertyPath);
    }
    Ok(DeclaredConfiguration {
        resource_type,
        evidence: ConfigurationEvidence::Declared(normalized.into_boxed_slice()),
    })
}

impl DeclaredConfiguration {
    #[must_use]
    pub fn resource_type(&self) -> &str {
        &self.resource_type
    }

    pub fn property(
        &self,
        property: &str,
    ) -> Result<DeclaredPropertyValue<'_>, DeclaredConfigError> {
        validate_property_path(property)?;
        let ConfigurationEvidence::Declared(properties) = &self.evidence else {
            return Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression,
            ));
        };
        let Ok(index) = properties.binary_search_by(|(path, _)| {
            path.iter()
                .map(String::as_str)
                .cmp(property.split('.').map(str::trim))
        }) else {
            return Ok(DeclaredPropertyValue::Absent);
        };
        Ok(
            match properties.get(index) {
                None | Some((_, ConfiguredValue::Absent)) => DeclaredPropertyValue::Absent,
                Some((_, ConfiguredValue::ExplicitNull)) => DeclaredPropertyValue::ExplicitNull,
                Some((_, ConfiguredValue::Known(value))) => DeclaredPropertyValue::Known(value),
                Some((_, ConfiguredValue::Unknown(reason))) => {
                    DeclaredPropertyValue::Unknown(reason)
                }
            },
        )
    }
}

fn validate_property_path(property: &str) -> Result<u8, DeclaredConfigError> {
    if property.len() > MAX_PROPERTY_PATH_BYTES {
        return Err(DeclaredConfigError::PropertyPathTooLong);
    }
    let mut segment_count = 0u8;
    let mut valid = true;
    for segment in property.split('.') {
        if segment_count == MAX_PROPERTY_PATH_SEGMENTS {
            return Err(DeclaredConfigError::PropertyPathTooLong);
        }
        segment_count = segment_count.saturating_add(1);
        valid = valid && {
            let trimmed_segment = segment.trim();
            !trimmed_segment.is_empty() && !trimmed_segment.chars().any(char::is_control)
        };
    }
    if !valid {
        return Err(DeclaredConfigError::InvalidPropertyPath);
    }
    Ok(segment_count)
}

fn valid_resource_type(resource_type: &str) -> bool {
    if resource_type.starts_with("Custom::")
        && super::cloudformation_resources::type_segments(resource_type).1
    {
        return true;
    }
    if resource_type.matches(':').count() == 2 {
        return pulumi_export::valid_custom_type(resource_type);
    }
    if resource_type.contains("::")
        && super::cloudformation_resources::type_segments(resource_type).1
    {
        return true;
    }
    if super::terraform_state::valid_hcl_identifier(resource_type, MAX_RESOURCE_TYPE_BYTES) {
        return true;
    }
    if resource_type.contains(':') {
        return pulumi_export::valid_custom_type(resource_type);
    }
    let mut characters = resource_type.chars().peekable();
    let Some(first) = characters.next() else {
        return false;
    };
    if !(first == '_' || unicode_ident::is_xid_start(first)) {
        return false;
    }
    let mut previous = first;
    while let Some(character) = characters.next() {
        if !identifier_step(character, &mut previous, &mut characters) {
            return false;
        }
    }
    identifier_character(previous)
}

fn identifier_step(
    character: char,
    previous: &mut char,
    characters: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> bool {
    if identifier_character(character) {
        if separator(*previous)
            && !(character == '_'
                || character.is_ascii_alphanumeric()
                || unicode_ident::is_xid_start(character))
        {
            return false;
        }
        *previous = character;
        return true;
    }
    if character == ':' {
        if separator(*previous) {
            return false;
        }
        let _ = characters.next_if_eq(&':');
        if characters.peek().is_none_or(|next| separator(*next)) {
            return false;
        }
        *previous = ':';
        return true;
    }
    if !matches!(character, '.' | '/' | '-' | '@')
        || separator(*previous)
        || characters.peek().is_none_or(|next| separator(*next))
    {
        return false;
    }
    *previous = character;
    true
}

fn identifier_character(character: char) -> bool {
    character == '_'
        || character.is_ascii_alphanumeric()
        || unicode_ident::is_xid_continue(character)
}

fn separator(character: char) -> bool {
    matches!(character, ':' | '.' | '/' | '-' | '@')
}

fn validate_resource_type_for_source(
    resource_type: &str,
    source: DeclaredConfigSource,
) -> Result<(), DeclaredConfigError> {
    if resource_type.len() > MAX_RESOURCE_TYPE_BYTES {
        return Err(DeclaredConfigError::ResourceTypeTooLong);
    }
    if resource_type.trim() != resource_type {
        return Err(DeclaredConfigError::InvalidResourceType);
    }
    if resource_type.is_empty() {
        return Err(DeclaredConfigError::EmptyResourceType);
    }
    let valid = match source {
        DeclaredConfigSource::CloudFormation | DeclaredConfigSource::Cdk => {
            resource_type.len() <= MAX_INGEST_RESOURCE_TYPE_BYTES
                && super::cloudformation_resources::type_segments(resource_type) == (true, true)
        }
        DeclaredConfigSource::Terraform | DeclaredConfigSource::OpenTofu => {
            super::terraform_state::valid_hcl_identifier(
                resource_type,
                MAX_INGEST_RESOURCE_TYPE_BYTES,
            )
        }
        DeclaredConfigSource::Pulumi if resource_type.contains(':') => {
            pulumi_export::valid_custom_type(resource_type)
        }
        DeclaredConfigSource::PulumiCustom => pulumi_export::valid_custom_type(resource_type),
        DeclaredConfigSource::Pulumi | DeclaredConfigSource::PulumiComponent => {
            pulumi_export::valid_component_type(resource_type)
        }
    };
    if valid {
        Ok(())
    } else {
        Err(DeclaredConfigError::InvalidResourceType)
    }
}

fn normalize_resource_type(resource_type: &str) -> Result<String, DeclaredConfigError> {
    if resource_type.len() > MAX_RESOURCE_TYPE_BYTES {
        return Err(DeclaredConfigError::ResourceTypeTooLong);
    }
    let normalized = resource_type.trim();
    if normalized.is_empty() {
        return Err(DeclaredConfigError::EmptyResourceType);
    }
    if normalized.len() > MAX_RESOURCE_TYPE_BYTES {
        return Err(DeclaredConfigError::ResourceTypeTooLong);
    }
    if !valid_resource_type(normalized) {
        return Err(DeclaredConfigError::InvalidResourceType);
    }
    Ok(normalized.to_owned())
}

fn materialize_property_path(
    property: Cow<'_, str>,
    segment_count: u8,
) -> Result<Box<[String]>, DeclaredConfigError> {
    let mut path = crate::try_vec_exact(
        usize::from(segment_count),
        DeclaredConfigError::PropertyPathTooLong,
    )?;
    match property {
        Cow::Owned(value)
            if segment_count == 1 && value.capacity() == value.len() && value.trim() == value =>
        {
            path.push(value);
        }
        value @ (Cow::Owned(_) | Cow::Borrowed(_)) => {
            for segment in value.split('.').map(str::trim) {
                let mut owned = String::new();
                owned
                    .try_reserve_exact(segment.len())
                    .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
                owned.push_str(segment);
                path.push(owned);
            }
        }
    }
    Ok(path.into_boxed_slice())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match raw {
        RawValueKind::Null =>
            result == decision::ValueDispatch::Ready(ConfiguredValue::ExplicitNull),
        RawValueKind::Scalar(value) =>
            result == decision::ValueDispatch::Ready(ConfiguredValue::Known(value)),
        RawValueKind::Array(values) => result == decision::ValueDispatch::Array(values),
        RawValueKind::Object(values) => result == decision::ValueDispatch::Object(values),
        RawValueKind::Sensitive(value) => result == decision::ValueDispatch::Sensitive(value),
        RawValueKind::UnsupportedExpression => result == decision::ValueDispatch::Ready(
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression),
        ),
        RawValueKind::UnresolvedExpression(reason) =>
            result == decision::ValueDispatch::Ready(ConfiguredValue::Unknown(reason)),
        RawValueKind::Invalid(reason) =>
            result == decision::ValueDispatch::Ready(ConfiguredValue::Unknown(reason)),
    }
))]
fn dispatch_declared_raw_value(raw: RawValueKind) -> DeclaredValueDispatch {
    decision::dispatch_value(raw)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if depth >= MAX_NESTING {
        result == ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    } else if old(*remaining_nodes) == 0 {
        result == ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded)
    } else {
        match raw {
            RawValueKind::Null => result == ConfiguredValue::ExplicitNull,
            RawValueKind::Scalar(value) => result == ConfiguredValue::Known(value),
            RawValueKind::UnsupportedExpression => result == ConfiguredValue::Unknown(
                UnknownReason::UnsupportedExpression,
            ),
            RawValueKind::UnresolvedExpression(reason) | RawValueKind::Invalid(reason) =>
                result == ConfiguredValue::Unknown(reason),
            _ => true,
        }
    }
))]
fn normalize_value(
    raw: RawValueKind,
    depth: usize,
    remaining_nodes: &mut usize,
) -> ConfiguredValue {
    if decision::depth_exceeded(depth, MAX_NESTING) {
        return ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded);
    }
    let Some(remaining) = remaining_nodes.checked_sub(1) else {
        return ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded);
    };
    *remaining_nodes = remaining;
    match dispatch_declared_raw_value(raw) {
        decision::ValueDispatch::Ready(value) => value,
        decision::ValueDispatch::Array(values) => {
            normalize_array(values, depth.saturating_add(1), remaining_nodes)
        }
        decision::ValueDispatch::Object(values) => {
            normalize_object(values, depth.saturating_add(1), remaining_nodes)
        }
        decision::ValueDispatch::Sensitive(value) => {
            normalize_sensitive(*value, depth.saturating_add(1), remaining_nodes)
        }
    }
}

fn normalize_array(
    values: Box<[RawValue]>,
    depth: usize,
    remaining_nodes: &mut usize,
) -> ConfiguredValue {
    let mut normalized = Vec::new();
    if normalized.try_reserve_exact(values.len()).is_err() {
        return ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded);
    }
    for value in values.into_vec() {
        let inner_value = normalize_value(value.kind, depth, remaining_nodes);
        if let ConfiguredValue::Unknown(_) = inner_value {
            return inner_value;
        }
        normalized.push(inner_value);
    }
    ConfiguredValue::Known(DeclaredValue::Array(normalized.into_boxed_slice()))
}

fn normalize_object(
    values: BTreeMap<String, RawValue>,
    depth: usize,
    remaining_nodes: &mut usize,
) -> ConfiguredValue {
    let mut normalized = BTreeMap::new();
    for (key, value) in values {
        let inner_value = normalize_value(value.kind, depth, remaining_nodes);
        if let ConfiguredValue::Unknown(_) = inner_value {
            return inner_value;
        }
        normalized.insert(key, inner_value);
    }
    ConfiguredValue::Known(DeclaredValue::Object(normalized))
}

fn normalize_sensitive(
    value: RawValue,
    depth: usize,
    remaining_nodes: &mut usize,
) -> ConfiguredValue {
    let Some(remaining) = remaining_nodes.checked_sub(value.nodes) else {
        return ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded);
    };
    *remaining_nodes = remaining;
    let payload_is_null = explicit_null_through_sensitive_wrappers(&value);
    let inspection = inspect_raw(&value, depth);
    let state = decision::sensitive_state(inspection.is_ok(), payload_is_null);
    match (state, inspection) {
        (0, Err(reason)) => ConfiguredValue::Unknown(reason),
        (1, Ok(())) => ConfiguredValue::Known(DeclaredValue::Sensitive),
        (2, Ok(())) => ConfiguredValue::Known(DeclaredValue::SensitiveNull),
        (_, Err(reason)) => ConfiguredValue::Unknown(reason),
        (_, Ok(())) => ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression),
    }
}

fn explicit_null_through_sensitive_wrappers(value: &RawValue) -> bool {
    let mut payload = value;
    while let RawValueKind::Sensitive(inner) = &payload.kind {
        payload = inner;
    }
    matches!(&payload.kind, RawValueKind::Null)
}

fn inspect_raw(value: &RawValue, depth: usize) -> Result<(), UnknownReason> {
    let mut pending: Vec<(&RawValue, usize)> = vec![(value, depth)];
    while let Some((current, current_depth)) = pending.pop() {
        inspect_raw_step(&mut pending, current, current_depth)?;
    }
    Ok(())
}

fn inspect_raw_step<'a>(
    pending: &mut Vec<(&'a RawValue, usize)>,
    current: &'a RawValue,
    current_depth: usize,
) -> Result<(), UnknownReason> {
    if let RawValueKind::Invalid(reason) = &current.kind {
        return Err(reason.clone());
    }
    if decision::depth_exceeded(current_depth, MAX_NESTING) {
        return Err(UnknownReason::NestingLimitExceeded);
    }
    match &current.kind {
        RawValueKind::Null | RawValueKind::Scalar(_) => Ok(()),
        RawValueKind::Array(values) => {
            for item_value in values.iter().rev() {
                pending.push((item_value, current_depth.saturating_add(1)));
            }
            Ok(())
        }
        RawValueKind::Object(values) => {
            for item_value in values.values().rev() {
                pending.push((item_value, current_depth.saturating_add(1)));
            }
            Ok(())
        }
        RawValueKind::Sensitive(sensitive_value) => {
            pending.push((sensitive_value, current_depth.saturating_add(1)));
            Ok(())
        }
        RawValueKind::UnsupportedExpression => Err(UnknownReason::UnsupportedExpression),
        RawValueKind::UnresolvedExpression(reason) | RawValueKind::Invalid(reason) => {
            Err(reason.clone())
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[test]
fn single_property_charges_untrimmed_path_and_payload_bytes() -> Result<(), DeclaredConfigError> {
    const RESOURCE_TYPE: &str = "AWS::S3::Bucket";
    const PATH: &str = " A . B ";
    let property = normalize_declared_property(
        RESOURCE_TYPE,
        PATH,
        RawProperty::Present(RawValue::string("x".repeat(16_377))),
    )?;
    assert!(
        property
            .property_path()
            .iter()
            .map(String::as_str)
            .eq(["A", "B"])
    );
    assert!(matches!(
        property.value(),
        ConfiguredValue::Known(DeclaredValue::String(value))
            if value.len() == 16_377 && value.bytes().all(|byte| byte == b'x')
    ));

    let oversized = || RawProperty::Present(RawValue::string("x".repeat(16_378)));
    assert_eq!(
        normalize_declared_property(RESOURCE_TYPE, PATH, oversized()),
        Err(DeclaredConfigError::ConfigurationLimitExceeded)
    );
    assert_eq!(
        parse_declared_value_for_source(
            DeclaredConfigSource::CloudFormation,
            RESOURCE_TYPE,
            PATH,
            oversized(),
        ),
        ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded)
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn terraform_nested_template_framing_distinguishes_masked_tokens_from_truncation() {
    use UnknownReason::{InvalidDeclaration, UnsupportedExpression};

    for (expression, reason) in [
        (r#"${"${format("%s", "/*")}"}"#, UnsupportedExpression),
        (r#"${"${"{"}"}"#, UnsupportedExpression),
        (r#"${{key = "${"/*"}"}.key}"#, UnsupportedExpression),
        (r#"${"${1 /* " } ${ */ + 2}"}"#, UnsupportedExpression),
        (
            r#"${"%{ if true }$${ %%{ ${"{"}%{ endif }"}"#,
            UnsupportedExpression,
        ),
        (r#"${"${ /* } */ }"}"#, InvalidDeclaration),
        (r#"${"${1 /* }"}"#, InvalidDeclaration),
        (r#"${"${"{"}""#, InvalidDeclaration),
    ] {
        assert_eq!(
            parse_declared_value_for_source(
                DeclaredConfigSource::Terraform,
                "aws_instance",
                "ami",
                RawProperty::Present(RawValue::from_terraform_expression(expression)),
            ),
            ConfiguredValue::Unknown(reason),
            "{expression:?}"
        );
    }
}

#[cfg(test)]
#[test]
fn terraform_template_frame_limit_is_bounded() {
    for (depth, reason) in [
        (32, UnknownReason::UnsupportedExpression),
        (33, UnknownReason::NestingLimitExceeded),
    ] {
        let expression = format!("{}text{}", r#"${""#.repeat(depth), r#""}"#.repeat(depth));
        assert_eq!(
            parse_declared_value_for_source(
                DeclaredConfigSource::OpenTofu,
                "aws_instance",
                "ami",
                RawProperty::Present(RawValue::from_terraform_expression(&expression)),
            ),
            ConfiguredValue::Unknown(reason),
            "{depth} interpolated quotes"
        );
    }
}

#[cfg(test)]
#[test]
fn cloudformation_and_cdk_type_validation_preserves_limits_and_custom_grammar() {
    let exact = format!("AWS::S3::{}", "X".repeat(247));
    let oversized = format!("{exact}X");
    for source in [
        DeclaredConfigSource::CloudFormation,
        DeclaredConfigSource::Cdk,
    ] {
        for (resource_type, expected) in [
            (
                exact.as_str(),
                ConfiguredValue::Known(DeclaredValue::Boolean(true)),
            ),
            (
                "Custom::Foo--Bar",
                ConfiguredValue::Known(DeclaredValue::Boolean(true)),
            ),
            (
                oversized.as_str(),
                ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration),
            ),
            (
                "Custom::Foo.Bar",
                ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration),
            ),
            (
                "Unqualified",
                ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration),
            ),
        ] {
            assert_eq!(
                parse_declared_value_for_source(
                    source,
                    resource_type,
                    "Enabled",
                    RawProperty::Present(RawValue::boolean(true)),
                ),
                expected,
                "{source:?}: {resource_type}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn sensitive_wrappers_preserve_explicit_null_and_existing_limits() {
    let nested_null =
        || RawValue::sensitive(Box::new(RawValue::sensitive(Box::new(RawValue::null()))));
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Value",
            RawProperty::Present(nested_null()),
        ),
        ConfiguredValue::Known(DeclaredValue::SensitiveNull)
    );

    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Value",
            RawProperty::Present(RawValue::sensitive(Box::new(RawValue::sensitive(
                Box::new(RawValue::unresolved_expression(
                    UnknownReason::UnsupportedExpression,
                )),
            )))),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );

    let mut remaining_nodes = 2;
    assert_eq!(
        parse_declared_value_with_budget(
            "AWS::S3::Bucket",
            "Value",
            RawProperty::Present(nested_null()),
            &mut remaining_nodes,
        ),
        ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded)
    );

    let mut next_remaining_nodes = 2;
    assert_eq!(
        normalize_sensitive(RawValue::null(), MAX_NESTING, &mut next_remaining_nodes),
        ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    );
}

#[cfg(test)]
#[test]
fn pulumi_component_alias_does_not_relax_custom_validation() -> Result<(), DeclaredConfigError> {
    for (resource_type, valid_custom) in [
        ("Group:Child", false),
        ("pkg:1module:Resource", false),
        ("pkg::Resource", true),
    ] {
        let properties = || BTreeMap::from([(String::from("enabled"), RawValue::boolean(true))]);
        let component = normalize_declared_configuration_for_source(
            DeclaredConfigSource::PulumiComponent,
            resource_type.to_owned(),
            properties(),
        )?;
        assert_eq!(component.resource_type(), resource_type);
        assert_eq!(
            component.property("enabled")?,
            DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))
        );
        let custom = normalize_declared_configuration_for_source(
            DeclaredConfigSource::PulumiCustom,
            resource_type,
            properties(),
        );
        if valid_custom {
            assert_eq!(custom?, component);
        } else {
            assert_eq!(custom, Err(DeclaredConfigError::InvalidResourceType));
        }
    }
    Ok(())
}

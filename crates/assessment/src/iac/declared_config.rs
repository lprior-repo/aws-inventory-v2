use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter};

use thiserror::Error;

pub mod decision;

const MAX_NESTING: usize = 8;

#[derive(Clone, PartialEq)]
pub enum RawValue {
    Null,
    Boolean(bool),
    Number(serde_json::Number),
    String(String),
    Array(Box<[RawValue]>),
    Object(BTreeMap<String, RawValue>),
    Sensitive(Box<RawValue>),
    UnsupportedExpression,
}

impl Debug for RawValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => formatter.write_str("Null"),
            Self::Boolean(value) => formatter.debug_tuple("Boolean").field(value).finish(),
            Self::Number(value) => formatter.debug_tuple("Number").field(value).finish(),
            Self::String(value) => formatter.debug_tuple("String").field(value).finish(),
            Self::Array(values) => formatter.debug_tuple("Array").field(values).finish(),
            Self::Object(values) => formatter.debug_tuple("Object").field(values).finish(),
            Self::Sensitive(_) => formatter.write_str("Sensitive([REDACTED])"),
            Self::UnsupportedExpression => formatter.write_str("UnsupportedExpression"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RawProperty {
    Absent,
    Present(RawValue),
}

#[derive(Clone, PartialEq)]
pub enum DeclaredValue {
    Null,
    Boolean(bool),
    Number(serde_json::Number),
    String(String),
    Array(Box<[ConfiguredValue]>),
    Object(BTreeMap<String, ConfiguredValue>),
    Sensitive(SensitiveDeclaredValue),
}

#[derive(Clone, PartialEq)]
pub struct SensitiveDeclaredValue(DeclaredValue);

impl Debug for SensitiveDeclaredValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Sensitive([REDACTED])")
    }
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
            Self::Sensitive(_) => formatter.write_str("Sensitive([REDACTED])"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UnknownReason {
    UnsupportedExpression,
    NestingLimitExceeded,
    InvalidDeclaration,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfiguredValue {
    Absent,
    ExplicitNull,
    Known(DeclaredValue),
    Unknown(UnknownReason),
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum DeclaredConfigError {
    #[error("resource type is empty")]
    EmptyResourceType,
    #[error("property path is empty or contains an empty segment")]
    InvalidPropertyPath,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredProperty {
    pub resource_type: String,
    pub property_path: Box<[String]>,
    pub value: ConfiguredValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RawKind {
    Absent,
    Null,
    Scalar,
    Aggregate,
    Sensitive,
    Unsupported,
}

impl RawKind {
    fn code(self) -> u8 {
        match self {
            Self::Absent => 0,
            Self::Null => 1,
            Self::Scalar => 2,
            Self::Aggregate => 3,
            Self::Sensitive => 4,
            Self::Unsupported => 5,
        }
    }
}

fn raw_kind(raw: &RawProperty) -> RawKind {
    match raw {
        RawProperty::Absent => RawKind::Absent,
        RawProperty::Present(RawValue::Null) => RawKind::Null,
        RawProperty::Present(RawValue::Boolean(_) | RawValue::Number(_) | RawValue::String(_)) => {
            RawKind::Scalar
        }
        RawProperty::Present(RawValue::Array(_) | RawValue::Object(_)) => RawKind::Aggregate,
        RawProperty::Present(RawValue::Sensitive(_)) => RawKind::Sensitive,
        RawProperty::Present(RawValue::UnsupportedExpression) => RawKind::Unsupported,
    }
}

pub fn parse_declared_value(
    resource_type: &str,
    property: &str,
    raw: RawProperty,
) -> ConfiguredValue {
    if resource_type.trim().is_empty() || !valid_property_path(property) {
        return ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration);
    }
    match decision::configured_state(raw_kind(&raw).code()) {
        0 => ConfiguredValue::Absent,
        1 => ConfiguredValue::ExplicitNull,
        2 => match raw {
            RawProperty::Present(value) => normalize_value(value, 0),
            RawProperty::Absent => ConfiguredValue::Absent,
        },
        _ => ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression),
    }
}

pub fn normalize_declared_property(
    resource_type: &str,
    property: &str,
    raw: RawProperty,
) -> Result<DeclaredProperty, DeclaredConfigError> {
    let resource_type = normalize_resource_type(resource_type)?;
    let property_path = normalize_property_path(property)?;
    let value = parse_declared_value(&resource_type, property, raw);
    Ok(DeclaredProperty {
        resource_type,
        property_path,
        value,
    })
}

fn valid_property_path(property: &str) -> bool {
    let mut segments = property.split('.');
    segments
        .next()
        .is_some_and(|segment| !segment.trim().is_empty())
        && segments.all(|segment| !segment.trim().is_empty())
}

fn normalize_resource_type(resource_type: &str) -> Result<String, DeclaredConfigError> {
    let normalized = resource_type.trim();
    if normalized.is_empty() {
        return Err(DeclaredConfigError::EmptyResourceType);
    }
    Ok(normalized.to_owned())
}

fn normalize_property_path(property: &str) -> Result<Box<[String]>, DeclaredConfigError> {
    let segments: Vec<String> = property
        .split('.')
        .map(str::trim)
        .map(str::to_owned)
        .collect();
    if segments.is_empty() || segments.iter().any(String::is_empty) {
        return Err(DeclaredConfigError::InvalidPropertyPath);
    }
    Ok(segments.into_boxed_slice())
}

fn normalize_value(value: RawValue, depth: usize) -> ConfiguredValue {
    if depth >= MAX_NESTING {
        return ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded);
    }
    match value {
        RawValue::Null => ConfiguredValue::ExplicitNull,
        RawValue::Boolean(value) => ConfiguredValue::Known(DeclaredValue::Boolean(value)),
        RawValue::Number(value) => ConfiguredValue::Known(DeclaredValue::Number(value)),
        RawValue::String(value) => normalize_string(value),
        RawValue::Array(values) => normalize_array(values, depth + 1),
        RawValue::Object(values) => normalize_object(values, depth + 1),
        RawValue::Sensitive(value) => normalize_sensitive(*value, depth + 1),
        RawValue::UnsupportedExpression => {
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        }
    }
}

fn normalize_string(value: String) -> ConfiguredValue {
    if is_terraform_expression(&value) {
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    } else {
        ConfiguredValue::Known(DeclaredValue::String(value))
    }
}

fn is_terraform_expression(value: &str) -> bool {
    value.contains("${")
}

fn normalize_array(values: Box<[RawValue]>, depth: usize) -> ConfiguredValue {
    let normalized: Vec<ConfiguredValue> = values
        .into_vec()
        .into_iter()
        .map(|value| normalize_value(value, depth))
        .collect();
    if let Some(reason) = normalized.iter().find_map(unknown_reason) {
        ConfiguredValue::Unknown(reason.clone())
    } else {
        ConfiguredValue::Known(DeclaredValue::Array(normalized.into_boxed_slice()))
    }
}

fn normalize_object(values: BTreeMap<String, RawValue>, depth: usize) -> ConfiguredValue {
    if values
        .keys()
        .any(|key| key.starts_with("Fn::") || key == "Ref" || key == "Condition")
    {
        return ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression);
    }
    let normalized: BTreeMap<String, ConfiguredValue> = values
        .into_iter()
        .map(|(key, value)| (key, normalize_value(value, depth)))
        .collect();
    if let Some(reason) = normalized.values().find_map(unknown_reason) {
        ConfiguredValue::Unknown(reason.clone())
    } else {
        ConfiguredValue::Known(DeclaredValue::Object(normalized))
    }
}

fn unknown_reason(value: &ConfiguredValue) -> Option<&UnknownReason> {
    match value {
        ConfiguredValue::Unknown(reason) => Some(reason),
        ConfiguredValue::Absent | ConfiguredValue::ExplicitNull | ConfiguredValue::Known(_) => None,
    }
}

fn normalize_sensitive(value: RawValue, depth: usize) -> ConfiguredValue {
    match normalize_value(value, depth) {
        ConfiguredValue::Known(value) => {
            ConfiguredValue::Known(DeclaredValue::Sensitive(SensitiveDeclaredValue(value)))
        }
        ConfiguredValue::ExplicitNull => ConfiguredValue::Known(DeclaredValue::Sensitive(
            SensitiveDeclaredValue(DeclaredValue::Null),
        )),
        ConfiguredValue::Absent => ConfiguredValue::Absent,
        ConfiguredValue::Unknown(reason) => ConfiguredValue::Unknown(reason),
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{ConfiguredValue, RawProperty, RawValue, UnknownReason, parse_declared_value};

    #[kani::proof]
    fn configured_scalar_is_typed() {
        let raw = RawProperty::Present(RawValue::String(String::from("Enabled")));
        let value = parse_declared_value("AWS::S3::Bucket", "Versioning.Status", raw);
        assert!(matches!(&value, ConfiguredValue::Known(_)));
        kani::cover!(
            matches!(&value, ConfiguredValue::Known(_)),
            "known scalar reachable"
        );
    }

    #[kani::proof]
    fn unsupported_expression_is_not_defaulted() {
        let raw = RawProperty::Present(RawValue::UnsupportedExpression);
        let value = parse_declared_value("AWS::S3::Bucket", "Versioning.Status", raw);
        assert_eq!(
            value,
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        );
        kani::cover!(
            matches!(&value, ConfiguredValue::Unknown(_)),
            "unknown state reachable"
        );
    }

    #[kani::proof]
    fn explicit_null_and_absence_are_distinct() {
        let absent =
            parse_declared_value("AWS::S3::Bucket", "Versioning.Status", RawProperty::Absent);
        let explicit_null = parse_declared_value(
            "AWS::S3::Bucket",
            "Versioning.Status",
            RawProperty::Present(RawValue::Null),
        );
        assert_eq!(absent, ConfiguredValue::Absent);
        assert_eq!(explicit_null, ConfiguredValue::ExplicitNull);
        kani::cover!(
            matches!(&absent, ConfiguredValue::Absent),
            "absence reachable"
        );
        kani::cover!(
            matches!(&explicit_null, ConfiguredValue::ExplicitNull),
            "null reachable"
        );
    }
}

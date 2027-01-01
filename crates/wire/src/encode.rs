pub mod cbor;
pub mod json;
pub mod query;
pub mod rest;
pub mod xml;

use std::collections::BTreeMap;

use aws_smithy_types::DateTime;
use aws_smithy_types::date_time::Format;
use inventory_core::catalog::TimestampFormat;
use inventory_core::record::{Key, Value};
use inventory_sdk_runtime::{SdkServiceError, exact_f32, exact_f64, narrow_f32};

use crate::ir::{MemberIr, ShapeIr};
use crate::mirror::{BuildError, SerdeError};
use crate::{MAX_DEPTH, WireError};

pub const UNKNOWN_MEMBER: &str = "structure contains an unknown member";
pub const UNIT_VARIANT: &str = "unit union variant must be null";
pub(crate) const DEPTH: &str = "input nesting exceeds record depth limit";

#[derive(Clone, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EncodeError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Build(BuildError),
    #[error("{0}")]
    Serde(SerdeError),
    #[error(transparent)]
    Wire(#[from] WireError),
}

impl EncodeError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    #[must_use]
    pub fn shape(shape: &ShapeIr) -> Self {
        Self::Invalid(shape.name.to_string())
    }

    pub fn missing(member: &MemberIr) -> Self {
        Self::Invalid(format!("missing required field {}", member.name))
    }

    #[must_use]
    pub fn into_service_error(self) -> SdkServiceError {
        match self {
            Self::Invalid(message) => SdkServiceError::invalid_input(message),
            Self::Build(error) => SdkServiceError::construction_failure(Box::new(error)),
            Self::Serde(error) => SdkServiceError::construction_failure(Box::new(error)),
            Self::Wire(error) => SdkServiceError::from(error),
        }
    }
}

pub(crate) fn guard(depth: usize) -> Result<(), EncodeError> {
    if depth > MAX_DEPTH {
        return Err(EncodeError::invalid(DEPTH));
    }
    Ok(())
}

pub(crate) fn deeper(depth: usize) -> Result<usize, EncodeError> {
    depth
        .checked_add(1)
        .ok_or_else(|| EncodeError::invalid(DEPTH))
}

pub(crate) fn unsupported(target: &ShapeIr) -> EncodeError {
    EncodeError::invalid(format!("unsupported input shape {}", target.name))
}

pub(crate) fn smithy_format(format: TimestampFormat) -> Format {
    match format {
        TimestampFormat::DateTime => Format::DateTime,
        TimestampFormat::HttpDate => Format::HttpDate,
        TimestampFormat::EpochSeconds => Format::EpochSeconds,
    }
}

pub fn text<'v>(shape: &ShapeIr, value: &'v Value) -> Result<&'v str, EncodeError> {
    let Value::Text(text) = value else {
        return Err(EncodeError::shape(shape));
    };
    Ok(text)
}

pub fn boolean(shape: &ShapeIr, value: &Value) -> Result<bool, EncodeError> {
    let Value::Bool(flag) = value else {
        return Err(EncodeError::shape(shape));
    };
    Ok(*flag)
}

pub fn integer(shape: &ShapeIr, value: &Value) -> Result<i64, EncodeError> {
    let Value::Int(number) = value else {
        return Err(EncodeError::shape(shape));
    };
    let fits = shape
        .kind
        .integer_bounds()
        .is_some_and(|bounds| bounds.range.contains(number));
    if fits {
        Ok(*number)
    } else {
        Err(EncodeError::shape(shape))
    }
}

pub fn float32(shape: &ShapeIr, value: &Value) -> Result<f32, EncodeError> {
    let converted = match value {
        Value::Float(number) => narrow_f32(number.to_f64()),
        Value::Int(number) => exact_f32(*number),
        Value::Null
        | Value::Bool(_)
        | Value::Text(_)
        | Value::Bytes(_)
        | Value::Time(_)
        | Value::List(_)
        | Value::Map(_) => None,
    };
    converted.ok_or_else(|| EncodeError::shape(shape))
}

pub fn float64(shape: &ShapeIr, value: &Value) -> Result<f64, EncodeError> {
    let converted = match value {
        Value::Float(number) => {
            Some(number.to_f64()).filter(|float_number| float_number.is_finite())
        }
        Value::Int(number) => exact_f64(*number),
        Value::Null
        | Value::Bool(_)
        | Value::Text(_)
        | Value::Bytes(_)
        | Value::Time(_)
        | Value::List(_)
        | Value::Map(_) => None,
    };
    converted.ok_or_else(|| EncodeError::shape(shape))
}

pub fn blob<'v>(shape: &ShapeIr, value: &'v Value) -> Result<&'v [u8], EncodeError> {
    let Value::Bytes(bytes) = value else {
        return Err(EncodeError::shape(shape));
    };
    Ok(bytes)
}

pub fn timestamp(shape: &ShapeIr, value: &Value) -> Result<DateTime, EncodeError> {
    let Value::Time(time) = value else {
        return Err(EncodeError::shape(shape));
    };
    Ok(DateTime::from_secs_and_nanos(
        time.seconds(),
        time.nanoseconds(),
    ))
}

pub fn unit(shape: &ShapeIr, value: &Value) -> Result<(), EncodeError> {
    let Value::Null = value else {
        return Err(EncodeError::shape(shape));
    };
    Ok(())
}

pub fn list<'v>(shape: &ShapeIr, value: &'v Value) -> Result<&'v [Value], EncodeError> {
    let Value::List(items) = value else {
        return Err(EncodeError::shape(shape));
    };
    Ok(items)
}

pub fn map<'v>(
    shape: &ShapeIr,
    value: &'v Value,
) -> Result<Vec<(&'v str, &'v Value)>, EncodeError> {
    let Value::Map(entries) = value else {
        return Err(EncodeError::shape(shape));
    };
    entries
        .iter()
        .map(|(key, item_value)| match key {
            Key::Name(name) => Ok((name.as_str(), item_value)),
            Key::Field(_) => Err(EncodeError::shape(shape)),
        })
        .collect()
}

pub fn structure<'s, 'v>(
    shape: &'s ShapeIr,
    value: &'v Value,
) -> Result<Vec<(&'s MemberIr, &'v Value)>, EncodeError> {
    let Value::Map(fields) = value else {
        return Err(EncodeError::shape(shape));
    };
    members(shape, fields, UNKNOWN_MEMBER)
}

pub fn members<'s, 'v>(
    shape: &'s ShapeIr,
    fields: &'v BTreeMap<Key, Value>,
    unknown: &str,
) -> Result<Vec<(&'s MemberIr, &'v Value)>, EncodeError> {
    let present = fields
        .iter()
        .map(|(key, value)| match key {
            Key::Field(field) => shape
                .member_by_field(*field)
                .map(|(_, member)| (member, value))
                .ok_or_else(|| EncodeError::invalid(unknown)),
            Key::Name(_) => Err(EncodeError::invalid(unknown)),
        })
        .collect::<Result<Vec<_>, EncodeError>>()?;
    let absent = shape
        .members
        .iter()
        .find(|member| member.required && !fields.contains_key(&Key::Field(member.field)));
    match absent {
        Some(member) => Err(EncodeError::missing(member)),
        None => Ok(present),
    }
}

pub fn union<'s, 'v>(
    shape: &'s ShapeIr,
    value: &'v Value,
) -> Result<(&'s MemberIr, &'v Value), EncodeError> {
    let Value::Map(fields) = value else {
        return Err(EncodeError::shape(shape));
    };
    let mut entries = fields.iter();
    match (entries.next(), entries.next()) {
        (Some((Key::Field(field), matched_value)), None) => shape
            .member_by_field(*field)
            .map(|(_, member)| (member, matched_value))
            .ok_or_else(|| EncodeError::shape(shape)),
        _ => Err(EncodeError::shape(shape)),
    }
}

#[cfg(test)]
mod integer_tests;

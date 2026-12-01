use super::DecodeError;
use crate::response::timestamp;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use inventory_core::{
    catalog::TimestampFormat,
    record::{Float, RecordBuilder, ValueRef},
};
use std::borrow::Cow;

pub(super) enum Scalar<'a> {
    Text(Cow<'a, str>),
    Bytes(Vec<u8>),
    Bool(bool),
    Int(i64),
    Float(f64),
    Time(inventory_core::record::Time),
    Null,
}

impl Scalar<'_> {
    pub fn write(
        self,
        builder: &mut RecordBuilder,
        key: Option<inventory_core::record::KeyRef<'_>>,
    ) -> Result<(), DecodeError> {
        match self {
            Self::Text(value) => builder.scalar(key, ValueRef::Text(&value))?,
            Self::Bytes(value) => builder.scalar(key, ValueRef::Bytes(&value))?,
            Self::Bool(value) => builder.scalar(key, ValueRef::Bool(value))?,
            Self::Int(value) => builder.scalar(key, ValueRef::Int(value))?,
            Self::Float(value) => builder.scalar(key, ValueRef::Float(Float::new(value)))?,
            Self::Time(value) => builder.scalar(key, ValueRef::Time(value))?,
            Self::Null => builder.scalar(key, ValueRef::Null)?,
        }
        Ok(())
    }
}

pub(super) fn parse<'a>(
    kind: &str,
    value: Cow<'a, str>,
    format: Option<TimestampFormat>,
) -> Result<Scalar<'a>, DecodeError> {
    match kind {
        "string" | "enum" => Ok(Scalar::Text(value)),
        "blob" => STANDARD
            .decode(value.trim())
            .map(Scalar::Bytes)
            .map_err(|_| DecodeError::Invalid("invalid XML blob")),
        "boolean" => boolean(value.trim()).map(Scalar::Bool),
        "intEnum" | "byte" | "short" | "integer" | "long" | "bigInteger" => value
            .trim()
            .parse()
            .map(Scalar::Int)
            .map_err(|_| DecodeError::Invalid("invalid XML integer")),
        "float" | "double" => float(value.trim()).map(Scalar::Float),
        "timestamp" => timestamp::parse(value.trim(), format.or(Some(TimestampFormat::DateTime)))
            .map(Scalar::Time),
        "unit" => Ok(Scalar::Null),
        _ => Err(DecodeError::Unsupported("XML scalar kind")),
    }
}

fn boolean(value: &str) -> Result<bool, DecodeError> {
    match value {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(DecodeError::Invalid("invalid XML boolean")),
    }
}

fn float(value: &str) -> Result<f64, DecodeError> {
    match value {
        "NaN" => Ok(f64::NAN),
        "Infinity" => Ok(f64::INFINITY),
        "-Infinity" => Ok(f64::NEG_INFINITY),
        text => text
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or(DecodeError::Invalid("invalid XML float")),
    }
}

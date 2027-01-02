use super::SqlValue;

#[derive(Debug, thiserror::Error)]
pub enum BinaryError {
    #[error("column {column:?} has unsupported PostgreSQL type {type_name:?}; cast to text")]
    UnsupportedType { column: String, type_name: String },
    #[error("invalid PostgreSQL value: {0}")]
    InvalidValue(&'static str),
    #[error("SQL result allocation failed")]
    Allocation,
}
use std::io::{Cursor, Write};

pub(super) enum Kind {
    Bool,
    Int2,
    Int4,
    Int8,
    Float4,
    Float8,
    Text,
    Bytea,
    Timestamptz,
    Json,
    Jsonb,
}

impl Kind {
    pub(super) fn parse(column: &str, name: &str) -> Result<Self, BinaryError> {
        match name {
            "BOOL" => Ok(Self::Bool),
            "INT2" => Ok(Self::Int2),
            "INT4" => Ok(Self::Int4),
            "INT8" => Ok(Self::Int8),
            "FLOAT4" => Ok(Self::Float4),
            "FLOAT8" => Ok(Self::Float8),
            "TEXT" | "VARCHAR" | "NAME" => Ok(Self::Text),
            "BYTEA" => Ok(Self::Bytea),
            "TIMESTAMPTZ" => Ok(Self::Timestamptz),
            "JSON" => Ok(Self::Json),
            "JSONB" => Ok(Self::Jsonb),
            _ => Err(BinaryError::UnsupportedType {
                column: column.to_owned(),
                type_name: name.to_owned(),
            }),
        }
    }

    pub(super) fn decode(self, bytes: &[u8]) -> Result<SqlValue, BinaryError> {
        match self {
            Self::Bool => match bytes {
                [0] => Ok(SqlValue::Bool(false)),
                [1] => Ok(SqlValue::Bool(true)),
                _ => Err(BinaryError::InvalidValue("bool")),
            },
            Self::Int2 => Ok(SqlValue::Int(i64::from(i16::from_be_bytes(array(bytes)?)))),
            Self::Int4 => Ok(SqlValue::Int(i64::from(i32::from_be_bytes(array(bytes)?)))),
            Self::Int8 => Ok(SqlValue::Int(i64::from_be_bytes(array(bytes)?))),
            Self::Float4 => Ok(SqlValue::Real(float4(f32::from_be_bytes(array(bytes)?))?)),
            Self::Float8 => Ok(SqlValue::Real(f64::from_be_bytes(array(bytes)?))),
            Self::Text => Ok(SqlValue::Text(text(bytes)?)),
            Self::Bytea => {
                let mut owned = Vec::new();
                owned
                    .try_reserve_exact(bytes.len())
                    .map_err(|_| BinaryError::Allocation)?;
                owned.extend_from_slice(bytes);
                Ok(SqlValue::Bytes(owned))
            }
            Self::Timestamptz => timestamp(i64::from_be_bytes(array(bytes)?)),
            Self::Json => Ok(SqlValue::Json(text(bytes)?)),
            Self::Jsonb => match bytes.split_first() {
                Some((1, json)) => Ok(SqlValue::Json(text(json)?)),
                _ => Err(BinaryError::InvalidValue("jsonb version")),
            },
        }
    }
}

fn float4(value: f32) -> Result<f64, BinaryError> {
    let mut decimal = Cursor::new([0_u8; 64]);
    write!(&mut decimal, "{value}").map_err(|_| BinaryError::InvalidValue("float4 decimal"))?;
    let length = usize::try_from(decimal.position())
        .map_err(|_| BinaryError::InvalidValue("float4 decimal length"))?;
    let bytes = decimal
        .get_ref()
        .get(..length)
        .ok_or(BinaryError::InvalidValue("float4 decimal length"))?;
    std::str::from_utf8(bytes)
        .map_err(|_| BinaryError::InvalidValue("float4 decimal UTF-8"))?
        .parse()
        .map_err(|_| BinaryError::InvalidValue("float4 decimal"))
}

fn array<const N: usize>(bytes: &[u8]) -> Result<[u8; N], BinaryError> {
    bytes
        .try_into()
        .map_err(|_| BinaryError::InvalidValue("binary length"))
}

fn text(bytes: &[u8]) -> Result<String, BinaryError> {
    let text = std::str::from_utf8(bytes).map_err(|_| BinaryError::InvalidValue("UTF-8"))?;
    let mut owned = String::new();
    owned
        .try_reserve_exact(text.len())
        .map_err(|_| BinaryError::Allocation)?;
    owned.push_str(text);
    Ok(owned)
}

fn timestamp(micros: i64) -> Result<SqlValue, BinaryError> {
    if matches!(micros, i64::MIN | i64::MAX) {
        return Err(BinaryError::InvalidValue("infinite timestamp; cast to text"));
    }
    let seconds = micros
        .div_euclid(1_000_000)
        .checked_add(946_684_800)
        .ok_or(BinaryError::InvalidValue("timestamp overflow"))?;
    let converted_micros = u32::try_from(micros.rem_euclid(1_000_000))
        .map_err(|_| BinaryError::InvalidValue("timestamp fraction"))?;
    Ok(SqlValue::Timestamp {
        seconds,
        micros: converted_micros,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_float4_when_decoding_then_shortest_decimal_is_preserved() {
        for (single, expected) in [
            (1.1_f32, 1.1_f64),
            (-1.1, -1.1),
            (0.0, 0.0),
            (-0.0, -0.0),
            (f32::MAX, 3.402_823_5e38),
            (f32::MIN, -3.402_823_5e38),
            (f32::MIN_POSITIVE, 1.175_494_4e-38),
            (f32::from_bits(1), 1e-45),
            (f32::INFINITY, f64::INFINITY),
            (f32::NEG_INFINITY, f64::NEG_INFINITY),
        ] {
            assert_eq!(
                float4(single).ok().map(f64::to_bits),
                Some(expected.to_bits())
            );
        }
        assert!(float4(f32::NAN).is_ok_and(f64::is_nan));
    }

    #[test]
    fn given_infinite_timestamps_when_decoding_then_cast_guidance_is_explicit() {
        for micros in [i64::MIN, i64::MAX] {
            assert_eq!(
                timestamp(micros)
                    .err()
                    .map(|error| error.to_string())
                    .as_deref(),
                Some("invalid PostgreSQL value: infinite timestamp; cast to text")
            );
        }
    }

    #[test]
    fn given_malformed_binary_values_when_decoding_then_exact_errors_are_returned() {
        let cases: &[(&str, &[u8], &str)] = &[
            ("BOOL", &[2], "bool"),
            ("BOOL", &[255], "bool"),
            ("BOOL", &[], "bool"),
            ("JSONB", &[0, b'{', b'}'], "jsonb version"),
            ("JSONB", &[2, b'{', b'}'], "jsonb version"),
            ("JSONB", &[], "jsonb version"),
            ("INT2", &[0], "binary length"),
            ("INT2", &[0; 3], "binary length"),
            ("INT4", &[0; 3], "binary length"),
            ("INT4", &[0; 5], "binary length"),
            ("INT8", &[0; 7], "binary length"),
            ("INT8", &[0; 9], "binary length"),
        ];
        for (name, bytes, reason) in cases {
            let error = Kind::parse("test", name)
                .and_then(|kind| kind.decode(bytes))
                .err();
            assert_eq!(
                error.as_ref().map(ToString::to_string),
                Some(format!("invalid PostgreSQL value: {reason}")),
                "{name}"
            );
            assert!(matches!(error, Some(BinaryError::InvalidValue(actual)) if actual == *reason));
        }
    }
}

#[cfg(test)]
mod conversion_tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn unknown_type_preserves_column_and_type() {
        assert!(
            matches!(Kind::parse("cost", "NUMERIC"), Err(BinaryError::UnsupportedType { column, type_name }) if column == "cost" && type_name == "NUMERIC")
        );
    }

    #[test]
    fn jsonb_version_one_requires_utf8() {
        assert!(matches!(
            Kind::Jsonb.decode(&[1, 255]),
            Err(BinaryError::InvalidValue("UTF-8"))
        ));
    }

    proptest! {
        #[test]
        fn int8_round_trips(value in any::<i64>()) {
            prop_assert_eq!(Kind::Int8.decode(&value.to_be_bytes()).ok(), Some(SqlValue::Int(value)));
        }

        #[test]
        fn text_aliases_round_trip(value in any::<String>()) {
            for name in ["NAME", "VARCHAR", "TEXT"] {
                let decoded = Kind::parse("label", name).and_then(|kind| kind.decode(value.as_bytes()));
                prop_assert_eq!(decoded.ok(), Some(SqlValue::Text(value.clone())));
            }
        }

        #[test]
        fn finite_timestamp_round_trips(micros in (i64::MIN + 1)..i64::MAX) {
            let decoded = Kind::Timestamptz.decode(&micros.to_be_bytes());
            let Ok(SqlValue::Timestamp { seconds, micros: fraction }) = decoded else {
                return Err(TestCaseError::fail("expected finite timestamp"));
            };
            prop_assert!(fraction < 1_000_000);
            let restored = i128::from(seconds).checked_sub(946_684_800)
                .and_then(|elapsed| elapsed.checked_mul(1_000_000))
                .and_then(|whole| whole.checked_add(i128::from(fraction)));
            prop_assert_eq!(restored, Some(i128::from(micros)));
        }
    }
}

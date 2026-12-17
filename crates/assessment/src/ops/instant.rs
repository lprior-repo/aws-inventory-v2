use inventory_core::inventory::EpochMillis;
use thiserror::Error;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

mod decision;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum InstantError {
    #[error("timestamp is not valid RFC 3339")]
    Invalid,
    #[error("timestamp precision is finer than milliseconds")]
    Precision,
    #[error("timestamp exceeds the supported input bound")]
    TooLong,
    #[error("timestamp predates the Unix epoch")]
    BeforeEpoch,
    #[error("timestamp is outside the supported millisecond range")]
    OutOfRange,
}

pub fn parse_utc(value: &str) -> Result<EpochMillis, InstantError> {
    if !decision::within_input_bound(value.len()) {
        return Err(InstantError::TooLong);
    }
    let parsed = OffsetDateTime::parse(value, &Rfc3339).map_err(|_| InstantError::Invalid)?;
    validate_seconds(value)?;
    let milliseconds = parsed.unix_timestamp_nanos() / 1_000_000;
    let millis = i64::try_from(milliseconds).map_err(|_| InstantError::OutOfRange)?;
    EpochMillis::new(millis).map_err(|_| InstantError::BeforeEpoch)
}

fn validate_seconds(value: &str) -> Result<(), InstantError> {
    let (_, time) = value.split_once(['T', 't']).ok_or(InstantError::Invalid)?;
    if time.as_bytes().get(6..8) == Some(b"60") {
        return Err(InstantError::Invalid);
    }
    let Some((_, fraction)) = time.split_once('.') else {
        return Ok(());
    };
    let (digits, _) = fraction
        .split_once(['Z', 'z', '+', '-'])
        .ok_or(InstantError::Invalid)?;
    if !decision::has_millisecond_precision(digits.trim_end_matches('0').len()) {
        return Err(InstantError::Precision);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{InstantError, parse_utc};

    #[test]
    fn offsets_preserve_exact_milliseconds_and_reject_unrepresentable_values() {
        for input in [
            "2031-04-05T12:00:00.125Z",
            "2031-04-05T14:00:00.125+02:00",
            "2031-04-05T12:00:00.1250Z",
        ] {
            assert_eq!(
                parse_utc(input).map(|time| time.value()),
                Ok(1_933_156_800_125)
            );
        }
        assert_eq!(
            parse_utc("2031-02-30T00:00:00Z"),
            Err(InstantError::Invalid)
        );
        for input in [
            "2031-04-05T12:00:00.0005Z",
            "2031-04-05T12:00:00.0000001Z",
            "2031-04-05T12:00:00.1251Z",
            "2031-04-05T12:00:00.1250000001Z",
        ] {
            assert_eq!(parse_utc(input), Err(InstantError::Precision));
        }
        assert_eq!(
            parse_utc("1969-12-31T23:59:59.999Z"),
            Err(InstantError::BeforeEpoch)
        );
        assert_eq!(parse_utc(&"x".repeat(256)), Err(InstantError::Invalid));
        assert_eq!(parse_utc(&"x".repeat(257)), Err(InstantError::TooLong));
    }

    #[test]
    fn leap_seconds_cannot_collapse_into_the_previous_millisecond() {
        for unsupported in [
            "2016-12-31T23:59:60Z",
            "2016-12-31t23:59:60.000z",
            "2017-01-01T00:59:60+01:00",
        ] {
            assert_eq!(parse_utc(unsupported), Err(InstantError::Invalid));
        }
        assert_eq!(
            parse_utc("2016-12-31T23:59:59.999Z").map(|time| time.value()),
            Ok(1_483_228_799_999)
        );
        assert_eq!(
            parse_utc("2017-01-01T00:00:00Z").map(|time| time.value()),
            Ok(1_483_228_800_000)
        );
    }
}

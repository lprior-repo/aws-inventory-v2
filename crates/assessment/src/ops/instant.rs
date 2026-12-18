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
    let nanos = observe_rfc3339_utc_nanos(value)?;
    let millis = decision::checked_epoch_nanos_to_millis(nanos).map_err(|error| match error {
        decision::EpochConversionError::Submillisecond => InstantError::Precision,
        decision::EpochConversionError::BeforeEpoch => InstantError::BeforeEpoch,
        decision::EpochConversionError::OutOfRange => InstantError::OutOfRange,
    })?;
    EpochMillis::new(millis).map_err(|_| InstantError::BeforeEpoch)
}

pub(super) fn observe_rfc3339_utc_nanos(value: &str) -> Result<i128, InstantError> {
    if !decision::within_input_bound(value.len()) {
        return Err(InstantError::TooLong);
    }
    let parsed = observe_parser_result(
        OffsetDateTime::parse(value, &Rfc3339),
        OffsetDateTime::unix_timestamp_nanos,
    )
    .map_err(|_| InstantError::Invalid)?;
    validate_seconds(value)?;
    Ok(parsed)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        match parsed {
            Ok(value) => observe.requires((value,)),
            Err(_) => true,
        },
    ensures
        match (parsed, result) {
            (Ok(value), Ok(observation)) => observe.ensures((value,), Some(observation)),
            (Err(error), Err(observed_error)) => observed_error == error,
            _ => false,
        },
))]
fn observe_parser_result<T, U, E>(
    parsed: Result<T, E>,
    observe: impl FnOnce(T) -> U,
) -> Result<U, E> {
    match parsed {
        Ok(value) => Ok(observe(value)),
        Err(error) => Err(error),
    }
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

#[cfg(kani)]
mod verification {
    use super::observe_parser_result;

    #[kani::proof]
    fn parser_result_preserves_errors_and_observes_successes() {
        let parsed: Result<u8, u8> = kani::any();
        kani::cover!(parsed.is_ok(), "successful parser result reachable");
        kani::cover!(parsed.is_err(), "failed parser result reachable");
        let observed = observe_parser_result(parsed, |value| u16::from(value));
        match parsed {
            Ok(value) => assert_eq!(observed, Ok(u16::from(value))),
            Err(error) => assert_eq!(observed, Err(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InstantError, decision, parse_utc};

    #[test]
    fn epoch_conversion_preserves_exact_millisecond_boundaries() {
        let minimum = i128::from(i64::MIN)
            .checked_mul(1_000_000)
            .expect("constant boundary fits i128");
        let below_minimum = minimum
            .checked_sub(1_000_000)
            .expect("constant boundary fits i128");
        let maximum = i128::from(i64::MAX)
            .checked_mul(1_000_000)
            .expect("constant boundary fits i128");
        let above_maximum = maximum
            .checked_add(1_000_000)
            .expect("constant boundary fits i128");
        assert_eq!(
            decision::checked_epoch_nanos_to_millis(below_minimum),
            Err(decision::EpochConversionError::OutOfRange)
        );
        assert_eq!(
            decision::checked_epoch_nanos_to_millis(minimum),
            Err(decision::EpochConversionError::BeforeEpoch)
        );
        assert_eq!(
            decision::checked_epoch_nanos_to_millis(-1),
            Err(decision::EpochConversionError::Submillisecond)
        );
        assert_eq!(
            decision::checked_epoch_nanos_to_millis(-1_000_000),
            Err(decision::EpochConversionError::BeforeEpoch)
        );
        assert_eq!(decision::checked_epoch_nanos_to_millis(0), Ok(0));
        assert_eq!(decision::checked_epoch_nanos_to_millis(1_000_000), Ok(1));
        assert_eq!(
            decision::checked_epoch_nanos_to_millis(maximum),
            Ok(i64::MAX)
        );
        assert_eq!(
            decision::checked_epoch_nanos_to_millis(above_maximum),
            Err(decision::EpochConversionError::OutOfRange)
        );
    }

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
        assert_eq!(
            parse_utc("1970-01-01T00:00:00Z").map(|time| time.value()),
            Ok(0)
        );
        assert_eq!(parse_utc(&"x".repeat(256)), Err(InstantError::Invalid));
        assert_eq!(parse_utc(&"x".repeat(257)), Err(InstantError::TooLong));
    }

    #[test]
    fn maximum_length_timestamp_is_accepted_and_adjacent_length_is_rejected() {
        let mut timestamp = String::from("2031-04-05T12:00:00.125");
        timestamp.extend(std::iter::repeat('0').take(232));
        timestamp.push('Z');
        assert_eq!(timestamp.len(), 256);
        assert_eq!(
            parse_utc(&timestamp).map(|time| time.value()),
            Ok(1_933_156_800_125)
        );
        timestamp.push('0');
        assert_eq!(timestamp.len(), 257);
        assert_eq!(parse_utc(&timestamp), Err(InstantError::TooLong));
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

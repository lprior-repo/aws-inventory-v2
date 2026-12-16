use inventory_core::EpochMillis;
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
    reject_submillisecond_precision(value)?;
    let parsed = OffsetDateTime::parse(value, &Rfc3339).map_err(|_| InstantError::Invalid)?;
    let milliseconds = parsed.unix_timestamp_nanos() / 1_000_000;
    let millis = i64::try_from(milliseconds).map_err(|_| InstantError::OutOfRange)?;
    EpochMillis::new(millis).map_err(|_| InstantError::BeforeEpoch)
}

fn reject_submillisecond_precision(value: &str) -> Result<(), InstantError> {
    let time_start = value
        .find(|character| character == 'T' || character == 't')
        .map(|index| index + 1)
        .ok_or(InstantError::Invalid)?;
    let time = value.get(time_start..).ok_or(InstantError::Invalid)?;
    let fraction_start = time.find('.');
    let Some(fraction_start) = fraction_start else {
        return Ok(());
    };
    let fraction = time
        .get(fraction_start + 1..)
        .ok_or(InstantError::Invalid)?;
    let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
    if !decision::has_millisecond_precision(digits) {
        return Err(InstantError::Precision);
    }
    Ok(())
}

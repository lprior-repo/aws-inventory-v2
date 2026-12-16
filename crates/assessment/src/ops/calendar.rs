use thiserror::Error;
use time::{Date, Month};

pub type CalendarDate = time::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MilestoneKind {
    Deprecation,
    Block,
    StandardSupportEnd,
    ExtendedSupportEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum LifecycleInputError {
    #[error("invalid ISO calendar date")]
    InvalidDate,
    #[error("runtime identifier is not configured")]
    UnsupportedRuntime,
    #[error("EKS Kubernetes version is invalid")]
    InvalidEksVersion,
    #[error("RDS engine version is ambiguous")]
    AmbiguousEngineVersion,
    #[error("RDS engine version is malformed")]
    InvalidEngineVersion,
    #[error("RDS engine identifier is malformed")]
    InvalidEngineId,
    #[error("milestone kind is not valid for this lifecycle")]
    UnsupportedMilestoneKind,
    #[error("lifecycle row is missing source provenance")]
    MissingSourceId,
}

pub fn parse_date(value: &str) -> Result<CalendarDate, LifecycleInputError> {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes
            .iter()
            .enumerate()
            .any(|(index, byte)| index != 4 && index != 7 && !byte.is_ascii_digit())
    {
        return Err(LifecycleInputError::InvalidDate);
    }
    let year = parse_year(value.get(0..4).ok_or(LifecycleInputError::InvalidDate)?)?;
    let month = parse_two(value.get(5..7).ok_or(LifecycleInputError::InvalidDate)?)?;
    let day = parse_two(value.get(8..10).ok_or(LifecycleInputError::InvalidDate)?)?;
    let month = Month::try_from(month).map_err(|_| LifecycleInputError::InvalidDate)?;
    Date::from_calendar_date(year, month, day).map_err(|_| LifecycleInputError::InvalidDate)
}

fn parse_year(text: &str) -> Result<i32, LifecycleInputError> {
    let mut value = 0_i32;
    for byte in text.bytes() {
        if !byte.is_ascii_digit() {
            return Err(LifecycleInputError::InvalidDate);
        }
        value = value * 10 + i32::from(byte - b'0');
    }
    Ok(value)
}

fn parse_two(text: &str) -> Result<u8, LifecycleInputError> {
    let mut bytes = text.bytes();
    let first = bytes.next().ok_or(LifecycleInputError::InvalidDate)?;
    let second = bytes.next().ok_or(LifecycleInputError::InvalidDate)?;
    if bytes.next().is_some() || !first.is_ascii_digit() || !second.is_ascii_digit() {
        return Err(LifecycleInputError::InvalidDate);
    }
    Ok((first - b'0') * 10 + (second - b'0'))
}

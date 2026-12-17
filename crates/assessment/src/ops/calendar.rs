use thiserror::Error;
use time::{Date, Month};

pub type CalendarDate = time::Date;

pub const MAX_SOURCE_ID_BYTES: usize = 4096;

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
    #[error("lifecycle source provenance exceeds the byte limit")]
    SourceIdTooLong,
    #[error("lifecycle row allocation failed")]
    Allocation,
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
    let year = parse_digits(value.get(0..4))?;
    let month = Month::try_from(parse_digits::<u8>(value.get(5..7))?)
        .map_err(|_| LifecycleInputError::InvalidDate)?;
    let day = parse_digits(value.get(8..10))?;
    Date::from_calendar_date(year, month, day).map_err(|_| LifecycleInputError::InvalidDate)
}

fn parse_digits<T: std::str::FromStr>(text: Option<&str>) -> Result<T, LifecycleInputError> {
    text.and_then(|digits| digits.parse().ok())
        .ok_or(LifecycleInputError::InvalidDate)
}

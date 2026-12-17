use thiserror::Error;
use time::{Date, Month};

pub(super) mod decision;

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
    let (year, month, day) = decision::parse_iso_date_components(value.as_bytes())
        .ok_or(LifecycleInputError::InvalidDate)?;
    let month = Month::try_from(month).map_err(|_| LifecycleInputError::InvalidDate)?;
    Date::from_calendar_date(year, month, day).map_err(|_| LifecycleInputError::InvalidDate)
}

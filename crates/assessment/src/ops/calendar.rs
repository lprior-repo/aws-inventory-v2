use thiserror::Error;
use time::{Date, Month};

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

pub(super) mod decision;

pub type CalendarDate = time::Date;
pub(super) type DateComponents = (i32, u8, u8);

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_SOURCE_ID_BYTES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MilestoneKind {
    Deprecation,
    Block,
    StandardSupportEnd,
    ExtendedSupportEnd,
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    parse_date_with(value, observe_time_date)
}

pub(super) fn observe_time_date(
    (year, month, day): DateComponents,
) -> Option<(CalendarDate, DateComponents)> {
    let converted_month = Month::try_from(month).ok()?;
    let date = Date::from_calendar_date(year, converted_month, day).ok()?;
    let (next_year, next_month, next_day) = date.to_calendar_date();
    Some((date, (next_year, u8::from(next_month), next_day)))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        match decision::spec_iso_date(value.spec_bytes()) {
            None => true,
            Some(expected) => construct.requires((expected,)),
        },
    ensures
        match (decision::spec_iso_date(value.spec_bytes()), result) {
            (None, _) => result == Err(LifecycleInputError::InvalidDate),
            (Some(expected), Ok(date)) => construct.ensures((expected,), Some((date, expected))),
            (Some(expected), Err(error)) => error == LifecycleInputError::InvalidDate
                && (construct.ensures((expected,), None)
                    || exists|date: D, actual: DateComponents|
                        #[trigger] construct.ensures((expected,), Some((date, actual)))
                            && actual != expected),
        },
))]
pub(super) fn parse_date_with<D>(
    value: &str,
    construct: impl FnOnce(DateComponents) -> Option<(D, DateComponents)>,
) -> Result<D, LifecycleInputError> {
    let Some(expected) = decision::parse_iso_date_components(value.as_bytes()) else {
        return Err(LifecycleInputError::InvalidDate);
    };
    let Some((date, actual)) = construct(expected) else {
        return Err(LifecycleInputError::InvalidDate);
    };
    if actual.0 == expected.0 && actual.1 == expected.1 && actual.2 == expected.2 {
        Ok(date)
    } else {
        Err(LifecycleInputError::InvalidDate)
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(32)]
fn admitted_iso_date_round_trips_through_time() {
    let bytes: [u8; 10] = kani::any();
    let Some(expected) = decision::parse_iso_date_components(&bytes) else {
        return;
    };
    let value = core::str::from_utf8(&bytes);
    assert!(value.is_ok());
    let Ok(value) = value else {
        return;
    };
    let result = parse_date(value);
    assert!(result.is_ok());
    let Ok(date) = result else {
        return;
    };
    let (year, month, day) = date.to_calendar_date();
    assert_eq!((year, u8::from(month), day), expected);
    kani::cover!(expected == (0, 2, 29), "year zero leap day is published");
    kani::cover!(
        expected == (2032, 2, 29),
        "non-century leap day is published"
    );
    kani::cover!(expected == (9999, 12, 31), "last ISO date is published");
}

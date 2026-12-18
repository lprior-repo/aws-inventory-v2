use super::{EksExposure, EksExposureUnknownReason, assess_eks_exposure};
use crate::ops::calendar::{LifecycleInputError, parse_date};
use crate::ops::eks_lifecycle::{EksCalendarRow, EksMilestone, parse_eks_milestone};
use std::error::Error;

type Date = crate::ops::calendar::CalendarDate;

fn date(value: &str) -> Result<Date, LifecycleInputError> {
    parse_date(value)
}

fn milestone(
    version: &str,
    standard_support_end: &str,
    extended_support_end: Option<&str>,
) -> Result<EksMilestone, LifecycleInputError> {
    parse_eks_milestone(&EksCalendarRow {
        version,
        standard_support_end,
        extended_support_end,
    })
}

#[test]
fn classifies_standard_extended_and_end_of_support_boundaries() -> Result<(), Box<dyn Error>> {
    let milestone = milestone("1.30", "2031-04-05", Some("2031-10-05"))?;
    let version = milestone.version();
    let calendar = [milestone];
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-04")?
        ),
        EksExposure::StandardSupport {
            standard_support_end: date("2031-04-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-05")?
        ),
        EksExposure::StandardSupport {
            standard_support_end: date("2031-04-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-06")?
        ),
        EksExposure::ExtendedSupport {
            standard_support_end: date("2031-04-05")?,
            extended_support_end: date("2031-10-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-10-05")?
        ),
        EksExposure::ExtendedSupport {
            standard_support_end: date("2031-04-05")?,
            extended_support_end: date("2031-10-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-10-06")?
        ),
        EksExposure::EndOfSupport {
            standard_support_end: date("2031-04-05")?,
            extended_support_end: date("2031-10-05")?,
        }
    );
    Ok(())
}

#[test]
fn missing_duplicate_and_invalid_calendar_entries_remain_unknown() -> Result<(), Box<dyn Error>> {
    let valid = milestone("1.30", "2031-04-05", Some("2031-10-05"))?;
    let version = valid.version();
    let valid_calendar = [valid];
    assert!(matches!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &valid_calendar,
            date("2031-04-05")?
        ),
        EksExposure::StandardSupport { .. }
    ));

    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &[],
            date("2031-04-05")?
        ),
        EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
    );
    let other_version = milestone("1.31", "2031-04-05", Some("2031-10-05"))?;
    assert_eq!(
        assess_eks_exposure(
            &other_version.version(),
            Some(date("2031-04-01")?),
            &valid_calendar,
            date("2031-04-05")?
        ),
        EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
    );

    let duplicate = milestone("1.30", "2031-04-05", Some("2031-10-05"))?;
    let [original] = valid_calendar;
    let duplicate_calendar = [original, duplicate];
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &duplicate_calendar,
            date("2031-04-05")?,
        ),
        EksExposure::Unknown(EksExposureUnknownReason::AmbiguousCalendarVersion)
    );

    let invalid_window = milestone("1.30", "2031-04-05", Some("2031-04-05"))?;
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &[invalid_window],
            date("2031-04-06")?
        ),
        EksExposure::Unknown(EksExposureUnknownReason::InvalidSupportWindow)
    );
    Ok(())
}

#[test]
fn assessment_before_release_is_unknown() -> Result<(), Box<dyn Error>> {
    let milestone = milestone("1.30", "2031-04-05", Some("2031-10-05"))?;
    let version = milestone.version();
    let calendar = [milestone];
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-03-31")?,
        ),
        EksExposure::Unknown(EksExposureUnknownReason::VersionNotYetReleased)
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-01")?,
        ),
        EksExposure::StandardSupport {
            standard_support_end: date("2031-04-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(&version, None, &calendar, date("2031-04-05")?,),
        EksExposure::Unknown(EksExposureUnknownReason::ReleaseDateUnavailable)
    );
    Ok(())
}

#[test]
fn standard_only_calendar_does_not_claim_post_standard_support() -> Result<(), Box<dyn Error>> {
    let milestone = milestone("1.30", "2031-04-05", None)?;
    let version = milestone.version();
    let calendar = [milestone];
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-05")?
        ),
        EksExposure::StandardSupport {
            standard_support_end: date("2031-04-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-06")?
        ),
        EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar)
    );
    Ok(())
}

#[test]
fn unknown_after_success_has_no_stale_dates() -> Result<(), Box<dyn Error>> {
    let milestone = milestone("1.30", "2031-04-05", Some("2031-10-05"))?;
    let version = milestone.version();
    let calendar = [milestone];
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &calendar,
            date("2031-04-05")?
        ),
        EksExposure::StandardSupport {
            standard_support_end: date("2031-04-05")?,
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(date("2031-04-01")?),
            &[],
            date("2031-04-05")?
        ),
        EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
    );
    Ok(())
}

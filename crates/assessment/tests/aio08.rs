#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::ops::calendar::{CalendarDate, LifecycleInputError, parse_date};
use inventory_assessment::ops::eks_exposure::{
    EksExposure, EksExposureAssessment, EksExposureDates, EksExposureUnknownReason,
    assess_eks_exposure, assess_eks_exposure_with_dates,
};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, EksMilestone, parse_eks_milestone};
use time::Month;

fn date(year: i32, month: Month, day: u8) -> CalendarDate {
    CalendarDate::from_calendar_date(year, month, day).expect("valid test date")
}

fn parsed_date(value: &str) -> CalendarDate {
    parse_date(value).expect("valid test date")
}

fn milestone(
    version: &str,
    standard_support_end: &str,
    extended_support_end: Option<&str>,
) -> EksMilestone {
    parse_eks_milestone(&EksCalendarRow {
        version,
        standard_support_end,
        extended_support_end,
    })
    .expect("valid test milestone")
}

#[test]
fn standard_support_includes_its_boundary_and_preserves_the_date() {
    let calendar = [milestone("1.30", "2025-07-23", Some("2026-07-23"))];
    let version = calendar[0].version();
    let release_date = date(2024, Month::May, 23);
    let standard_support_end = date(2025, Month::July, 23);
    let extended_support_end = date(2026, Month::July, 23);

    assert_eq!(
        assess_eks_exposure_with_dates(
            &version,
            Some(release_date),
            &calendar,
            standard_support_end,
        ),
        EksExposureAssessment {
            exposure: EksExposure::StandardSupport {
                standard_support_end,
            },
            dates: EksExposureDates {
                release_date: Some(release_date),
                standard_support_end: Some(standard_support_end),
                extended_support_end: Some(extended_support_end),
            },
        }
    );
}

#[test]
fn support_phase_transitions_are_inclusive_at_each_published_end_date() {
    let calendar = [milestone("1.30", "2025-07-23", Some("2026-07-23"))];
    let version = calendar[0].version();
    let release_date = date(2024, Month::May, 23);
    let standard_support_end = date(2025, Month::July, 23);
    let extended_support_end = date(2026, Month::July, 23);

    let cases = [
        (
            date(2024, Month::May, 22),
            EksExposure::Unknown(EksExposureUnknownReason::VersionNotYetReleased),
        ),
        (
            release_date,
            EksExposure::StandardSupport {
                standard_support_end,
            },
        ),
        (
            date(2024, Month::May, 24),
            EksExposure::StandardSupport {
                standard_support_end,
            },
        ),
        (
            date(2025, Month::July, 22),
            EksExposure::StandardSupport {
                standard_support_end,
            },
        ),
        (
            standard_support_end,
            EksExposure::StandardSupport {
                standard_support_end,
            },
        ),
        (
            date(2025, Month::July, 24),
            EksExposure::ExtendedSupport {
                standard_support_end,
                extended_support_end,
            },
        ),
        (
            date(2026, Month::July, 22),
            EksExposure::ExtendedSupport {
                standard_support_end,
                extended_support_end,
            },
        ),
        (
            extended_support_end,
            EksExposure::ExtendedSupport {
                standard_support_end,
                extended_support_end,
            },
        ),
        (
            date(2026, Month::July, 24),
            EksExposure::EndOfSupport {
                standard_support_end,
                extended_support_end,
            },
        ),
    ];

    for (assessment_date, expected) in cases {
        assert_eq!(
            assess_eks_exposure(&version, Some(release_date), &calendar, assessment_date,),
            expected,
            "unexpected classification on {assessment_date}"
        );
    }
}

#[test]
fn unknown_version_is_not_classified_as_supported() {
    let calendar = [milestone("1.99", "2031-04-05", Some("2031-10-05"))];
    let unlisted_version = milestone("1.31", "2032-04-05", Some("2032-10-05")).version();

    assert_eq!(
        assess_eks_exposure(
            &unlisted_version,
            Some(parsed_date("2031-04-01")),
            &calendar,
            parsed_date("2031-01-01")
        ),
        EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
    );
}

#[test]
fn duplicate_version_is_unknown_even_when_milestones_differ() {
    let calendar = [
        milestone("1.99", "2031-04-05", Some("2031-10-05")),
        milestone("1.99", "2032-04-05", Some("2032-10-05")),
    ];
    let version = calendar[0].version();

    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(parsed_date("2031-04-01")),
            &calendar,
            date(2031, Month::January, 1)
        ),
        EksExposure::Unknown(EksExposureUnknownReason::AmbiguousCalendarVersion)
    );
}

#[test]
fn non_increasing_support_window_is_unknown() {
    for extended_end in ["2031-04-05", "2031-04-04"] {
        let calendar = [milestone("1.99", "2031-04-05", Some(extended_end))];
        let version = calendar[0].version();

        let release_date = Some(parsed_date("2031-04-01"));
        assert_eq!(
            assess_eks_exposure_with_dates(
                &version,
                release_date,
                &calendar,
                date(2031, Month::March, 1),
            ),
            EksExposureAssessment {
                exposure: EksExposure::Unknown(EksExposureUnknownReason::InvalidSupportWindow),
                dates: EksExposureDates {
                    release_date,
                    standard_support_end: Some(parsed_date("2031-04-05")),
                    extended_support_end: Some(parsed_date(extended_end)),
                },
            },
            "extended end {extended_end} must follow the standard end"
        );
    }
}

#[test]
fn standard_only_calendar_becomes_unknown_after_standard_support_ends() {
    let calendar = [milestone("1.99", "2031-04-05", None)];
    let version = calendar[0].version();

    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(parsed_date("2031-04-01")),
            &calendar,
            date(2031, Month::April, 5)
        ),
        EksExposure::StandardSupport {
            standard_support_end: date(2031, Month::April, 5),
        }
    );
    assert_eq!(
        assess_eks_exposure(
            &version,
            Some(parsed_date("2031-04-01")),
            &calendar,
            date(2031, Month::April, 6),
        ),
        EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar)
    );
}

#[test]
fn milestone_dates_require_a_unique_match_but_not_a_release_date() {
    let first = milestone("1.99", "2031-04-05", Some("2031-10-05"));
    let other = milestone("1.98", "2032-04-05", None);
    let duplicate = milestone("1.99", "2032-04-05", None);
    let version = first.version();
    let assessed = date(2031, Month::April, 5);
    let release = Some(parsed_date("2031-04-01"));
    let mut calendar = [first, other, duplicate];
    assert_eq!(
        assess_eks_exposure_with_dates(&version, None, &calendar[..2], assessed),
        EksExposureAssessment {
            exposure: EksExposure::Unknown(EksExposureUnknownReason::ReleaseDateUnavailable),
            dates: EksExposureDates {
                release_date: None,
                standard_support_end: Some(assessed),
                extended_support_end: Some(date(2031, Month::October, 5)),
            },
        }
    );
    for _ in 0..2 {
        calendar.reverse();
        assert_eq!(
            assess_eks_exposure_with_dates(&version, release, &calendar, assessed),
            EksExposureAssessment {
                exposure: EksExposure::Unknown(EksExposureUnknownReason::AmbiguousCalendarVersion),
                dates: EksExposureDates {
                    release_date: release,
                    standard_support_end: None,
                    extended_support_end: None,
                },
            }
        );
    }
}

#[test]
fn valid_unknown_and_replayed_inputs_have_independent_results() {
    let calendar = [milestone("1.99", "2031-04-05", Some("2031-10-05"))];
    let listed_version = calendar[0].version();
    let unlisted_version = milestone("1.31", "2032-04-05", None).version();
    let valid = EksExposure::StandardSupport {
        standard_support_end: date(2031, Month::April, 5),
    };
    let unknown = EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar);

    let valid_assessment = assess_eks_exposure_with_dates(
        &listed_version,
        Some(parsed_date("2031-04-01")),
        &calendar,
        date(2031, Month::April, 5),
    );
    assert_eq!(valid_assessment.exposure, valid);
    assert_eq!(
        valid_assessment.dates,
        EksExposureDates {
            release_date: Some(parsed_date("2031-04-01")),
            standard_support_end: Some(date(2031, Month::April, 5)),
            extended_support_end: Some(date(2031, Month::October, 5)),
        }
    );
    assert_eq!(
        assess_eks_exposure_with_dates(
            &unlisted_version,
            Some(parsed_date("2031-04-01")),
            &calendar,
            date(2031, Month::April, 5),
        ),
        EksExposureAssessment {
            exposure: unknown,
            dates: EksExposureDates {
                release_date: Some(parsed_date("2031-04-01")),
                standard_support_end: None,
                extended_support_end: None,
            },
        }
    );
    assert_eq!(
        assess_eks_exposure_with_dates(
            &listed_version,
            Some(parsed_date("2031-04-01")),
            &calendar,
            date(2031, Month::April, 5),
        ),
        valid_assessment
    );
}

#[test]
fn invalid_calendar_date_is_rejected_before_exposure_assessment() {
    let result = parse_eks_milestone(&EksCalendarRow {
        version: "1.30",
        standard_support_end: "2031-02-30",
        extended_support_end: Some("2031-10-05"),
    });

    assert_eq!(result, Err(LifecycleInputError::InvalidDate));
}

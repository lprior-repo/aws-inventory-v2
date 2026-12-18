use super::{EksExposure, EksExposureUnknownReason, assess_eks_exposure};
use crate::ops::calendar::{LifecycleInputError, parse_date};
use crate::ops::eks_lifecycle::{EksCalendarRow, EksMilestone, parse_eks_milestone};

fn milestone(version: &str, standard: &str, extended: Option<&str>) -> EksMilestone {
    match parse_eks_milestone(&EksCalendarRow {
        version,
        standard_support_end: standard,
        extended_support_end: extended,
    }) {
        Ok(milestone) => milestone,
        Err(_) => kani::assert(false, "bounded EKS milestone fixture must be valid"),
    }
}

fn date(value: &str) -> crate::ops::calendar::CalendarDate {
    match parse_date(value) {
        Ok(date) => date,
        Err(_) => kani::assert(false, "bounded ISO date fixture must be valid"),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn public_assessment_classifies_support_boundaries_and_unknowns() {
    kani::cover!(
        super::super::maintenance_calendar::MAX_CALENDAR_ENTRIES > 0,
        "configured calendar bound is positive",
    );
    let standard = milestone("1.30", "2031-04-05", Some("2031-10-05"));
    let duplicate = milestone("1.30", "2031-04-05", Some("2031-10-05"));
    let unknown_version = milestone("1.31", "2031-04-05", Some("2031-10-05"));
    let invalid_window = milestone("1.30", "2031-04-05", Some("2031-04-05"));
    let calendar = [standard];
    let cluster_version = calendar[0].version();
    let release_date = Some(date("2031-04-01"));
    let choice = kani::any::<u8>();

    match choice {
        0 => {
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-04-04"),
            );
            assert_eq!(
                result,
                EksExposure::StandardSupport {
                    standard_support_end: date("2031-04-05"),
                }
            );
            kani::cover!(
                choice == 0,
                "the day before standard support ends is standard"
            );
        }
        1 => {
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-04-05"),
            );
            assert_eq!(
                result,
                EksExposure::StandardSupport {
                    standard_support_end: date("2031-04-05"),
                }
            );
            kani::cover!(choice == 1, "the standard milestone date is standard");
        }
        2 => {
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-04-06"),
            );
            assert_eq!(
                result,
                EksExposure::ExtendedSupport {
                    standard_support_end: date("2031-04-05"),
                    extended_support_end: date("2031-10-05"),
                }
            );
            kani::cover!(
                choice == 2,
                "the day after standard support starts extended support"
            );
        }
        3 => {
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-10-05"),
            );
            assert_eq!(
                result,
                EksExposure::ExtendedSupport {
                    standard_support_end: date("2031-04-05"),
                    extended_support_end: date("2031-10-05"),
                }
            );
            kani::cover!(
                choice == 3,
                "the extended milestone date remains extended support"
            );
        }
        4 => {
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-10-06"),
            );
            assert_eq!(
                result,
                EksExposure::EndOfSupport {
                    standard_support_end: date("2031-04-05"),
                    extended_support_end: date("2031-10-05"),
                }
            );
            kani::cover!(
                choice == 4,
                "the day after extended support is end of support"
            );
        }
        5 => {
            let valid = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-04-05"),
            );
            assert!(matches!(valid, EksExposure::StandardSupport { .. }));
            let unknown_version = unknown_version.version();
            let missing = assess_eks_exposure(
                &unknown_version,
                Some(date("2031-04-01")),
                &calendar,
                date("2031-04-05"),
            );
            assert_eq!(
                missing,
                EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
            );
            assert_eq!(
                assess_eks_exposure(
                    &cluster_version,
                    Some(date("2031-04-01")),
                    &calendar,
                    date("2031-04-05")
                ),
                EksExposure::StandardSupport {
                    standard_support_end: date("2031-04-05"),
                }
            );
            kani::cover!(choice == 5, "a missing version after success is unknown");
        }
        6 => {
            let invalid_calendar = [invalid_window];
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &invalid_calendar,
                date("2031-04-06"),
            );
            assert_eq!(
                result,
                EksExposure::Unknown(EksExposureUnknownReason::InvalidSupportWindow)
            );
            kani::cover!(choice == 6, "a non-increasing support window is unknown");
        }
        7 => {
            let duplicate_calendar = [
                milestone("1.30", "2031-04-05", Some("2031-10-05")),
                duplicate,
            ];
            let result = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-01")),
                &duplicate_calendar,
                date("2031-04-05"),
            );
            assert_eq!(
                result,
                EksExposure::Unknown(EksExposureUnknownReason::AmbiguousCalendarVersion)
            );
            kani::cover!(choice == 7, "duplicate version milestones are unknown");
        }
        8 => {
            let invalid_entry = parse_eks_milestone(&EksCalendarRow {
                version: "1.x",
                standard_support_end: "2031-04-05",
                extended_support_end: Some("2031-10-05"),
            });
            assert_eq!(invalid_entry, Err(LifecycleInputError::InvalidEksVersion));
            kani::cover!(
                choice == 8,
                "invalid calendar version is rejected before assessment"
            );
        }
        9 => {
            let extended_boundary = assess_eks_exposure(
                &cluster_version,
                release_date,
                &calendar,
                date("2031-10-05"),
            );
            assert_eq!(
                extended_boundary,
                EksExposure::ExtendedSupport {
                    standard_support_end: date("2031-04-05"),
                    extended_support_end: date("2031-10-05"),
                }
            );
            kani::cover!(choice == 9, "the extended support boundary is inclusive");
        }
        10 => {
            let after_extended = assess_eks_exposure(
                &cluster_version,
                release_date,
                &calendar,
                date("2031-10-06"),
            );
            assert_eq!(
                after_extended,
                EksExposure::EndOfSupport {
                    standard_support_end: date("2031-04-05"),
                    extended_support_end: date("2031-10-05"),
                }
            );
            kani::cover!(
                choice == 10,
                "the day after extended support is end of support"
            );
        }
        11 => {
            let before_release = assess_eks_exposure(
                &cluster_version,
                Some(date("2031-04-05")),
                &calendar,
                date("2031-04-04"),
            );
            assert_eq!(
                before_release,
                EksExposure::Unknown(EksExposureUnknownReason::VersionNotYetReleased)
            );
            kani::cover!(choice == 11, "assessment before release is unknown");
        }
        12 => {
            let missing_release =
                assess_eks_exposure(&cluster_version, None, &calendar, date("2031-04-05"));
            assert_eq!(
                missing_release,
                EksExposure::Unknown(EksExposureUnknownReason::ReleaseDateUnavailable)
            );
            kani::cover!(choice == 12, "missing release date is unknown");
        }
        13 => {
            let release_day = assess_eks_exposure(
                &cluster_version,
                release_date,
                &calendar,
                date("2031-04-01"),
            );
            assert_eq!(
                release_day,
                EksExposure::StandardSupport {
                    standard_support_end: date("2031-04-05"),
                }
            );
            kani::cover!(
                choice == 13,
                "release date is included in the supported interval"
            );
        }
        _ => {
            let result =
                assess_eks_exposure(&cluster_version, release_date, &[], date("2031-04-05"));
            assert_eq!(
                result,
                EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
            );
            kani::cover!(
                choice > 13,
                "remaining selector values reject missing calendars"
            );
        }
    }
}

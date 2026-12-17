use super::{EksCalendarRow, parse_eks_milestone};
use crate::ops::calendar::{LifecycleInputError, parse_date};

#[kani::proof]
#[kani::unwind(12)]
fn admits_only_canonical_bounded_major_one_versions_and_retains_dates() {
    let version = match kani::any::<u8>() {
        0 => "1.99",
        1 => "1.0",
        2 => "1.65535",
        3 => "1.65536",
        4 => "1.x",
        5 => "2.1",
        6 => "1.05",
        7 => "1.",
        8 => "   ",
        9 => "1. ",
        _ => "1.99999",
    };
    let version_ok = matches!(version, "1.99" | "1.0" | "1.65535");
    let standard_valid = kani::any::<bool>();
    let standard = if standard_valid {
        "2031-04-05"
    } else {
        "2031-13-05"
    };
    let has_extended = kani::any::<bool>();
    let extended_support_end = if has_extended {
        Some("2031-10-05")
    } else {
        None
    };
    let row = EksCalendarRow {
        version,
        standard_support_end: standard,
        extended_support_end,
    };
    match parse_eks_milestone(&row) {
        Ok(milestone) => {
            assert!(version_ok);
            assert!(standard_valid);
            assert!(
                parse_date("2031-04-05")
                    .is_ok_and(|expected| &expected == milestone.standard_end().date())
            );
            assert_eq!(milestone.extended_end().is_some(), has_extended);
            assert!(milestone.extended_end().is_none_or(|end| {
                parse_date("2031-10-05").is_ok_and(|expected| &expected == end.date())
            }));
            assert_eq!(
                milestone.version().minor(),
                match version {
                    "1.99" => 99,
                    "1.0" => 0,
                    _ => 65535,
                }
            );
            kani::cover!(has_extended, "standard and extended retained");
            kani::cover!(!has_extended, "standard only leaves extended absent");
            kani::cover!(version == "1.65535", "u16 maximum minor accepted");
        }
        Err(error) => {
            if version_ok {
                assert!(matches!(error, LifecycleInputError::InvalidDate));
                assert!(!standard_valid);
                kani::cover!(!standard_valid, "malformed standard date rejected");
            } else {
                assert!(matches!(error, LifecycleInputError::InvalidEksVersion));
                kani::cover!(version == "1.65536", "one past u16 maximum rejected");
                kani::cover!(version == "1.99999", "overflowing minor rejected");
                kani::cover!(version == "   ", "whitespace-only version rejected");
                kani::cover!(version == "1. ", "trailing space in minor rejected");
                kani::cover!(version == "1.x", "non-numeric minor");
                kani::cover!(version == "2.1", "wrong major");
                kani::cover!(version == "1.05", "leading zero");
                kani::cover!(version == "1.", "empty minor");
            }
        }
    }
}

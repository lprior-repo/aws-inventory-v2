use super::{EksCalendarRow, parse_eks_milestone};
use crate::ops::calendar::LifecycleInputError;

#[kani::proof]
#[kani::unwind(8)]
fn admits_only_canonical_major_one_versions_and_keeps_extended_optional() {
    let version = match kani::any::<u8>() {
        0 => "1.99",
        1 => "1.0",
        2 => "1.x",
        3 => "2.1",
        4 => "1.05",
        _ => "1.",
    };
    let has_extended = kani::any::<bool>();
    let extended_support_end = if has_extended {
        Some("2031-10-05")
    } else {
        None
    };
    let row = EksCalendarRow {
        version,
        standard_support_end: "2031-04-05",
        extended_support_end,
    };
    match parse_eks_milestone(&row) {
        Ok(milestone) => {
            assert!(matches!(version, "1.99" | "1.0"));
            assert_eq!(milestone.extended_end().is_some(), has_extended);
            kani::cover!(has_extended, "standard and extended retained");
            kani::cover!(!has_extended, "standard only leaves extended absent");
        }
        Err(error) => {
            assert!(matches!(error, LifecycleInputError::InvalidEksVersion));
            assert!(!matches!(version, "1.99" | "1.0"));
            kani::cover!(version == "1.x", "non-numeric minor");
            kani::cover!(version == "2.1", "wrong major");
            kani::cover!(version == "1.05", "leading zero");
            kani::cover!(version == "1.", "empty minor");
        }
    }
}

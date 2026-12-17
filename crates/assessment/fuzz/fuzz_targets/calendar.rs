#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use inventory_assessment::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    let version = parse_eks_milestone(&EksCalendarRow {
        version: text,
        standard_support_end: "2028-02-29",
        extended_support_end: None,
    });
    let canonical = text
        .strip_prefix("1.")
        .and_then(|digits| digits.parse::<u16>().ok())
        .filter(|minor| format!("1.{minor}") == text);
    assert_eq!(
        version.as_ref().ok().map(|row| row.version().minor()),
        canonical
    );
    if let Ok(row) = version {
        assert!(row.extended_end().is_none());
        assert_eq!(row.standard_end().date().day(), 29);
    }
    let notice = RetirementNoticeRecord {
        notice_id: "event",
        service: "eks",
        feature_version: "feature",
        resource: Some(text),
        effective: Some("2028-02-29"),
    };
    match parse_retirement_notice(&notice) {
        Ok(value) => {
            assert!(!text.trim().is_empty());
            assert_eq!(value.resource().map(|r| r.as_str()), Some(text));
            assert_eq!(value.effective().day(), 29);
        }
        Err(error) => {
            assert_eq!(error, RetirementInputError::IncompleteNotice);
            assert!(text.trim().is_empty());
        }
    }
    let dated = parse_retirement_notice(&RetirementNoticeRecord {
        resource: None,
        effective: Some(text),
        ..notice
    });
    if let Ok(row) = dated {
        assert!(row.resource().is_none());
        let (year, month, day) = row.effective().to_calendar_date();
        assert_eq!(format!("{year:04}-{:02}-{day:02}", u8::from(month)), text);
    }
});

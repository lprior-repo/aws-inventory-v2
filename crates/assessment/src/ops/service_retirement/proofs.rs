use super::{RetirementInputError, RetirementNoticeRecord, parse_retirement_notice};
use crate::ops::calendar::parse_date;

#[kani::proof]
#[kani::unwind(16)]
fn service_scope_retained_and_dates_admitted_or_rejected_by_payload() {
    let service = match kani::any::<u8>() {
        0 => "test-service",
        1 => "",
        2 => "   ",
        _ => " \t ",
    };
    let resource = match kani::any::<u8>() {
        0 => None,
        1 => Some("arn-x"),
        2 => Some(""),
        _ => Some(" \n "),
    };
    let effective = match kani::any::<u8>() {
        0 => None,
        1 => Some("2031-04-05"),
        _ => Some("2031-13-05"),
    };
    let record = RetirementNoticeRecord {
        notice_id: "notice-1",
        service,
        feature_version: "test-v1",
        resource,
        effective,
    };
    let identity_ok = !service.trim().is_empty();
    let scope_ok = resource.map_or(true, |text| !text.trim().is_empty());
    let admitted = identity_ok && scope_ok;
    match parse_retirement_notice(&record) {
        Ok(notice) => {
            assert!(admitted);
            assert!(effective == Some("2031-04-05"));
            assert_eq!(notice.resource().is_some(), resource.is_some());
            assert_eq!(notice.service().as_str(), service);
            assert!(parse_date("2031-04-05").is_ok_and(|expected| &expected == notice.effective()));
            kani::cover!(resource.is_none(), "service-level scope retained");
            kani::cover!(resource == Some("arn-x"), "resource-scoped notice");
        }
        Err(RetirementInputError::IncompleteNotice) => {
            assert!(!admitted);
            kani::cover!(service == "", "empty service rejected");
            kani::cover!(service == "   ", "whitespace-only service rejected");
            kani::cover!(resource == Some(""), "empty resource rejected");
            kani::cover!(
                resource == Some(" \n "),
                "whitespace-only resource rejected"
            );
        }
        Err(RetirementInputError::MissingEffectiveDate) => {
            assert!(admitted);
            assert!(effective.is_none());
            kani::cover!(effective.is_none(), "undated notice rejected");
        }
        Err(RetirementInputError::Date(_)) => {
            assert!(admitted);
            assert!(effective == Some("2031-13-05"));
            kani::cover!(effective == Some("2031-13-05"), "malformed date rejected");
        }
        Err(RetirementInputError::Allocation) => {
            kani::assert(false, "bounded fixture fields must fit in the modeled heap");
        }
        Err(RetirementInputError::ComparisonLimitExceeded { limit }) => {
            let bytes = record.notice_id.len()
                + service.len()
                + record.feature_version.len()
                + resource.map_or(0, str::len);
            assert!(bytes > limit);
        }
    }
}

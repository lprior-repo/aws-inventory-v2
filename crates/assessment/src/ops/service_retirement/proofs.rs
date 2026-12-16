use super::{RetirementInputError, RetirementNoticeRecord, parse_retirement_notice};

#[kani::proof]
#[kani::unwind(4)]
fn service_scope_retained_without_resource_and_undated_never_assigned() {
    let has_resource = kani::any::<bool>();
    let has_effective = kani::any::<bool>();
    let blank_service = kani::any::<bool>();
    let record = RetirementNoticeRecord {
        notice_id: "notice-1",
        service: if blank_service { "" } else { "test-service" },
        feature_version: "test-v1",
        resource: if has_resource { Some("arn-x") } else { None },
        effective: if has_effective {
            Some("2031-04-05")
        } else {
            None
        },
    };
    match parse_retirement_notice(&record) {
        Ok(notice) => {
            assert!(has_effective);
            assert!(!blank_service);
            assert_eq!(notice.resource().is_some(), has_resource);
            assert_eq!(notice.service().as_str(), "test-service");
            kani::cover!(!has_resource, "service-level scope retained");
            kani::cover!(has_resource, "resource-scoped notice");
        }
        Err(RetirementInputError::MissingEffectiveDate) => {
            assert!(!has_effective);
            assert!(!blank_service);
            kani::cover!(!has_effective, "undated notice rejected");
        }
        Err(RetirementInputError::IncompleteNotice) => {
            assert!(blank_service);
            kani::cover!(blank_service, "blank service rejected");
        }
        Err(RetirementInputError::Date(_)) => {
            kani::assert(false, "fixed valid date must not fail");
        }
    }
}

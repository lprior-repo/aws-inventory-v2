use inventory_assessment::ops::calendar::parse_date;
use inventory_assessment::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use std::error::Error;

fn record<'a>(resource: Option<&'a str>, effective: Option<&'a str>) -> RetirementNoticeRecord<'a> {
    RetirementNoticeRecord {
        notice_id: "notice-1",
        service: "test-service",
        feature_version: "test-v1",
        resource,
        effective,
    }
}

#[test]
fn accepted_notice_retains_scope_and_effective_date() -> Result<(), Box<dyn Error>> {
    let notice = parse_retirement_notice(&record(Some("arn-x"), Some("2031-04-05")))?;
    assert_eq!(notice.notice_id().as_str(), "notice-1");
    assert_eq!(notice.service().as_str(), "test-service");
    assert_eq!(notice.feature_version().as_str(), "test-v1");
    assert_eq!(notice.resource().map(|r| r.as_str()), Some("arn-x"));
    assert_eq!(notice.effective(), &parse_date("2031-04-05")?);
    Ok(())
}

#[test]
fn repeated_accepted_notice_is_identical() -> Result<(), Box<dyn Error>> {
    let input = record(None, Some("2031-04-05"));
    assert_eq!(
        parse_retirement_notice(&input)?,
        parse_retirement_notice(&input)?
    );
    Ok(())
}

#[test]
fn undated_notice_after_success_is_rejected_not_assigned_a_date() -> Result<(), Box<dyn Error>> {
    let good = parse_retirement_notice(&record(None, Some("2031-04-05")))?;
    assert_eq!(good.effective(), &parse_date("2031-04-05")?);
    assert_eq!(
        parse_retirement_notice(&record(None, None)),
        Err(RetirementInputError::MissingEffectiveDate)
    );
    Ok(())
}

#[test]
fn absent_resource_keeps_service_level_scope() -> Result<(), Box<dyn Error>> {
    let notice = parse_retirement_notice(&record(None, Some("2031-04-05")))?;
    assert!(notice.resource().is_none());
    assert_eq!(notice.service().as_str(), "test-service");
    Ok(())
}

#[test]
fn blank_identity_or_empty_resource_is_rejected() {
    let blank_service = RetirementNoticeRecord {
        service: "",
        ..record(None, Some("2031-04-05"))
    };
    assert_eq!(
        parse_retirement_notice(&blank_service),
        Err(RetirementInputError::IncompleteNotice)
    );
    assert_eq!(
        parse_retirement_notice(&record(Some(""), Some("2031-04-05"))),
        Err(RetirementInputError::IncompleteNotice)
    );
}

#[test]
fn malformed_effective_date_is_rejected() {
    assert!(matches!(
        parse_retirement_notice(&record(None, Some("2031-02-30"))),
        Err(RetirementInputError::Date(_))
    ));
}

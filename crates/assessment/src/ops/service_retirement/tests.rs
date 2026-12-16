use super::{RetirementInputError, RetirementNoticeRecord, parse_retirement_notice};
use crate::ops::calendar::parse_date;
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
fn requires_published_effective_date() -> Result<(), Box<dyn Error>> {
    let notice = parse_retirement_notice(&record(None, Some("2031-04-05")))?;
    assert_eq!(notice.effective(), &parse_date("2031-04-05")?);
    assert_eq!(
        parse_retirement_notice(&record(None, None)),
        Err(RetirementInputError::MissingEffectiveDate)
    );
    Ok(())
}

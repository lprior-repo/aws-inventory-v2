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

use inventory_assessment::ops::calendar::{LifecycleInputError, parse_date};
use inventory_assessment::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use proptest::prelude::*;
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
    assert_eq!(
        notice.resource().map(|selector| selector.as_str()),
        Some("arn-x")
    );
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
fn undated_notice_after_known_date_yields_typed_absence() -> Result<(), Box<dyn Error>> {
    let known = parse_retirement_notice(&record(None, Some("2031-04-05")))?;
    assert_eq!(known.effective(), &parse_date("2031-04-05")?);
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
fn blank_identity_or_empty_resource_is_incomplete() {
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
fn whitespace_only_identity_or_scope_is_incomplete() {
    for blank in ["", " ", "\t", " \n "] {
        let blank_service = RetirementNoticeRecord {
            service: blank,
            ..record(Some("arn-x"), Some("2031-04-05"))
        };
        assert_eq!(
            parse_retirement_notice(&blank_service),
            Err(RetirementInputError::IncompleteNotice),
            "service {blank:?}"
        );
        let blank_feature = RetirementNoticeRecord {
            feature_version: blank,
            ..record(Some("arn-x"), Some("2031-04-05"))
        };
        assert_eq!(
            parse_retirement_notice(&blank_feature),
            Err(RetirementInputError::IncompleteNotice),
            "feature_version {blank:?}"
        );
        assert_eq!(
            parse_retirement_notice(&record(Some(blank), Some("2031-04-05"))),
            Err(RetirementInputError::IncompleteNotice),
            "resource {blank:?}"
        );
    }
}

#[test]
fn blank_identity_without_date_is_incomplete_not_missing_date() {
    let blank_id = RetirementNoticeRecord {
        notice_id: "",
        ..record(None, None)
    };
    assert_eq!(
        parse_retirement_notice(&blank_id),
        Err(RetirementInputError::IncompleteNotice)
    );
}

#[test]
fn malformed_effective_date_is_rejected_exactly() {
    assert_eq!(
        parse_retirement_notice(&record(None, Some("2031-02-30"))),
        Err(RetirementInputError::Date(LifecycleInputError::InvalidDate))
    );
}

fn date_text() -> impl Strategy<Value = String> {
    (1000_i32..=9999, 1_u8..=12, 1_u8..=28)
        .prop_map(|(year, month, day)| format!("{year:04}-{month:02}-{day:02}"))
}

fn effective_text() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop::sample::select(vec!['0', '1', '2', '3', '9', '-', 'x']),
        0..11,
    )
    .prop_map(|chars| chars.into_iter().collect::<String>())
}

proptest! {
    #[test]
    fn known_date_then_undated_yields_typed_absence(text in date_text()) {
        let date = parse_date(&text).map_err(RetirementInputError::Date);
        let known = parse_retirement_notice(&record(None, Some(&text)))
            .map(|notice| *notice.effective());
        prop_assert_eq!(known, date);
        prop_assert_eq!(
            parse_retirement_notice(&record(None, None)),
            Err(RetirementInputError::MissingEffectiveDate)
        );
    }

    #[test]
    fn effective_text_grammar_matches_calendar_parser(text in effective_text()) {
        let oracle = parse_date(&text).map_err(RetirementInputError::Date);
        let actual = parse_retirement_notice(&record(None, Some(&text)))
            .map(|notice| *notice.effective());
        prop_assert_eq!(actual, oracle);
    }
}

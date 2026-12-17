use super::{LambdaCalendarRow, parse_lambda_milestone, runtime_is_configured};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind};
use time::{Date, Month};

#[kani::proof]
#[kani::unwind(32)]
fn accepts_only_configured_runtimes_and_retains_exact_milestone() {
    let runtime = match kani::any::<u8>() {
        0 => "python3.13",
        1 => "nodejs",
        2 => "provided.al2",
        3 => "runtime.unknown",
        4 => "Python3.13",
        _ => "python3.test",
    };
    let kind = match kani::any::<u8>() {
        0 => MilestoneKind::Deprecation,
        1 => MilestoneKind::Block,
        2 => MilestoneKind::StandardSupportEnd,
        _ => MilestoneKind::ExtendedSupportEnd,
    };
    let date_text = match kani::any::<u8>() {
        0 => "2031-04-29",
        1 => "2031-04-30",
        2 => "2031-05-01",
        3 => "2031-04-31",
        _ => "2031-02-30",
    };
    let source_id = if kani::any::<bool>() {
        "lambda:python3.13:deprecation"
    } else {
        ""
    };
    let row = LambdaCalendarRow {
        runtime,
        kind,
        date: date_text,
        source_id,
    };
    let result = parse_lambda_milestone(&row);
    let expected_date = match date_text {
        "2031-04-29" => Date::from_calendar_date(2031, Month::April, 29).ok(),
        "2031-04-30" => Date::from_calendar_date(2031, Month::April, 30).ok(),
        "2031-05-01" => Date::from_calendar_date(2031, Month::May, 1).ok(),
        "2031-04-31" => Date::from_calendar_date(2031, Month::April, 31).ok(),
        _ => None,
    };
    let expected_error = if !matches!(runtime, "python3.13" | "provided.al2" | "nodejs") {
        Some(LifecycleInputError::UnsupportedRuntime)
    } else if !matches!(kind, MilestoneKind::Deprecation | MilestoneKind::Block) {
        Some(LifecycleInputError::UnsupportedMilestoneKind)
    } else if expected_date.is_none() {
        Some(LifecycleInputError::InvalidDate)
    } else if source_id.is_empty() {
        Some(LifecycleInputError::MissingSourceId)
    } else {
        None
    };
    assert_eq!(result.is_ok(), expected_error.is_none());
    if let Err(error) = &result {
        assert_eq!(Some(*error), expected_error);
    }
    match result {
        Ok(milestone) => {
            assert!(runtime == "python3.13" || runtime == "nodejs" || runtime == "provided.al2");
            assert!(matches!(
                kind,
                MilestoneKind::Deprecation | MilestoneKind::Block
            ));
            assert_eq!(milestone.runtime().as_str(), runtime);
            assert_eq!(milestone.kind(), kind);
            assert_eq!(milestone.source_id(), source_id);
            assert_eq!(Some(milestone.date()), expected_date);
            assert_eq!(
                milestone.deprecation(),
                if kind == MilestoneKind::Deprecation {
                    expected_date
                } else {
                    None
                }
            );
            assert_eq!(
                milestone.block(),
                if kind == MilestoneKind::Block {
                    expected_date
                } else {
                    None
                }
            );
            kani::cover!(date_text == "2031-04-29", "adjacent valid day retained");
            kani::cover!(date_text == "2031-04-30", "month-end date retained");
            kani::cover!(date_text == "2031-05-01", "adjacent valid date retained");
            kani::cover!(kind == MilestoneKind::Deprecation, "deprecation accepted");
            kani::cover!(kind == MilestoneKind::Block, "block accepted");
            kani::cover!(
                runtime == "nodejs",
                "historic bare Node.js runtime accepted"
            );
            kani::cover!(
                runtime == "python3.13",
                "configured Python runtime accepted"
            );
            kani::cover!(runtime == "provided.al2", "provided runtime accepted");
        }
        Err(LifecycleInputError::UnsupportedRuntime) => {
            assert!(
                runtime == "runtime.unknown"
                    || runtime == "Python3.13"
                    || runtime == "python3.test"
            );
            kani::cover!(runtime == "runtime.unknown", "unknown runtime rejected");
            kani::cover!(runtime == "Python3.13", "non-canonical runtime rejected");
            kani::cover!(runtime == "python3.test", "synthetic runtime rejected");
        }
        Err(LifecycleInputError::UnsupportedMilestoneKind) => {
            assert!(runtime == "python3.13" || runtime == "nodejs" || runtime == "provided.al2");
            assert!(matches!(
                kind,
                MilestoneKind::StandardSupportEnd | MilestoneKind::ExtendedSupportEnd
            ));
            kani::cover!(
                kind == MilestoneKind::StandardSupportEnd,
                "non-Lambda kind rejected"
            );
        }
        Err(LifecycleInputError::InvalidDate) => {
            assert!(runtime == "python3.13" || runtime == "nodejs" || runtime == "provided.al2");
            assert!(matches!(
                kind,
                MilestoneKind::Deprecation | MilestoneKind::Block
            ));
            kani::cover!(date_text == "2031-04-31", "adjacent invalid day rejected");
            kani::cover!(date_text == "2031-02-30", "impossible date rejected");
            kani::cover!(
                date_text == "2031-04-31" && source_id.is_empty(),
                "invalid date rejection precedes missing provenance"
            );
        }
        Err(LifecycleInputError::MissingSourceId) => {
            assert!(runtime == "python3.13" || runtime == "nodejs" || runtime == "provided.al2");
            assert!(matches!(
                kind,
                MilestoneKind::Deprecation | MilestoneKind::Block
            ));
            assert!(source_id.is_empty());
            kani::cover!(source_id.is_empty(), "missing provenance rejected");
        }
        _ => kani::assert(false, "unexpected lifecycle error"),
    }
}

#[kani::proof]
#[kani::unwind(32)]
fn unknown_runtime_after_valid_row_is_rejected_without_reuse() {
    let valid = LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: "lambda:python3.13:deprecation",
    };
    let parsed = parse_lambda_milestone(&valid);
    let parsed_is_ok = parsed.is_ok();
    let expected_date = Date::from_calendar_date(2031, Month::April, 5).ok();
    assert!(expected_date.is_some());
    match &parsed {
        Ok(milestone) => {
            assert_eq!(milestone.runtime().as_str(), "python3.13");
            assert_eq!(milestone.kind(), MilestoneKind::Deprecation);
            assert_eq!(Some(milestone.date()), expected_date);
            assert_eq!(milestone.deprecation(), expected_date);
            assert_eq!(milestone.block(), None);
            assert_eq!(milestone.source_id(), "lambda:python3.13:deprecation");
        }
        Err(_) => kani::assert(false, "known runtime row must be retained exactly"),
    }
    assert!(runtime_is_configured("python3.13"));
    kani::cover!(parsed_is_ok, "known configured runtime row is accepted");
    let invalid = LambdaCalendarRow {
        runtime: "runtime.unknown",
        ..valid
    };
    let rejected = parse_lambda_milestone(&invalid);
    assert_eq!(rejected, Err(LifecycleInputError::UnsupportedRuntime));
    assert!(!runtime_is_configured("runtime.unknown"));
    kani::cover!(parsed.is_ok() && rejected == Err(LifecycleInputError::UnsupportedRuntime));
}

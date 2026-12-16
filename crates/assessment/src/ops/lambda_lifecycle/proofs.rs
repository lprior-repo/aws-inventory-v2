use super::{LambdaCalendarRow, parse_lambda_milestone, runtime_is_configured};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};

#[kani::proof]
#[kani::unwind(16)]
fn accepts_only_configured_runtimes_and_retains_exact_milestone() {
    let runtime = match kani::any::<u8>() {
        0 => "python3.test",
        1 => "nodejs22.x",
        2 => "provided.al2",
        3 => "runtime.unknown",
        4 => "Python3.13",
        _ => "",
    };
    let kind = match kani::any::<u8>() {
        0 => MilestoneKind::Deprecation,
        1 => MilestoneKind::Block,
        2 => MilestoneKind::StandardSupportEnd,
        _ => MilestoneKind::ExtendedSupportEnd,
    };
    let date_text = match kani::any::<u8>() {
        0 => "2031-04-05",
        1 => "2031-04-30",
        2 => "2031-02-30",
        _ => "2031-13-01",
    };
    let source_id = if kani::any::<bool>() {
        "lambda:python3.test:deprecation"
    } else {
        ""
    };
    let row = LambdaCalendarRow {
        runtime,
        kind,
        date: date_text,
        source_id,
    };
    match parse_lambda_milestone(&row) {
        Ok(milestone) => {
            assert!(
                runtime == "python3.test" || runtime == "nodejs22.x" || runtime == "provided.al2"
            );
            assert!(matches!(
                kind,
                MilestoneKind::Deprecation | MilestoneKind::Block
            ));
            assert_eq!(milestone.runtime.as_str(), runtime);
            assert_eq!(milestone.kind, kind);
            assert_eq!(milestone.source_id, source_id);
            match parse_date(date_text) {
                Ok(date) => assert_eq!(milestone.date, date),
                Err(_) => kani::assert(false, "accepted row must keep a valid date"),
            }
            assert_eq!(
                milestone.deprecation().is_some(),
                kind == MilestoneKind::Deprecation
            );
            assert_eq!(milestone.block().is_some(), kind == MilestoneKind::Block);
            kani::cover!(kind == MilestoneKind::Deprecation, "deprecation accepted");
            kani::cover!(kind == MilestoneKind::Block, "block accepted");
            kani::cover!(runtime == "nodejs22.x", "adjacent runtime accepted");
            kani::cover!(runtime == "provided.al2", "provided runtime accepted");
        }
        Err(LifecycleInputError::UnsupportedRuntime) => {
            assert!(runtime == "runtime.unknown" || runtime == "Python3.13" || runtime.is_empty());
            kani::cover!(runtime == "runtime.unknown", "unknown runtime rejected");
            kani::cover!(runtime == "Python3.13", "non-canonical runtime rejected");
            kani::cover!(runtime.is_empty(), "empty runtime rejected");
        }
        Err(LifecycleInputError::UnsupportedMilestoneKind) => {
            assert!(
                runtime == "python3.test" || runtime == "nodejs22.x" || runtime == "provided.al2"
            );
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
            assert!(
                runtime == "python3.test" || runtime == "nodejs22.x" || runtime == "provided.al2"
            );
            assert!(matches!(
                kind,
                MilestoneKind::Deprecation | MilestoneKind::Block
            ));
            kani::cover!(date_text == "2031-02-30", "impossible date rejected");
            kani::cover!(date_text == "2031-13-01", "month overflow rejected");
        }
        Err(LifecycleInputError::MissingSourceId) => {
            assert!(
                runtime == "python3.test" || runtime == "nodejs22.x" || runtime == "provided.al2"
            );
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
#[kani::unwind(16)]
fn unknown_runtime_after_valid_row_is_rejected_without_reuse() {
    let valid = LambdaCalendarRow {
        runtime: "python3.test",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: "lambda:python3.test:deprecation",
    };
    let parsed = parse_lambda_milestone(&valid);
    assert!(parsed.is_ok());
    assert!(runtime_is_configured("python3.test"));
    let invalid = LambdaCalendarRow {
        runtime: "runtime.unknown",
        ..valid
    };
    let rejected = parse_lambda_milestone(&invalid);
    assert_eq!(rejected, Err(LifecycleInputError::UnsupportedRuntime));
    assert!(!runtime_is_configured("runtime.unknown"));
    kani::cover!(parsed.is_ok() && rejected == Err(LifecycleInputError::UnsupportedRuntime));
}

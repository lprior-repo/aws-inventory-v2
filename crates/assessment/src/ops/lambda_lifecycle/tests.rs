use super::{LambdaCalendarRow, parse_lambda_milestone};
use crate::ops::calendar::{LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date};
use std::error::Error;

fn row<'a>(runtime: &'a str, kind: MilestoneKind, date: &'a str) -> LambdaCalendarRow<'a> {
    LambdaCalendarRow {
        runtime,
        kind,
        date,
        source_id: "lambda:python3.13:deprecation",
    }
}

#[test]
fn keeps_milestones_distinct() -> Result<(), Box<dyn Error>> {
    let deprecation =
        parse_lambda_milestone(&row("python3.13", MilestoneKind::Deprecation, "2031-04-05"))?;
    let block = parse_lambda_milestone(&row("python3.13", MilestoneKind::Block, "2031-06-05"))?;
    assert_eq!(deprecation.runtime().as_str(), "python3.13");
    assert_eq!(deprecation.kind(), MilestoneKind::Deprecation);
    assert_eq!(deprecation.date(), parse_date("2031-04-05")?);
    assert_eq!(block.runtime().as_str(), "python3.13");
    assert_eq!(block.kind(), MilestoneKind::Block);
    assert_eq!(block.date(), parse_date("2031-06-05")?);
    assert_ne!(deprecation.kind(), block.kind());
    assert_ne!(deprecation.date(), block.date());
    Ok(())
}

#[test]
fn deprecation_without_block_keeps_block_absent() -> Result<(), Box<dyn Error>> {
    let milestone =
        parse_lambda_milestone(&row("python3.13", MilestoneKind::Deprecation, "2031-04-05"))?;
    assert_eq!(milestone.deprecation(), Some(parse_date("2031-04-05")?));
    assert_eq!(milestone.block(), None);
    assert_eq!(milestone.source_id(), "lambda:python3.13:deprecation");
    Ok(())
}

#[test]
fn block_only_keeps_deprecation_absent() -> Result<(), Box<dyn Error>> {
    let milestone = parse_lambda_milestone(&row("python3.13", MilestoneKind::Block, "2031-06-05"))?;
    assert_eq!(milestone.block(), Some(parse_date("2031-06-05")?));
    assert_eq!(milestone.deprecation(), None);
    Ok(())
}

#[test]
fn historic_bare_nodejs_runtime_is_configured() -> Result<(), LifecycleInputError> {
    assert_eq!(super::RuntimeId::parse("nodejs")?.as_str(), "nodejs");
    Ok(())
}

#[test]
fn runtime_identifier_is_bounded_before_matching() {
    let oversized = "x".repeat(33);
    assert_eq!(
        super::RuntimeId::parse(&oversized),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
}

#[test]
fn unconfigured_runtime_is_unsupported() {
    for runtime in [
        "runtime.unknown",
        "python3.test",
        "python3_x",
        "python-3",
        "python3",
        "python3.1",
        "python3.13.1",
        "nodejs.x",
        "provided.al2024",
        "python3.13 ",
    ] {
        assert_eq!(
            parse_lambda_milestone(&row(runtime, MilestoneKind::Deprecation, "2031-04-05")),
            Err(LifecycleInputError::UnsupportedRuntime),
            "runtime {runtime:?}"
        );
    }
}

#[test]
fn non_lambda_kind_and_malformed_date_are_rejected() {
    assert_eq!(
        parse_lambda_milestone(&row(
            "python3.13",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedMilestoneKind)
    );
    assert_eq!(
        parse_lambda_milestone(&row("python3.13", MilestoneKind::Deprecation, "2031-02-30")),
        Err(LifecycleInputError::InvalidDate)
    );
}

#[test]
fn source_id_limit_is_enforced_in_utf8_bytes() -> Result<(), LifecycleInputError> {
    let maximum = "x".repeat(MAX_SOURCE_ID_BYTES);
    let accepted = LambdaCalendarRow {
        source_id: &maximum,
        ..row("python3.13", MilestoneKind::Deprecation, "2031-04-05")
    };
    assert_eq!(parse_lambda_milestone(&accepted)?.source_id(), maximum);

    let over_limit = format!("{maximum}x");
    let rejected = LambdaCalendarRow {
        source_id: &over_limit,
        ..row("python3.13", MilestoneKind::Block, "2031-06-05")
    };
    assert_eq!(
        parse_lambda_milestone(&rejected),
        Err(LifecycleInputError::SourceIdTooLong)
    );

    let maximum_multibyte = "é".repeat(MAX_SOURCE_ID_BYTES / 2);
    let next_accepted = LambdaCalendarRow {
        source_id: &maximum_multibyte,
        ..row("python3.13", MilestoneKind::Block, "2031-06-05")
    };
    assert_eq!(
        parse_lambda_milestone(&next_accepted)?.source_id(),
        maximum_multibyte
    );

    let over_limit_multibyte = format!("{maximum_multibyte}x");
    let next_rejected = LambdaCalendarRow {
        source_id: &over_limit_multibyte,
        ..next_accepted
    };
    assert_eq!(
        parse_lambda_milestone(&next_rejected),
        Err(LifecycleInputError::SourceIdTooLong)
    );
    Ok(())
}

#[test]
fn source_id_errors_follow_existing_runtime_kind_and_date_precedence() {
    let over_limit = "s".repeat(MAX_SOURCE_ID_BYTES + 1);
    for (runtime, kind, date, expected) in [
        (
            "runtime.unknown",
            MilestoneKind::Block,
            "bad",
            LifecycleInputError::UnsupportedRuntime,
        ),
        (
            "python3.13",
            MilestoneKind::StandardSupportEnd,
            "bad",
            LifecycleInputError::UnsupportedMilestoneKind,
        ),
        (
            "python3.13",
            MilestoneKind::Block,
            "bad",
            LifecycleInputError::InvalidDate,
        ),
        (
            "python3.13",
            MilestoneKind::Block,
            "2031-06-05",
            LifecycleInputError::SourceIdTooLong,
        ),
    ] {
        let input = LambdaCalendarRow {
            runtime,
            kind,
            date,
            source_id: &over_limit,
        };
        assert_eq!(parse_lambda_milestone(&input), Err(expected));
    }
}

#[test]
fn variable_provenance_is_retained_exactly() -> Result<(), LifecycleInputError> {
    let source_id = "lambda:publisher/archive#42";
    let input = LambdaCalendarRow {
        source_id,
        ..row("python3.13", MilestoneKind::Deprecation, "2031-04-05")
    };
    let milestone = parse_lambda_milestone(&input)?;
    assert_eq!(milestone.source_id(), source_id);
    Ok(())
}

use super::{LambdaCalendarRow, parse_lambda_milestone};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
use std::error::Error;

fn row<'a>(runtime: &'a str, kind: MilestoneKind, date: &'a str) -> LambdaCalendarRow<'a> {
    LambdaCalendarRow {
        runtime,
        kind,
        date,
        source_id: "lambda:python3.test:deprecation",
    }
}

#[test]
fn keeps_milestones_distinct() -> Result<(), Box<dyn Error>> {
    let deprecation = parse_lambda_milestone(&row(
        "python3.test",
        MilestoneKind::Deprecation,
        "2031-04-05",
    ))?;
    let block = parse_lambda_milestone(&row("python3.test", MilestoneKind::Block, "2031-06-05"))?;
    assert_eq!(deprecation.runtime.as_str(), "python3.test");
    assert_eq!(deprecation.kind, MilestoneKind::Deprecation);
    assert_eq!(deprecation.date, parse_date("2031-04-05")?);
    assert_eq!(block.runtime.as_str(), "python3.test");
    assert_eq!(block.kind, MilestoneKind::Block);
    assert_eq!(block.date, parse_date("2031-06-05")?);
    assert_ne!(deprecation.kind, block.kind);
    assert_ne!(deprecation.date, block.date);
    Ok(())
}

#[test]
fn boundary_deprecation_without_block_keeps_block_absent() -> Result<(), Box<dyn Error>> {
    let milestone = parse_lambda_milestone(&row(
        "python3.test",
        MilestoneKind::Deprecation,
        "2031-04-05",
    ))?;
    assert_eq!(milestone.deprecation(), Some(parse_date("2031-04-05")?));
    assert_eq!(milestone.block(), None);
    assert_eq!(milestone.source_id, "lambda:python3.test:deprecation");
    Ok(())
}

#[test]
fn block_only_keeps_deprecation_absent() -> Result<(), Box<dyn Error>> {
    let milestone =
        parse_lambda_milestone(&row("python3.test", MilestoneKind::Block, "2031-06-05"))?;
    assert_eq!(milestone.block(), Some(parse_date("2031-06-05")?));
    assert_eq!(milestone.deprecation(), None);
    Ok(())
}

#[test]
fn unconfigured_runtime_is_unsupported() {
    for runtime in ["runtime.unknown", "python", "python3_x", "python-3"] {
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
            "python3.test",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedMilestoneKind)
    );
    assert_eq!(
        parse_lambda_milestone(&row(
            "python3.test",
            MilestoneKind::Deprecation,
            "2031-02-30"
        )),
        Err(LifecycleInputError::InvalidDate)
    );
}

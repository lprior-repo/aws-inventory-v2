use inventory_assessment::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
use inventory_assessment::ops::lambda_lifecycle::{LambdaCalendarRow, parse_lambda_milestone};
use proptest::prelude::*;
use std::error::Error;
use time::{Date, Month};

fn row<'a>(runtime: &'a str, kind: MilestoneKind, date: &'a str) -> LambdaCalendarRow<'a> {
    LambdaCalendarRow {
        runtime,
        kind,
        date,
        source_id: "lambda:python3.test:deprecation",
    }
}

#[test]
fn accepted_row_retains_exact_runtime_kind_date_and_provenance() -> Result<(), Box<dyn Error>> {
    let milestone = parse_lambda_milestone(&row(
        "python3.test",
        MilestoneKind::Deprecation,
        "2031-04-05",
    ))?;
    assert_eq!(milestone.runtime.as_str(), "python3.test");
    assert_eq!(milestone.kind, MilestoneKind::Deprecation);
    assert_eq!(
        milestone.date,
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(milestone.source_id, "lambda:python3.test:deprecation");
    assert_eq!(milestone.deprecation(), Some(milestone.date));
    assert_eq!(milestone.block(), None);
    assert_eq!(parse_date("2031-04-05")?, milestone.date);
    Ok(())
}

#[test]
fn repeated_parse_is_identical() -> Result<(), Box<dyn Error>> {
    let input = row("python3.test", MilestoneKind::Deprecation, "2031-04-05");
    assert_eq!(
        parse_lambda_milestone(&input)?,
        parse_lambda_milestone(&input)?
    );
    Ok(())
}

#[test]
fn unknown_runtime_after_success_is_rejected_without_reuse() -> Result<(), Box<dyn Error>> {
    let good = parse_lambda_milestone(&row(
        "python3.test",
        MilestoneKind::Deprecation,
        "2031-04-05",
    ))?;
    assert_eq!(good.runtime.as_str(), "python3.test");
    assert_eq!(
        parse_lambda_milestone(&row(
            "runtime.unknown",
            MilestoneKind::Deprecation,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
    assert_eq!(good.runtime.as_str(), "python3.test");
    assert_eq!(good.kind, MilestoneKind::Deprecation);
    assert_eq!(good.date, parse_date("2031-04-05")?);
    assert_eq!(good.source_id, "lambda:python3.test:deprecation");
    assert_eq!(good.deprecation(), Some(parse_date("2031-04-05")?));
    assert_eq!(good.block(), None);
    Ok(())
}

#[test]
fn deprecation_without_block_retains_deprecation_and_leaves_block_absent()
-> Result<(), Box<dyn Error>> {
    let milestone =
        parse_lambda_milestone(&row("nodejs22.x", MilestoneKind::Deprecation, "2031-04-05"))?;
    assert_eq!(milestone.runtime.as_str(), "nodejs22.x");
    assert_eq!(milestone.deprecation(), Some(parse_date("2031-04-05")?));
    assert_eq!(milestone.block(), None);
    Ok(())
}

#[test]
fn block_only_row_leaves_deprecation_absent() -> Result<(), Box<dyn Error>> {
    let milestone =
        parse_lambda_milestone(&row("python3.test", MilestoneKind::Block, "2031-06-05"))?;
    assert_eq!(milestone.kind, MilestoneKind::Block);
    assert_eq!(milestone.block(), Some(parse_date("2031-06-05")?));
    assert_eq!(milestone.deprecation(), None);
    Ok(())
}

#[test]
fn provided_runtimes_and_suffixes_follow_canonical_grammar() -> Result<(), Box<dyn Error>> {
    for runtime in [
        "provided",
        "provided.al2",
        "provided.al2023",
        "nodejs22.x",
        "java21",
        "dotnet8",
    ] {
        let milestone = parse_lambda_milestone(&row(runtime, MilestoneKind::Block, "2031-06-05"))?;
        assert_eq!(milestone.runtime.as_str(), runtime);
    }
    for runtime in [
        "provided.",
        "provided..al2",
        "provided.al2.",
        "provided.al-2",
        "provided.al2.extra",
        "nodejs",
        "nodejs22.x.extra",
        "python3_13",
        "nodejs22.X",
    ] {
        assert_eq!(
            parse_lambda_milestone(&row(runtime, MilestoneKind::Deprecation, "2031-04-05")),
            Err(LifecycleInputError::UnsupportedRuntime),
            "runtime {runtime:?}"
        );
    }
    Ok(())
}

#[test]
fn malformed_runtime_after_success_preserves_prior_result() -> Result<(), Box<dyn Error>> {
    let good = parse_lambda_milestone(&row(
        "provided.al2023",
        MilestoneKind::Deprecation,
        "2031-04-05",
    ))?;
    assert_eq!(
        parse_lambda_milestone(&row(
            "provided.al2023.",
            MilestoneKind::Deprecation,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
    assert_eq!(good.runtime.as_str(), "provided.al2023");
    assert_eq!(good.deprecation(), Some(parse_date("2031-04-05")?));
    assert_eq!(good.block(), None);
    Ok(())
}

#[test]
fn malformed_runtime_dates_and_kinds_are_rejected() {
    for runtime in [
        "",
        "Python3.13",
        "python",
        "runtime.unknown",
        "python3_x",
        "python-3",
        "python3.13 beta",
    ] {
        assert_eq!(
            parse_lambda_milestone(&row(runtime, MilestoneKind::Deprecation, "2031-04-05")),
            Err(LifecycleInputError::UnsupportedRuntime),
            "runtime {runtime:?}"
        );
    }
    for date in [
        "2031-02-30",
        "2031-13-01",
        "2031-4-5",
        "2031-04-05T00:00:00Z",
        "",
    ] {
        assert_eq!(
            parse_lambda_milestone(&row("python3.test", MilestoneKind::Block, date)),
            Err(LifecycleInputError::InvalidDate),
            "date {date:?}"
        );
    }
    assert_eq!(
        parse_lambda_milestone(&row(
            "python3.test",
            MilestoneKind::ExtendedSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedMilestoneKind)
    );
    let no_source = LambdaCalendarRow {
        source_id: "",
        ..row("python3.test", MilestoneKind::Deprecation, "2031-04-05")
    };
    assert_eq!(
        parse_lambda_milestone(&no_source),
        Err(LifecycleInputError::MissingSourceId)
    );
}

proptest! {
    #[test]
    fn accepted_rows_match_independent_calendar_oracle(
        year in 1970_i32..=2100,
        month in 1_u8..=12,
        day in 1_u8..=31,
    ) {
        let text = format!("{year:04}-{month:02}-{day:02}");
        let expected = Month::try_from(month)
            .ok()
            .and_then(|month| Date::from_calendar_date(year, month, day).ok());
        let input = row("python3.test", MilestoneKind::Deprecation, &text);
        match parse_lambda_milestone(&input) {
            Ok(milestone) => {
                prop_assert_eq!(milestone.date, expected.expect("valid calendar date"));
                prop_assert_eq!(milestone.runtime.as_str(), "python3.test");
                prop_assert_eq!(milestone.kind, MilestoneKind::Deprecation);
                prop_assert!(milestone.block().is_none());
            }
            Err(error) => {
                prop_assert!(expected.is_none());
                prop_assert_eq!(error, LifecycleInputError::InvalidDate);
            }
        }
    }
}

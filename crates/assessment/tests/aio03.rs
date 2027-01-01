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

use inventory_assessment::ops::calendar::{
    LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date,
};
use inventory_assessment::ops::lambda_lifecycle::{LambdaCalendarRow, parse_lambda_milestone};
use proptest::prelude::*;
use std::error::Error;
use time::{Date, Month};

fn row<'a>(runtime: &'a str, kind: MilestoneKind, date: &'a str) -> LambdaCalendarRow<'a> {
    row_with_source(runtime, kind, date, "lambda:python3.13:deprecation")
}

fn row_with_source<'a>(
    runtime: &'a str,
    kind: MilestoneKind,
    date: &'a str,
    source_id: &'a str,
) -> LambdaCalendarRow<'a> {
    LambdaCalendarRow {
        runtime,
        kind,
        date,
        source_id,
    }
}

#[test]
fn lifecycle_dates_observe_century_boundaries_and_exact_ascii_width() {
    for (text, year, month, day) in [
        ("0000-02-29", 0, Month::February, 29),
        ("2000-02-29", 2000, Month::February, 29),
        ("2100-02-28", 2100, Month::February, 28),
        ("9999-12-31", 9999, Month::December, 31),
    ] {
        let parsed = parse_lambda_milestone(&row("python3.13", MilestoneKind::Block, text));
        assert_eq!(
            parsed.map(|event| event.date().to_calendar_date()),
            Ok((year, month, day))
        );
    }
    for invalid in [
        "1900-02-29",
        "2100-02-29",
        "2000-02-30",
        "2026-04-31",
        "2026-00-01",
        "2026-13-01",
        "2026-01-00",
        "2026-1-01",
        "2026/01/01",
        "2026-01-01Z",
        "2026-01-٠",
        "+026-01-01",
    ] {
        assert_eq!(
            parse_date(invalid),
            Err(LifecycleInputError::InvalidDate),
            "{invalid}"
        );
    }
}

#[test]
fn accepted_row_retains_exact_runtime_kind_date_and_provenance() -> Result<(), Box<dyn Error>> {
    let milestone =
        parse_lambda_milestone(&row("python3.13", MilestoneKind::Deprecation, "2031-04-05"))?;
    let expected_date = Date::from_calendar_date(2031, Month::April, 5)?;
    assert_eq!(milestone.runtime().as_str(), "python3.13");
    assert_eq!(milestone.kind(), MilestoneKind::Deprecation);
    assert_eq!(milestone.date(), expected_date);
    assert_eq!(milestone.source_id(), "lambda:python3.13:deprecation");
    assert_eq!(milestone.deprecation(), Some(expected_date));
    assert_eq!(milestone.block(), None);
    assert_eq!(parse_date("2031-04-05")?, milestone.date());
    Ok(())
}

#[test]
fn repeated_parse_is_identical() -> Result<(), Box<dyn Error>> {
    let input = row("python3.13", MilestoneKind::Deprecation, "2031-04-05");
    assert_eq!(
        parse_lambda_milestone(&input)?,
        parse_lambda_milestone(&input)?
    );
    Ok(())
}

#[test]
fn unknown_runtime_after_success_is_rejected_without_reuse() -> Result<(), Box<dyn Error>> {
    let good =
        parse_lambda_milestone(&row("python3.13", MilestoneKind::Deprecation, "2031-04-05"))?;
    let expected_date = Date::from_calendar_date(2031, Month::April, 5)?;
    assert_eq!(good.runtime().as_str(), "python3.13");
    assert_eq!(
        parse_lambda_milestone(&row(
            "runtime.unknown",
            MilestoneKind::Deprecation,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
    assert_eq!(good.runtime().as_str(), "python3.13");
    assert_eq!(good.kind(), MilestoneKind::Deprecation);
    assert_eq!(good.date(), expected_date);
    assert_eq!(good.source_id(), "lambda:python3.13:deprecation");
    assert_eq!(good.deprecation(), Some(expected_date));
    assert_eq!(good.block(), None);
    Ok(())
}

#[test]
fn deprecation_without_block_retains_date_and_leaves_block_absent() -> Result<(), Box<dyn Error>> {
    let expected_date = Date::from_calendar_date(2031, Month::April, 5)?;
    let milestone =
        parse_lambda_milestone(&row("nodejs22.x", MilestoneKind::Deprecation, "2031-04-05"))?;
    assert_eq!(milestone.runtime().as_str(), "nodejs22.x");
    assert_eq!(milestone.deprecation(), Some(expected_date));
    assert_eq!(milestone.block(), None);
    Ok(())
}

#[test]
fn block_only_row_leaves_deprecation_absent() -> Result<(), Box<dyn Error>> {
    let expected_date = Date::from_calendar_date(2032, Month::February, 29)?;
    let milestone = parse_lambda_milestone(&row("python3.13", MilestoneKind::Block, "2032-02-29"))?;
    assert_eq!(milestone.kind(), MilestoneKind::Block);
    assert_eq!(milestone.date(), expected_date);
    assert_eq!(milestone.block(), Some(expected_date));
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
        "ruby4.0",
        "java21",
        "dotnet8",
        "nodejs",
    ] {
        let milestone = parse_lambda_milestone(&row(runtime, MilestoneKind::Block, "2031-06-05"))?;
        assert_eq!(milestone.runtime().as_str(), runtime);
    }
    for runtime in [
        "provided.",
        "provided..al2",
        "provided.al2.",
        "provided.al-2",
        "provided.al2.extra",
        "nodejs22.x.extra",
        "python3.test",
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
            parse_lambda_milestone(&row("python3.13", MilestoneKind::Block, date)),
            Err(LifecycleInputError::InvalidDate),
            "date {date:?}"
        );
    }
    assert_eq!(
        parse_lambda_milestone(&row(
            "python3.13",
            MilestoneKind::ExtendedSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedMilestoneKind)
    );
    assert_eq!(
        parse_lambda_milestone(&row_with_source(
            "python3.13",
            MilestoneKind::Deprecation,
            "2031-04-05",
            ""
        )),
        Err(LifecycleInputError::MissingSourceId)
    );
}

#[test]
fn source_id_limit_is_applied_in_utf8_bytes() -> Result<(), Box<dyn Error>> {
    let exact_ascii = "x".repeat(4096);
    let accepted = row_with_source(
        "nodejs22.x",
        MilestoneKind::Deprecation,
        "2032-02-29",
        &exact_ascii,
    );
    let milestone = parse_lambda_milestone(&accepted)?;
    assert_eq!(milestone.source_id(), exact_ascii);
    assert_eq!(milestone.runtime().as_str(), "nodejs22.x");
    assert_eq!(
        milestone.deprecation(),
        Some(Date::from_calendar_date(2032, Month::February, 29)?)
    );
    assert_eq!(milestone.block(), None);
    assert_eq!(
        parse_lambda_milestone(&LambdaCalendarRow {
            date: "2032-02-30",
            ..accepted
        }),
        Err(LifecycleInputError::InvalidDate)
    );

    let too_long = format!("{exact_ascii}x");
    let rejected = row_with_source(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        &too_long,
    );
    assert_eq!(
        parse_lambda_milestone(&rejected),
        Err(LifecycleInputError::SourceIdTooLong)
    );

    let exact_multibyte = "é".repeat(MAX_SOURCE_ID_BYTES / 2);
    let next_accepted = row_with_source(
        "python3.13",
        MilestoneKind::Block,
        "2031-06-05",
        &exact_multibyte,
    );
    assert_eq!(
        parse_lambda_milestone(&next_accepted)?.source_id(),
        exact_multibyte
    );

    let over_limit_multibyte = format!("{exact_multibyte}x");
    let next_rejected = row_with_source(
        "python3.13",
        MilestoneKind::Block,
        "2031-06-05",
        &over_limit_multibyte,
    );
    assert_eq!(
        parse_lambda_milestone(&next_rejected),
        Err(LifecycleInputError::SourceIdTooLong)
    );
    Ok(())
}

#[test]
fn source_id_validation_preserves_existing_error_precedence() {
    let too_long = "s".repeat(MAX_SOURCE_ID_BYTES + 1);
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
        let input = row_with_source(runtime, kind, date, &too_long);
        assert_eq!(parse_lambda_milestone(&input), Err(expected));
    }
    assert_eq!(
        parse_lambda_milestone(&row_with_source(
            "python3.13",
            MilestoneKind::Block,
            "2031-06-05",
            ""
        )),
        Err(LifecycleInputError::MissingSourceId)
    );
}

#[test]
fn variable_provenance_is_retained_exactly() -> Result<(), LifecycleInputError> {
    let source_id = "aws-calendar/publisher#42";
    let input = row_with_source(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        source_id,
    );
    let milestone = parse_lambda_milestone(&input)?;
    assert_eq!(milestone.source_id(), source_id);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(303), ..ProptestConfig::default() })]
    #[test]
    fn accepted_rows_retain_variable_provenance(source in "[ -~]{1,256}") {
        let input = row_with_source(
            "python3.13",
            MilestoneKind::Deprecation,
            "2031-04-05",
            &source,
        );
        let milestone = parse_lambda_milestone(&input)?;
        prop_assert_eq!(milestone.source_id(), source);
    }

    #[test]
    fn accepted_rows_match_independent_calendar_oracle(
        year in 1970_i32..=2100,
        month in 1_u8..=12,
        day in 1_u8..=31,
    ) {
        let text = format!("{year:04}-{month:02}-{day:02}");
        let expected = Month::try_from(month)
            .ok()
            .and_then(|item_month| Date::from_calendar_date(year, item_month, day).ok());
        for (kind, deprecation, block) in [
            (MilestoneKind::Deprecation, expected, None),
            (MilestoneKind::Block, None, expected),
        ] {
            let input = row("python3.13", kind, &text);
            match parse_lambda_milestone(&input) {
                Ok(milestone) => {
                    prop_assert_eq!(Some(milestone.date()), expected);
                    prop_assert_eq!(milestone.runtime().as_str(), "python3.13");
                    prop_assert_eq!(milestone.kind(), kind);
                    prop_assert_eq!(milestone.deprecation(), deprecation);
                    prop_assert_eq!(milestone.block(), block);
                }
                Err(error) => {
                    prop_assert!(expected.is_none());
                    prop_assert_eq!(error, LifecycleInputError::InvalidDate);
                }
            }
        }
    }
}

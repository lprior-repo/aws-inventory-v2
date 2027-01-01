use inventory_assessment::ops::calendar::{CalendarDate, LifecycleInputError, MilestoneKind};
use inventory_assessment::ops::lambda_exposure::{
    LambdaExposureError, LambdaExposureStatus, LambdaLifecycleState, LambdaRuntimeUse,
    assess_lambda_exposure,
};
use inventory_assessment::ops::lambda_lifecycle::{
    LambdaCalendarRow, LambdaMilestone, RuntimeId, parse_lambda_milestone,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use time::Month;

fn date(year: i32, month: Month, day: u8) -> CalendarDate {
    CalendarDate::from_calendar_date(year, month, day).expect("valid fixture date")
}

fn key(id: &str) -> ResourceKey {
    key_with_kind(id, "AWS::Lambda::Function")
}

fn key_with_kind(id: &str, kind: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account"),
        region: Region::parse("us-west-2").expect("valid region"),
        kind: Kind::parse(kind).expect("valid resource kind"),
        id: ResourceId::parse(id).expect("valid resource id"),
    }
}

fn milestone(
    runtime: &str,
    kind: MilestoneKind,
    date: &str,
    source_id: &str,
) -> Result<LambdaMilestone, LifecycleInputError> {
    parse_lambda_milestone(&LambdaCalendarRow {
        runtime,
        kind,
        date,
        source_id,
    })
}

fn function_use<'a>(
    function: &'a ResourceKey,
    name: &'a str,
    runtime: &'a RuntimeId,
) -> LambdaRuntimeUse<'a> {
    LambdaRuntimeUse {
        function,
        function_name: name,
        runtime,
    }
}

#[test]
fn one_day_dated_deprecation_names_function_and_replays_exactly()
-> Result<(), Box<dyn std::error::Error>> {
    let function = key("orders-handler");
    let runtime = RuntimeId::parse("python3.13")?;
    let functions = [function_use(&function, "orders-handler", &runtime)];
    let calendar = [milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        "aws-calendar/python313/deprecation",
    )?];

    let first = assess_lambda_exposure(
        &functions,
        &calendar,
        date(2031, Month::April, 4),
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(first.status, LambdaExposureStatus::Complete);
    assert_eq!(first.coverage, ScopeOutcome::Complete);
    assert_eq!(first.exposures.len(), 1);
    let exposure = &first.exposures[0];
    assert_eq!(exposure.function, &function);
    assert_eq!(exposure.function_name, "orders-handler");
    assert_eq!(exposure.runtime.as_str(), "python3.13");
    assert_eq!(exposure.milestone_kind, MilestoneKind::Deprecation);
    assert_eq!(exposure.milestone_date, date(2031, Month::April, 5));
    assert_eq!(
        exposure.milestone_source_id,
        "aws-calendar/python313/deprecation"
    );
    assert!(first.unknowns.is_empty());
    assert!(!first.absence_asserted);

    let replay = assess_lambda_exposure(
        &functions,
        &calendar,
        date(2031, Month::April, 4),
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(replay, first);
    Ok(())
}

#[test]
fn wide_horizon_includes_leap_day_and_excludes_the_following_day()
-> Result<(), Box<dyn std::error::Error>> {
    let function = key("queue-worker");
    let runtime = RuntimeId::parse("nodejs22.x")?;
    let functions = [function_use(&function, "queue-worker", &runtime)];
    let calendar = [
        milestone(
            "nodejs22.x",
            MilestoneKind::Deprecation,
            "2032-02-29",
            "leap-day",
        )?,
        milestone("nodejs22.x", MilestoneKind::Block, "2032-03-01", "next-day")?,
    ];
    let assess = |days| {
        assess_lambda_exposure(
            &functions,
            &calendar,
            date(2031, Month::April, 4),
            days,
            ScopeOutcome::Complete,
        )
    };
    let before = assess(330)?;
    assert!(before.exposures.is_empty() && before.absence_asserted);
    let inclusive = assess(331)?;
    assert_eq!(inclusive.status, LambdaExposureStatus::Complete);
    assert!(matches!(
        inclusive.exposures.as_slice(),
        [row] if row.function == &function
            && row.milestone_date == date(2032, Month::February, 29)
            && row.milestone_source_id == "leap-day"
    ));
    let after = assess(332)?;
    assert!(matches!(
        after.exposures.as_slice(),
        [first, second] if first.milestone_source_id == "leap-day"
            && second.milestone_source_id == "next-day"
    ));
    Ok(())
}

#[test]
fn rejects_unrelated_resources_and_false_function_bindings_then_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let function = key("orders-handler");
    let unrelated_bucket = key_with_kind("orders-handler", "AWS::S3::Bucket");
    let unrelated_queue = key_with_kind("orders-handler", "AWS::SQS::Queue");
    let mismatched_name = key("different-handler");
    let runtime = RuntimeId::parse("python3.13")?;
    let calendar = [milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        "calendar/python313/deprecation",
    )?];
    let as_of = date(2031, Month::April, 4);

    let accepted = assess_lambda_exposure(
        &[function_use(&function, "orders-handler", &runtime)],
        &calendar,
        as_of,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(accepted.status, LambdaExposureStatus::Complete);
    assert_eq!(accepted.exposures.len(), 1);
    assert_eq!(accepted.exposures[0].function, &function);
    assert_eq!(accepted.exposures[0].function_name, "orders-handler");
    assert_eq!(
        accepted.exposures[0].milestone_date,
        date(2031, Month::April, 5)
    );

    assert!(
        assess_lambda_exposure(
            &[function_use(&unrelated_bucket, "orders-handler", &runtime)],
            &calendar,
            as_of,
            1,
            ScopeOutcome::Complete,
        )
        .is_err()
    );
    assert!(
        assess_lambda_exposure(
            &[function_use(&unrelated_queue, "orders-handler", &runtime)],
            &calendar,
            as_of,
            1,
            ScopeOutcome::Complete,
        )
        .is_err()
    );
    assert!(
        assess_lambda_exposure(
            &[function_use(&mismatched_name, "orders-handler", &runtime)],
            &calendar,
            as_of,
            1,
            ScopeOutcome::Complete,
        )
        .is_err()
    );

    let recovered = assess_lambda_exposure(
        &[function_use(&function, "orders-handler", &runtime)],
        &calendar,
        as_of,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn unknown_runtime_after_success_does_not_retain_exposure_or_assert_absence()
-> Result<(), Box<dyn std::error::Error>> {
    let known_function = key("known-handler");
    let unknown_function = key("unknown-handler");
    let known_runtime = RuntimeId::parse("python3.13")?;
    let unlisted_runtime = RuntimeId::parse("ruby4.0")?;
    let known_functions = [function_use(
        &known_function,
        "known-handler",
        &known_runtime,
    )];
    let calendar = [milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        "calendar/python313/deprecation",
    )?];
    let accepted = assess_lambda_exposure(
        &known_functions,
        &calendar,
        date(2031, Month::April, 4),
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(accepted.status, LambdaExposureStatus::Complete);
    assert_eq!(accepted.exposures.len(), 1);

    let mixed_functions = [
        function_use(&known_function, "known-handler", &known_runtime),
        function_use(&unknown_function, "unknown-handler", &unlisted_runtime),
    ];
    let rejected = assess_lambda_exposure(
        &mixed_functions,
        &calendar,
        date(2031, Month::April, 4),
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(rejected.status, LambdaExposureStatus::Unknown);
    assert_eq!(rejected.coverage, ScopeOutcome::Complete);
    assert!(rejected.exposures.is_empty());
    assert_eq!(rejected.unknowns.len(), 1);
    assert_eq!(rejected.unknowns[0].function, &unknown_function);
    assert_eq!(rejected.unknowns[0].function_name, "unknown-handler");
    assert_eq!(rejected.unknowns[0].runtime.as_str(), "ruby4.0");
    assert_eq!(rejected.unknowns[0].state, LambdaLifecycleState::Unknown);
    assert!(!rejected.absence_asserted);

    let accepted_again = assess_lambda_exposure(
        &known_functions,
        &calendar,
        date(2031, Month::April, 4),
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(accepted_again, accepted);
    Ok(())
}

#[test]
fn boundary_dates_filter_outside_horizon_and_do_not_claim_no_exposure_on_partial_coverage()
-> Result<(), Box<dyn std::error::Error>> {
    let function = key("boundary-handler");
    let runtime = RuntimeId::parse("python3.13")?;
    let functions = [function_use(&function, "boundary-handler", &runtime)];
    let calendar = [
        milestone(
            "python3.13",
            MilestoneKind::Deprecation,
            "2031-01-01",
            "calendar/on-as-of",
        )?,
        milestone(
            "python3.13",
            MilestoneKind::Block,
            "2031-01-02",
            "calendar/on-horizon-end",
        )?,
        milestone(
            "python3.13",
            MilestoneKind::Deprecation,
            "2031-01-03",
            "calendar/after-horizon",
        )?,
    ];

    let report = assess_lambda_exposure(
        &functions,
        &calendar,
        date(2031, Month::January, 1),
        1,
        ScopeOutcome::Partial,
    )?;
    assert_eq!(report.status, LambdaExposureStatus::Incomplete);
    assert_eq!(report.coverage, ScopeOutcome::Partial);
    assert_eq!(report.exposures.len(), 2);
    assert_eq!(
        report.exposures[0].milestone_kind,
        MilestoneKind::Deprecation
    );
    assert_eq!(
        report.exposures[0].milestone_date,
        date(2031, Month::January, 1)
    );
    assert_eq!(report.exposures[0].milestone_source_id, "calendar/on-as-of");
    assert_eq!(report.exposures[1].milestone_kind, MilestoneKind::Block);
    assert_eq!(
        report.exposures[1].milestone_date,
        date(2031, Month::January, 2)
    );
    assert_eq!(
        report.exposures[1].milestone_source_id,
        "calendar/on-horizon-end"
    );
    assert!(report.unknowns.is_empty());
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn comparison_and_input_limits_are_inclusive_for_unequal_dimensions()
-> Result<(), Box<dyn std::error::Error>> {
    let runtime = RuntimeId::parse("python3.13")?;
    let function = key("bounded-handler");
    let inner_function = function_use(&function, "bounded-handler", &runtime);
    let functions = vec![inner_function; 4097];
    let future_milestone = milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2032-01-01",
        "calendar/future",
    )?;
    let calendar = vec![future_milestone; 4097];
    let as_of = date(2031, Month::January, 1);

    for (function_count, milestone_count) in [(32, 128), (128, 32)] {
        let report = assess_lambda_exposure(
            &functions[..function_count],
            &calendar[..milestone_count],
            as_of,
            0,
            ScopeOutcome::Complete,
        )?;
        assert_eq!(report.status, LambdaExposureStatus::Complete);
        assert!(report.exposures.is_empty());
        assert!(report.unknowns.is_empty());
        assert!(report.absence_asserted);
    }

    for (function_count, milestone_count) in [(33, 128), (129, 32)] {
        assert!(matches!(
            assess_lambda_exposure(
                &functions[..function_count],
                &calendar[..milestone_count],
                as_of,
                0,
                ScopeOutcome::Complete,
            ),
            Err(LambdaExposureError::InputLimitExceeded)
        ));
    }

    for (function_count, milestone_count) in [(1, 4096), (4096, 1)] {
        let report = assess_lambda_exposure(
            &functions[..function_count],
            &calendar[..milestone_count],
            as_of,
            0,
            ScopeOutcome::Complete,
        )?;
        assert_eq!(report.status, LambdaExposureStatus::Complete);
        assert!(report.exposures.is_empty());
        assert!(report.unknowns.is_empty());
        assert!(report.absence_asserted);
    }

    for (function_count, milestone_count) in [(1, 4097), (4097, 1)] {
        assert!(matches!(
            assess_lambda_exposure(
                &functions[..function_count],
                &calendar[..milestone_count],
                as_of,
                0,
                ScopeOutcome::Complete,
            ),
            Err(LambdaExposureError::InputLimitExceeded)
        ));
    }
    Ok(())
}

#[test]
fn complete_empty_result_is_asserted_only_when_inventory_is_complete()
-> Result<(), Box<dyn std::error::Error>> {
    let function = key("not-yet-due");
    let runtime = RuntimeId::parse("python3.13")?;
    let functions = [function_use(&function, "not-yet-due", &runtime)];
    let calendar = [milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2032-01-01",
        "calendar/future",
    )?];
    let complete = assess_lambda_exposure(
        &functions,
        &calendar,
        date(2031, Month::January, 1),
        30,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(complete.status, LambdaExposureStatus::Complete);
    assert!(complete.exposures.is_empty());
    assert!(complete.absence_asserted);

    let zero_horizon = assess_lambda_exposure(
        &functions,
        &calendar,
        date(2031, Month::January, 1),
        0,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(zero_horizon.status, LambdaExposureStatus::Complete);
    assert!(zero_horizon.exposures.is_empty());
    assert!(zero_horizon.absence_asserted);

    for coverage in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ] {
        let incomplete = assess_lambda_exposure(
            &functions,
            &calendar,
            date(2031, Month::January, 1),
            30,
            coverage,
        )?;
        assert_eq!(incomplete.status, LambdaExposureStatus::Incomplete);
        assert_eq!(incomplete.coverage, coverage);
        assert!(incomplete.exposures.is_empty());
        assert!(!incomplete.absence_asserted);
    }
    Ok(())
}

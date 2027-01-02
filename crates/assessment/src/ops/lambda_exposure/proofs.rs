use super::{LambdaExposureError, LambdaExposureStatus, LambdaRuntimeUse, assess_lambda_exposure};
use crate::ops::calendar::{CalendarDate, MilestoneKind, parse_date};
use crate::ops::lambda_lifecycle::{
    LambdaCalendarRow, LambdaMilestone, RuntimeId, parse_lambda_milestone,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};

fn date(value: &str) -> CalendarDate {
    match parse_date(value) {
        Ok(date) => date,
        Err(_) => panic!("invalid proof date fixture"),
    }
}

fn function_key(id: &str) -> ResourceKey {
    function_key_with_kind("aws:lambda:function", id)
}

fn function_key_with_kind(kind: &str, id: &str) -> ResourceKey {
    let account = match AccountId::parse("123456789012") {
        Ok(account) => account,
        Err(_) => panic!("invalid account fixture"),
    };
    let region = match Region::parse("us-west-2") {
        Ok(region) => region,
        Err(_) => panic!("invalid region fixture"),
    };
    let kind = match Kind::parse(kind) {
        Ok(kind) => kind,
        Err(_) => panic!("invalid kind fixture"),
    };
    let id = match ResourceId::parse(id) {
        Ok(id) => id,
        Err(_) => panic!("invalid resource fixture"),
    };
    ResourceKey {
        account,
        region,
        kind,
        id,
    }
}

fn runtime(text: &str) -> RuntimeId {
    match RuntimeId::parse(text) {
        Ok(runtime) => runtime,
        Err(_) => panic!("invalid runtime fixture"),
    }
}

fn milestone(runtime: &str, kind: MilestoneKind, date: &str, source_id: &str) -> LambdaMilestone {
    match parse_lambda_milestone(&LambdaCalendarRow {
        runtime,
        kind,
        date,
        source_id,
    }) {
        Ok(milestone) => milestone,
        Err(_) => panic!("invalid lifecycle fixture"),
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn public_assessment_retains_exposure_unknowns_and_coverage_boundary() {
    let key = function_key("arn:aws:lambda:us-west-2:123456789012:function:payments");
    let other_key = function_key("arn:aws:lambda:us-west-2:123456789012:function:worker");
    let python = runtime("python3.13");
    let provided = runtime("provided.al2");
    let function = LambdaRuntimeUse {
        function: &key,
        function_name: "payments",
        runtime: &python,
    };
    let deprecation = milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        "lambda:python3.13:deprecation",
    );
    let block = milestone(
        "python3.13",
        MilestoneKind::Block,
        "2032-03-01",
        "lambda:python3.13:block",
    );
    let latest = milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "9999-12-31",
        "lambda:python3.13:latest",
    );
    let outside = milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-06",
        "lambda:python3.13:outside",
    );
    let calendar = [deprecation, block];
    let unmatched = LambdaRuntimeUse {
        function: &other_key,
        function_name: "worker",
        runtime: &provided,
    };
    let selector: u8 = kani::any();
    match selector {
        0 => {
            let report = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.status, LambdaExposureStatus::Complete);
            assert_eq!(report.exposures.len(), 1);
            let exposure = &report.exposures[0];
            assert_eq!(exposure.function, &key);
            assert_eq!(exposure.function_name, "payments");
            assert_eq!(exposure.runtime.as_str(), "python3.13");
            assert_eq!(exposure.milestone_kind, MilestoneKind::Deprecation);
            assert_eq!(exposure.milestone_date, date("2031-04-05"));
            assert_eq!(
                exposure.milestone_source_id,
                "lambda:python3.13:deprecation"
            );
            kani::cover!(selector == 0, "dated exposure and source retained");
        }
        1 => {
            let report = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2031-04-05"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.exposures.len(), 1);
            assert_eq!(report.exposures[0].milestone_date, date("2031-04-05"));
            assert!(!report.absence_asserted);
            kani::cover!(
                selector == 1,
                "as-of date is included in the assessment horizon"
            );
        }
        2 => {
            let report = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2032-02-28"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.exposures.len(), 1);
            assert_eq!(report.exposures[0].milestone_date, date("2032-03-01"));
            kani::cover!(selector == 2, "inclusive horizon-end block retained");
        }
        3 => {
            let accepted = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(accepted.exposures.len(), 1);
            assert_eq!(accepted.exposures[0].milestone_date, date("2031-04-05"));

            let rejected = match assess_lambda_exposure(
                &[function, unmatched],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(rejected.status, LambdaExposureStatus::Unknown);
            assert!(rejected.exposures.is_empty());
            assert!(!rejected.absence_asserted);
            assert_eq!(rejected.unknowns.len(), 1);
            assert_eq!(rejected.unknowns[0].function, &other_key);
            assert_eq!(rejected.unknowns[0].function_name, "worker");
            assert_eq!(rejected.unknowns[0].runtime.as_str(), "provided.al2");
            kani::cover!(
                selector == 3,
                "unknown lifecycle after success publishes no stale exposure"
            );
        }
        4 => {
            let report = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Partial,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.status, LambdaExposureStatus::Incomplete);
            assert!(report.exposures.len() == 1);
            assert!(!report.absence_asserted);
            kani::cover!(selector == 4, "partial inventory does not assert absence");
        }
        5 => {
            let report = match assess_lambda_exposure(
                &[],
                &[],
                date("2031-04-04"),
                1,
                ScopeOutcome::Unobserved,
            ) {
                Ok(value) => value,
                Err(_) => panic!("empty assessment allocation failed"),
            };
            assert_eq!(report.status, LambdaExposureStatus::Incomplete);
            assert!(!report.absence_asserted);
            kani::cover!(
                selector == 5,
                "unobserved inventory is not absence evidence"
            );
        }
        6 => {
            let report = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("9999-12-31"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.status, LambdaExposureStatus::Complete);
            assert!(report.exposures.is_empty());
            assert!(report.absence_asserted);
            kani::cover!(
                selector == 6,
                "maximum date with an extending horizon remains assessable"
            );
        }
        7 => {
            let other = LambdaRuntimeUse {
                function: &other_key,
                function_name: "worker",
                runtime: &python,
            };
            let report = match assess_lambda_exposure(
                &[function, other],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.exposures.len(), 2);
            assert_eq!(report.exposures[0].function.id, key.id);
            assert_eq!(report.exposures[1].function.id, other_key.id);
            kani::cover!(
                selector == 7,
                "exposures retain distinct function identities"
            );
        }
        8 => {
            let report = match assess_lambda_exposure(
                &[function],
                &[latest],
                date("9999-12-30"),
                2,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.status, LambdaExposureStatus::Complete);
            assert_eq!(report.exposures.len(), 1);
            assert_eq!(report.exposures[0].function, &key);
            assert_eq!(
                report.exposures[0].milestone_kind,
                MilestoneKind::Deprecation
            );
            assert_eq!(report.exposures[0].milestone_date, date("9999-12-31"));
            assert_eq!(
                report.exposures[0].milestone_source_id,
                "lambda:python3.13:latest"
            );
            assert!(!report.absence_asserted);
            kani::cover!(
                selector == 8,
                "final representable date remains exposed beyond the date limit"
            );
        }
        11 => {
            let invalid_key = function_key_with_kind("aws:s3:bucket", "payments");
            let invalid = LambdaRuntimeUse {
                function: &invalid_key,
                function_name: "payments",
                runtime: &python,
            };
            let accepted = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(accepted.exposures.len(), 1);
            assert_eq!(
                assess_lambda_exposure(
                    &[invalid],
                    &calendar,
                    date("2031-04-04"),
                    1,
                    ScopeOutcome::Complete,
                ),
                Err(LambdaExposureError::InvalidFunctionIdentity),
            );
            let recovered = match assess_lambda_exposure(
                &[function],
                &calendar,
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(recovered, accepted);
            kani::cover!(
                selector == 11,
                "invalid identity is rejected without stale output"
            );
        }
        10 => {
            let report = match assess_lambda_exposure(
                &[function],
                &[outside],
                date("2031-04-04"),
                1,
                ScopeOutcome::Complete,
            ) {
                Ok(value) => value,
                Err(_) => panic!("bounded assessment allocation failed"),
            };
            assert_eq!(report.status, LambdaExposureStatus::Complete);
            assert!(report.exposures.is_empty());
            assert!(report.absence_asserted);
            kani::cover!(
                selector == 10,
                "milestone immediately after the horizon is excluded"
            );
        }
        9 => {
            for coverage in [
                ScopeOutcome::Partial,
                ScopeOutcome::Inaccessible,
                ScopeOutcome::Unsupported,
                ScopeOutcome::Failed,
                ScopeOutcome::Unobserved,
            ] {
                let report = match assess_lambda_exposure(&[], &[], date("2031-04-04"), 1, coverage)
                {
                    Ok(value) => value,
                    Err(_) => panic!("empty assessment allocation failed"),
                };
                assert_ne!(report.status, LambdaExposureStatus::Complete);
                assert!(!report.absence_asserted);
            }
            kani::cover!(
                selector == 9,
                "every incomplete inventory outcome refuses absence"
            );
        }
        _ => kani::cover!(
            selector > 11,
            "remaining selector values are bounded residual cases"
        ),
    }
}

#[kani::proof]
fn preflight_rejects_the_first_comparison_beyond_the_product_cap() {
    let function_count: usize = kani::any();
    kani::assume(function_count >= 2 && function_count <= super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES);
    let calendar_at_limit = super::MAX_LAMBDA_EXPOSURE_COMPARISONS / function_count;
    let calendar_after_limit = calendar_at_limit + 1;

    assert!(super::decision::inputs_within_limits(
        function_count,
        calendar_at_limit
    ));
    assert!(calendar_after_limit <= super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES);
    assert!(!super::decision::inputs_within_limits(
        function_count,
        calendar_after_limit
    ));
    assert!(function_count * calendar_at_limit <= super::MAX_LAMBDA_EXPOSURE_COMPARISONS);
    assert!(function_count * calendar_after_limit > super::MAX_LAMBDA_EXPOSURE_COMPARISONS);
    assert!(super::decision::inputs_within_limits(2, 2048));
    assert!(!super::decision::inputs_within_limits(2, 2049));
    kani::cover!(
        function_count == 2,
        "two functions exercise the exact product boundary"
    );
    kani::cover!(
        function_count == super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES,
        "maximum function count remains in the bounded domain"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn bounded_public_projection_preserves_each_selected_input_pair() {
    let payments_key = function_key("arn:aws:lambda:us-west-2:123456789012:function:payments");
    let worker_key = function_key("arn:aws:lambda:us-west-2:123456789012:function:worker");
    let python = runtime("python3.13");
    let functions = [
        LambdaRuntimeUse {
            function: &payments_key,
            function_name: "payments",
            runtime: &python,
        },
        LambdaRuntimeUse {
            function: &worker_key,
            function_name: "worker",
            runtime: &python,
        },
    ];
    let calendar = [
        milestone(
            "python3.13",
            MilestoneKind::Deprecation,
            "2031-04-05",
            "lambda:python3.13:deprecation",
        ),
        milestone(
            "python3.13",
            MilestoneKind::Block,
            "2031-04-06",
            "lambda:python3.13:block",
        ),
    ];
    let function_count: usize = kani::any();
    let calendar_count: usize = kani::any();
    kani::assume(function_count <= functions.len());
    kani::assume(calendar_count <= calendar.len());
    let selected_functions = &functions[..function_count];
    let selected_calendar = &calendar[..calendar_count];

    let report = match assess_lambda_exposure(
        selected_functions,
        selected_calendar,
        date("2031-04-04"),
        2,
        ScopeOutcome::Complete,
    ) {
        Ok(value) => value,
        Err(_) => panic!("bounded assessment allocation failed"),
    };

    assert_eq!(report.coverage, ScopeOutcome::Complete);
    if !selected_functions.is_empty() && selected_calendar.is_empty() {
        assert_eq!(report.status, LambdaExposureStatus::Unknown);
        assert!(report.exposures.is_empty());
        assert_eq!(report.unknowns.len(), selected_functions.len());
        assert!(!report.absence_asserted);
        for (unknown, function) in report.unknowns.iter().zip(selected_functions) {
            assert_eq!(unknown.function, function.function);
            assert_eq!(unknown.function_name, function.function_name);
            assert_eq!(unknown.runtime.as_str(), function.runtime.as_str());
        }
    } else {
        assert_eq!(report.status, LambdaExposureStatus::Complete);
        assert!(report.unknowns.is_empty());
        assert_eq!(
            report.exposures.len(),
            selected_functions.len() * selected_calendar.len(),
        );
        assert_eq!(report.absence_asserted, report.exposures.is_empty());

        let mut exposure_index = 0;
        for function in selected_functions {
            for lifecycle in selected_calendar {
                match report.exposures.get(exposure_index) {
                    Some(exposure) => {
                        assert_eq!(exposure.function, function.function);
                        assert_eq!(exposure.function_name, function.function_name);
                        assert_eq!(exposure.runtime.as_str(), function.runtime.as_str());
                        assert_eq!(exposure.milestone_kind, lifecycle.kind());
                        assert_eq!(exposure.milestone_date, lifecycle.date());
                        assert_eq!(exposure.milestone_source_id, lifecycle.source_id());
                    }
                    None => panic!("input pair missing from public projection"),
                }
                exposure_index += 1;
            }
        }
        assert_eq!(exposure_index, report.exposures.len());
    }
    kani::cover!(
        function_count == 0,
        "empty function projection is reachable"
    );
    kani::cover!(
        function_count == 1,
        "single-function projection is reachable"
    );
    kani::cover!(
        function_count == 2,
        "maximum bounded function projection is reachable"
    );
    kani::cover!(
        calendar_count == 0,
        "empty lifecycle projection is reachable"
    );
    kani::cover!(
        calendar_count == 1,
        "single-milestone projection is reachable"
    );
    kani::cover!(
        calendar_count == 2,
        "maximum bounded lifecycle projection is reachable"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn every_u16_horizon_preserves_adjacent_milestone_decision() {
    let key = function_key("arn:aws:lambda:us-west-2:123456789012:function:payments");
    let python = runtime("python3.13");
    let function = LambdaRuntimeUse {
        function: &key,
        function_name: "payments",
        runtime: &python,
    };
    let deprecation = milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        "lambda:python3.13:deprecation",
    );
    let horizon_days: u16 = kani::any();
    let report = match assess_lambda_exposure(
        &[function],
        &[deprecation],
        date("2031-04-04"),
        horizon_days,
        ScopeOutcome::Complete,
    ) {
        Ok(value) => value,
        Err(_) => panic!("bounded assessment allocation failed"),
    };

    assert_eq!(report.status, LambdaExposureStatus::Complete);
    if horizon_days == 0 {
        assert!(report.exposures.is_empty());
        assert!(report.absence_asserted);
    } else {
        assert_eq!(report.exposures.len(), 1);
        assert_eq!(report.exposures[0].function, &key);
        assert_eq!(report.exposures[0].function_name, "payments");
        assert_eq!(
            report.exposures[0].milestone_kind,
            MilestoneKind::Deprecation
        );
        assert_eq!(report.exposures[0].milestone_date, date("2031-04-05"));
        assert_eq!(
            report.exposures[0].milestone_source_id,
            "lambda:python3.13:deprecation"
        );
        assert!(!report.absence_asserted);
    }
    kani::cover!(
        horizon_days == 0,
        "empty horizon excludes the adjacent milestone"
    );
    kani::cover!(
        horizon_days == 1,
        "first inclusive horizon day exposes the milestone"
    );
    kani::cover!(
        horizon_days == u16::MAX,
        "largest horizon retains the milestone"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn every_incomplete_inventory_outcome_refuses_absence_at_horizon_boundaries() {
    let coverage_choice: u8 = kani::any();
    let coverage = match coverage_choice {
        0 => ScopeOutcome::Partial,
        1 => ScopeOutcome::Inaccessible,
        2 => ScopeOutcome::Unsupported,
        3 => ScopeOutcome::Failed,
        4 => ScopeOutcome::Unobserved,
        _ => ScopeOutcome::Unobserved,
    };
    let key = function_key("arn:aws:lambda:us-west-2:123456789012:function:payments");
    let python = runtime("python3.13");
    let function = LambdaRuntimeUse {
        function: &key,
        function_name: "payments",
        runtime: &python,
    };
    let deprecation = milestone(
        "python3.13",
        MilestoneKind::Deprecation,
        "2031-04-05",
        "lambda:python3.13:deprecation",
    );
    let horizon_days: u16 = kani::any();
    let report = match assess_lambda_exposure(
        &[function],
        &[deprecation],
        date("2031-04-04"),
        horizon_days,
        coverage,
    ) {
        Ok(value) => value,
        Err(_) => panic!("bounded assessment allocation failed"),
    };

    assert_eq!(report.status, LambdaExposureStatus::Incomplete);
    assert!(!report.absence_asserted);
    if horizon_days == 0 {
        assert!(report.exposures.is_empty());
    } else {
        assert_eq!(report.exposures.len(), 1);
        assert_eq!(report.exposures[0].function, &key);
        assert_eq!(report.exposures[0].function_name, "payments");
        assert_eq!(
            report.exposures[0].milestone_kind,
            MilestoneKind::Deprecation
        );
        assert_eq!(report.exposures[0].milestone_date, date("2031-04-05"));
        assert_eq!(
            report.exposures[0].milestone_source_id,
            "lambda:python3.13:deprecation"
        );
    }
    kani::cover!(
        coverage_choice == 0,
        "partial inventory outcome is reachable"
    );
    kani::cover!(
        coverage_choice == 1,
        "inaccessible inventory outcome is reachable"
    );
    kani::cover!(
        coverage_choice == 2,
        "unsupported inventory outcome is reachable"
    );
    kani::cover!(
        coverage_choice == 3,
        "failed inventory outcome is reachable"
    );
    kani::cover!(
        coverage_choice == 4,
        "unobserved inventory outcome is reachable"
    );
    kani::cover!(
        coverage_choice > 4,
        "invalid coverage selector remains incomplete"
    );
    kani::cover!(
        horizon_days == 0,
        "zero horizon excludes adjacent milestone"
    );
    kani::cover!(
        horizon_days == 1,
        "adjacent milestone is retained without asserting absence"
    );
    kani::cover!(
        horizon_days == u16::MAX,
        "maximum horizon remains incomplete"
    );
}

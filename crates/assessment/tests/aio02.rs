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

use inventory_assessment::{
    ops::{
        health_change::{
            HealthEventStatus, HealthEvidenceError, MAX_HEALTH_BATCH_RECORDS, ScheduledChange,
            ScheduledChangeInput,
        },
        health_coverage::{
            HealthCoverage, HealthCoverageError, HealthCoverageStatus, HealthCoverageUnknownReason,
            classify_health_coverage,
        },
    },
    snapshot::s02::{
        ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
    },
};
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome,
    ServiceId,
};
use inventory_fleet_core::Partition;

const START: i64 = 1_000;
const END: i64 = 2_000;

fn account(value: &str) -> AccountId {
    AccountId::parse(value).expect("valid fixture account")
}

fn region(value: &str) -> Region {
    Region::parse(value).expect("valid fixture region")
}

fn service(value: &str) -> ServiceId {
    ServiceId::parse(value).expect("valid fixture service")
}

fn parsed_operation(value: &str) -> OperationId {
    OperationId::parse(value).expect("valid fixture operation")
}

fn instant(value: i64) -> EpochMillis {
    EpochMillis::new(value).expect("valid fixture timestamp")
}

fn snapshot(
    accounts: &[&str],
    regions: &[&str],
    services: &[&str],
    operations: &[&str],
    outcomes: &[(&str, &str, &str, &str, ScopeOutcome)],
) -> SweepSnapshot {
    let sweep_identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: accounts.iter().map(|value| account(value)).collect(),
        regions: regions.iter().map(|value| region(value)).collect(),
        services: services.iter().map(|value| service(value)).collect(),
        operations: operations
            .iter()
            .map(|value| parsed_operation(value))
            .collect(),
        mode: SweepMode::Full,
        started_at: instant(START),
        finished_at: instant(END),
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("health-coverage-test").expect("valid fixture sweep id"),
    })
    .expect("valid fixture identity");
    let coverage = outcomes
        .iter()
        .map(
            |(account_id, region_name, service_name, operation_name, outcome)| {
                ScopeCoverage::new(
                    account(account_id),
                    region(region_name),
                    service(service_name),
                    parsed_operation(operation_name),
                    *outcome,
                )
            },
        )
        .collect();
    SweepSnapshot::new(sweep_identity, coverage).expect("valid fixture snapshot")
}

fn health_snapshot(outcomes: &[(&str, &str, ScopeOutcome)]) -> SweepSnapshot {
    let scopes = outcomes
        .iter()
        .map(|(account_id, region_name, outcome)| {
            (
                *account_id,
                *region_name,
                "health",
                "DescribeEvents",
                *outcome,
            )
        })
        .collect::<Vec<_>>();
    snapshot(
        &["111111111111"],
        &["us-east-1", "us-west-2"],
        &["health"],
        &["DescribeEvents"],
        &scopes,
    )
}

fn resource_key(account_id: &str, region_name: &str) -> ResourceKey {
    ResourceKey {
        account: account(account_id),
        region: region(region_name),
        kind: Kind::parse("AWS::Test::Node").expect("valid fixture resource kind"),
        id: ResourceId::parse("node-1").expect("valid fixture resource id"),
    }
}

fn event(
    region_name: &str,
    targets: Option<Vec<ResourceKey>>,
    start: i64,
    end: Option<i64>,
) -> ScheduledChange {
    let region = region(region_name);
    ScheduledChange::new(ScheduledChangeInput {
        event_arn: format!("arn:aws:health:{region_name}::event/EC2/MAINTENANCE/abc"),
        source_id: "health:coverage-test".to_owned(),
        status: HealthEventStatus::Scheduled,
        affected_resources: targets,
        region,
        start: instant(start),
        end: end.map(instant),
    })
    .expect("valid fixture scheduled change")
}

fn classify<'a>(
    snapshot: &'a SweepSnapshot,
    operation: &'a OperationId,
    events: &[ScheduledChange],
) -> Result<Vec<HealthCoverage<'a>>, HealthCoverageError> {
    classify_health_coverage(snapshot, operation, events)
}

fn coverage_for<'result, 'snapshot>(
    coverage: &'result [HealthCoverage<'snapshot>],
    account_id: &AccountId,
    region_name: &Region,
) -> &'result HealthCoverage<'snapshot> {
    coverage
        .iter()
        .find(|item| item.account() == account_id && item.region() == region_name)
        .expect("fixture scope has a classification")
}

#[test]
fn mixed_batch_filters_event_time_and_region_independently_in_either_order() {
    let snapshot = health_snapshot(&[
        ("111111111111", "us-west-2", ScopeOutcome::Complete),
        ("111111111111", "us-east-1", ScopeOutcome::Complete),
    ]);
    let operation = parsed_operation("DescribeEvents");
    let account_id = account("111111111111");
    let west = region("us-west-2");
    let east = region("us-east-1");
    let mut events = [
        event(
            "us-west-2",
            Some(vec![resource_key("111111111111", "us-west-2")]),
            END,
            Some(END + 1),
        ),
        event(
            "us-east-1",
            Some(vec![resource_key("111111111111", "us-east-1")]),
            END + 1,
            Some(END + 2),
        ),
    ];
    for _ in 0..2 {
        let result = classify(&snapshot, &operation, &events).expect("valid mixed event batch");
        assert_eq!(
            coverage_for(&result, &account_id, &west).status(),
            HealthCoverageStatus::EventsObserved
        );
        assert_eq!(
            coverage_for(&result, &account_id, &east).status(),
            HealthCoverageStatus::NoEventsObserved
        );
        events.reverse();
    }
}

#[test]
fn complete_empty_region_is_clear_and_other_regions_without_coverage_stay_unknown() {
    let snapshot = health_snapshot(&[("111111111111", "us-west-2", ScopeOutcome::Complete)]);
    let operation = parsed_operation("DescribeEvents");
    let result = classify(&snapshot, &operation, &[]).expect("valid coverage input");
    let account_id = account("111111111111");
    let west = region("us-west-2");
    let east = region("us-east-1");
    let clear = coverage_for(&result, &account_id, &west);
    assert_eq!(clear.account(), &account_id);
    assert_eq!(clear.region(), &west);
    assert_eq!(clear.operation(), &operation);
    assert_eq!(clear.start(), instant(START));
    assert_eq!(clear.end(), instant(END));
    assert_eq!(clear.outcome(), ScopeOutcome::Complete);
    assert_eq!(clear.status(), HealthCoverageStatus::NoEventsObserved);
    assert_eq!(
        coverage_for(&result, &account_id, &east).status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );

    let repeated = classify(&snapshot, &operation, &[]).expect("repeated coverage input");
    assert_eq!(repeated, result);
}

#[test]
fn each_health_scope_outcome_controls_whether_a_matching_event_can_be_reported() {
    let accounts = [
        "111111111111",
        "222222222222",
        "333333333333",
        "444444444444",
        "555555555555",
        "666666666666",
    ];
    let outcomes = [
        ScopeOutcome::Complete,
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ];
    let scopes = accounts
        .iter()
        .zip(outcomes)
        .map(|(account_id, outcome)| {
            (
                *account_id,
                "us-west-2",
                "health",
                "DescribeEvents",
                outcome,
            )
        })
        .collect::<Vec<_>>();
    let snapshot = snapshot(
        &accounts,
        &["us-east-1", "us-west-2"],
        &["health"],
        &["DescribeEvents"],
        &scopes,
    );
    let operation = parsed_operation("DescribeEvents");
    let targets = accounts
        .iter()
        .map(|account_id| resource_key(account_id, "us-west-2"))
        .collect();
    let change = event("us-west-2", Some(targets), START, Some(END));
    let result =
        classify(&snapshot, &operation, &[change]).expect("valid event and coverage input");

    let expected = [
        HealthCoverageStatus::EventsObserved,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Partial),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Inaccessible),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unsupported),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    ];
    for ((account_id, outcome), expected_status) in accounts.iter().zip(outcomes).zip(expected) {
        let actual = coverage_for(&result, &account(account_id), &region("us-west-2"));
        assert_eq!(actual.outcome(), outcome);
        assert_eq!(actual.status(), expected_status);
        assert_eq!(
            coverage_for(&result, &account(account_id), &region("us-east-1")).status(),
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
        );
    }

    let failed_snapshot = health_snapshot(&[("111111111111", "us-west-2", ScopeOutcome::Failed)]);
    let failed_after_success =
        classify(&failed_snapshot, &operation, &[]).expect("failed scope is classified");
    assert_eq!(
        coverage_for(
            &failed_after_success,
            &account("111111111111"),
            &region("us-west-2"),
        )
        .status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed),
    );
    assert_eq!(
        coverage_for(&result, &account("111111111111"), &region("us-west-2")).status(),
        HealthCoverageStatus::EventsObserved,
    );
    assert_eq!(
        classify(
            &snapshot,
            &operation,
            &[event(
                "us-west-2",
                Some(
                    accounts
                        .iter()
                        .map(|account_id| resource_key(account_id, "us-west-2"))
                        .collect()
                ),
                START,
                Some(END),
            )]
        )
        .expect("valid coverage after failed scope"),
        result
    );
}

#[test]
fn absent_health_service_operation_or_scope_never_authorizes_a_clear_result() {
    let operation = parsed_operation("DescribeEvents");
    let without_health_service = snapshot(
        &["111111111111"],
        &["us-west-2"],
        &["ec2"],
        &["DescribeEvents"],
        &[],
    );
    let without_operation = snapshot(
        &["111111111111"],
        &["us-west-2"],
        &["health"],
        &["ListEvents"],
        &[],
    );
    let without_scope = snapshot(
        &["111111111111"],
        &["us-west-2"],
        &["health"],
        &["DescribeEvents"],
        &[],
    );

    for snapshot in [without_health_service, without_operation, without_scope] {
        let result =
            classify(&snapshot, &operation, &[]).expect("valid snapshot with missing authority");
        assert_eq!(result.len(), 1);
        assert_eq!(
            result[0].status(),
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
        );
        assert_ne!(result[0].status(), HealthCoverageStatus::NoEventsObserved);
    }

    let event_details_operation = parsed_operation("DescribeEventDetails");
    let complete_event_details_snapshot = snapshot(
        &["111111111111"],
        &["us-west-2"],
        &["health"],
        &["DescribeEventDetails"],
        &[(
            "111111111111",
            "us-west-2",
            "health",
            "DescribeEventDetails",
            ScopeOutcome::Complete,
        )],
    );
    let unsupported_listing = classify(
        &complete_event_details_snapshot,
        &event_details_operation,
        &[],
    )
    .expect("complete details evidence is classified conservatively");
    assert_eq!(unsupported_listing.len(), 1);
    assert_eq!(unsupported_listing[0].outcome(), ScopeOutcome::Complete,);
    assert_eq!(
        unsupported_listing[0].status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unsupported),
    );

    let failed_details_snapshot = snapshot(
        &["111111111111"],
        &["us-west-2"],
        &["health"],
        &["DescribeEventDetails"],
        &[(
            "111111111111",
            "us-west-2",
            "health",
            "DescribeEventDetails",
            ScopeOutcome::Failed,
        )],
    );
    let failed_details = classify(&failed_details_snapshot, &event_details_operation, &[])
        .expect("failed details evidence stays unknown");
    assert_eq!(failed_details[0].outcome(), ScopeOutcome::Failed);
    assert_eq!(
        failed_details[0].status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed),
    );
}

#[test]
fn non_health_scope_outcomes_never_substitute_for_health_evidence() {
    let operation = parsed_operation("DescribeEvents");
    let account_id = account("111111111111");
    let west = region("us-west-2");
    let cases = [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
        ScopeOutcome::Complete,
    ];

    for other_service_outcome in cases {
        let snapshot = snapshot(
            &["111111111111"],
            &["us-west-2"],
            &["health", "ec2"],
            &["DescribeEvents"],
            &[(
                "111111111111",
                "us-west-2",
                "ec2",
                "DescribeEvents",
                other_service_outcome,
            )],
        );
        let result =
            classify(&snapshot, &operation, &[]).expect("valid snapshot with no Health scope");
        let coverage = coverage_for(&result, &account_id, &west);
        assert_eq!(coverage.outcome(), ScopeOutcome::Unobserved);
        assert_eq!(
            coverage.status(),
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
        );
    }
}

#[test]
fn health_evidence_does_not_cross_account_region_or_operation() {
    let operation = parsed_operation("DescribeEvents");
    let snapshot = snapshot(
        &["111111111111", "222222222222", "333333333333"],
        &["us-central-1", "us-east-1", "us-west-2"],
        &["health", "ec2"],
        &["DescribeEvents", "ListEvents"],
        &[
            (
                "111111111111",
                "us-east-1",
                "ec2",
                "DescribeEvents",
                ScopeOutcome::Failed,
            ),
            (
                "111111111111",
                "us-west-2",
                "ec2",
                "ListEvents",
                ScopeOutcome::Failed,
            ),
            (
                "111111111111",
                "us-west-2",
                "ec2",
                "DescribeEvents",
                ScopeOutcome::Complete,
            ),
            (
                "111111111111",
                "us-west-2",
                "health",
                "ListEvents",
                ScopeOutcome::Complete,
            ),
            (
                "111111111111",
                "us-east-1",
                "health",
                "DescribeEvents",
                ScopeOutcome::Complete,
            ),
            (
                "222222222222",
                "us-west-2",
                "ec2",
                "DescribeEvents",
                ScopeOutcome::Failed,
            ),
            (
                "222222222222",
                "us-west-2",
                "health",
                "DescribeEvents",
                ScopeOutcome::Complete,
            ),
        ],
    );
    let result = classify(&snapshot, &operation, &[]).expect("valid snapshot with mixed scopes");
    let first_account = account("111111111111");
    let second_account = account("222222222222");
    let third_account = account("333333333333");
    let west = region("us-west-2");
    let east = region("us-east-1");
    let central = region("us-central-1");

    let wrong_operation = coverage_for(&result, &first_account, &west);
    assert_eq!(wrong_operation.outcome(), ScopeOutcome::Unobserved);
    assert_eq!(
        wrong_operation.status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );
    let wrong_region = coverage_for(&result, &first_account, &central);
    assert_eq!(wrong_region.outcome(), ScopeOutcome::Unobserved);
    assert_eq!(
        wrong_region.status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );
    let health_evidence = coverage_for(&result, &second_account, &west);
    assert_eq!(health_evidence.outcome(), ScopeOutcome::Complete);
    assert_eq!(
        health_evidence.status(),
        HealthCoverageStatus::NoEventsObserved
    );
    assert_eq!(
        coverage_for(&result, &third_account, &east).status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );
}

#[test]
fn event_region_target_and_interval_evidence_are_conservative() {
    let operation = parsed_operation("DescribeEvents");
    let snapshot = snapshot(
        &["111111111111"],
        &["us-west-2", "us-east-1", "us-central-1"],
        &["health"],
        &["DescribeEvents"],
        &[
            (
                "111111111111",
                "us-west-2",
                "health",
                "DescribeEvents",
                ScopeOutcome::Complete,
            ),
            (
                "111111111111",
                "us-east-1",
                "health",
                "DescribeEvents",
                ScopeOutcome::Complete,
            ),
            (
                "111111111111",
                "us-central-1",
                "health",
                "DescribeEvents",
                ScopeOutcome::Complete,
            ),
        ],
    );
    let account_id = account("111111111111");
    let west = region("us-west-2");
    let east = region("us-east-1");
    let central = region("us-central-1");

    let boundary = event(
        "us-west-2",
        Some(vec![resource_key("111111111111", "us-west-2")]),
        END,
        Some(END + 1),
    );
    let boundary_result =
        classify(&snapshot, &operation, &[boundary]).expect("inclusive interval boundary");
    assert_eq!(
        coverage_for(&boundary_result, &account_id, &west).status(),
        HealthCoverageStatus::EventsObserved,
    );
    assert_eq!(
        coverage_for(&boundary_result, &account_id, &east).status(),
        HealthCoverageStatus::NoEventsObserved,
    );

    let inconsistent_region = ScheduledChange::new(ScheduledChangeInput {
        event_arn: "arn:aws:health:us-west-2::event/EC2/MAINTENANCE/inconsistent".to_owned(),
        source_id: "health:coverage-test".to_owned(),
        status: HealthEventStatus::Scheduled,
        affected_resources: Some(vec![resource_key("111111111111", "us-west-2")]),
        region: east.clone(),
        start: instant(START),
        end: Some(instant(END)),
    })
    .expect("scheduled change retains independently supplied region evidence");
    let inconsistent_result = classify(&snapshot, &operation, &[inconsistent_region])
        .expect("inconsistent event region is classified conservatively");
    assert_eq!(
        coverage_for(&inconsistent_result, &account_id, &west).status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::UnscopedScheduledChange),
    );
    assert_eq!(
        coverage_for(&inconsistent_result, &account_id, &east).status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::UnscopedScheduledChange),
    );
    assert_eq!(
        coverage_for(&inconsistent_result, &account_id, &central).status(),
        HealthCoverageStatus::NoEventsObserved,
    );

    let outside = event(
        "us-west-2",
        Some(vec![resource_key("111111111111", "us-west-2")]),
        END + 1,
        Some(END + 2),
    );
    let outside_result =
        classify(&snapshot, &operation, &[outside]).expect("outside interval is accepted");
    assert_eq!(
        coverage_for(&outside_result, &account_id, &west).status(),
        HealthCoverageStatus::NoEventsObserved,
    );

    let other_account = event(
        "us-west-2",
        Some(vec![resource_key("222222222222", "us-west-2")]),
        START,
        Some(END),
    );
    assert_eq!(
        coverage_for(
            &classify(&snapshot, &operation, &[other_account])
                .expect("unrelated target is accepted"),
            &account_id,
            &west,
        )
        .status(),
        HealthCoverageStatus::NoEventsObserved,
    );

    for targets in [None, Some(Vec::new())] {
        let unscoped = event("us-west-2", targets, START, Some(END));
        let unscoped_result =
            classify(&snapshot, &operation, &[unscoped]).expect("unscoped event is accepted");
        assert_eq!(
            coverage_for(&unscoped_result, &account_id, &west).status(),
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::UnscopedScheduledChange,),
        );
        assert_eq!(
            coverage_for(&unscoped_result, &account_id, &east).status(),
            HealthCoverageStatus::NoEventsObserved,
        );
    }

    let incomplete_interval = event(
        "us-west-2",
        Some(vec![resource_key("111111111111", "us-west-2")]),
        START - 1,
        None,
    );
    assert_eq!(
        coverage_for(
            &classify(&snapshot, &operation, &[incomplete_interval])
                .expect("incomplete event interval is accepted"),
            &account_id,
            &west,
        )
        .status(),
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::UnscopedScheduledChange),
    );

    let open_ended = event(
        "us-west-2",
        Some(vec![resource_key("111111111111", "us-west-2")]),
        START,
        None,
    );
    assert_eq!(
        coverage_for(
            &classify(&snapshot, &operation, &[open_ended]).expect("open-ended event is accepted"),
            &account_id,
            &west,
        )
        .status(),
        HealthCoverageStatus::EventsObserved,
    );
}

#[test]
fn rejected_events_and_oversized_classification_recover_without_reusing_success() {
    let operation = parsed_operation("DescribeEvents");
    let snapshot = health_snapshot(&[("111111111111", "us-west-2", ScopeOutcome::Complete)]);
    let account_id = account("111111111111");
    let west = region("us-west-2");
    let valid_change = event(
        "us-west-2",
        Some(vec![resource_key("111111111111", "us-west-2")]),
        START,
        Some(END),
    );
    let valid_result = classify(&snapshot, &operation, &[valid_change.clone()])
        .expect("valid result before rejection");
    assert_eq!(
        coverage_for(&valid_result, &account_id, &west).status(),
        HealthCoverageStatus::EventsObserved,
    );

    let reversed = ScheduledChange::new(ScheduledChangeInput {
        event_arn: "arn:aws:health:us-west-2::event/EC2/MAINTENANCE/reversed".to_owned(),
        source_id: "health:coverage-test".to_owned(),
        status: HealthEventStatus::Scheduled,
        affected_resources: Some(vec![resource_key("111111111111", "us-west-2")]),
        region: west.clone(),
        start: instant(END),
        end: Some(instant(START)),
    });
    assert_eq!(reversed, Err(HealthEvidenceError::ReversedInterval));
    assert_eq!(
        classify(&snapshot, &operation, &[valid_change.clone()])
            .expect("valid result after rejected change"),
        valid_result,
    );

    let oversized = vec![valid_change.clone(); MAX_HEALTH_BATCH_RECORDS + 1];
    assert_eq!(
        classify(&snapshot, &operation, &oversized),
        Err(HealthCoverageError::InputLimitExceeded),
    );
    assert_eq!(
        coverage_for(&valid_result, &account_id, &west).status(),
        HealthCoverageStatus::EventsObserved,
    );
    assert_eq!(
        classify(&snapshot, &operation, &[valid_change])
            .expect("valid result after rejected classification"),
        valid_result,
    );
}

use super::{
    HealthCoverage, HealthCoverageError, HealthCoverageStatus, HealthCoverageUnknownReason,
    classify_health_coverage,
};
use crate::ops::health_change::{HealthEventStatus, ScheduledChange, ScheduledChangeInput};
use crate::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome,
    ServiceId,
};
use inventory_fleet_core::Partition;

fn account(value: &str) -> AccountId {
    match AccountId::parse(value) {
        Ok(account) => account,
        Err(_) => kani::assert(false, "bounded account fixture is valid"),
    }
}

fn region(value: &str) -> Region {
    match Region::parse(value) {
        Ok(region) => region,
        Err(_) => kani::assert(false, "bounded region fixture is valid"),
    }
}

fn instant(value: i64) -> EpochMillis {
    match EpochMillis::new(value) {
        Ok(instant) => instant,
        Err(_) => kani::assert(false, "bounded timestamp fixture is valid"),
    }
}

fn operation() -> OperationId {
    match OperationId::parse("DescribeEvents") {
        Ok(operation) => operation,
        Err(_) => kani::assert(false, "bounded operation fixture is valid"),
    }
}

fn snapshot(
    regions: &[&str],
    coverage_outcomes: &[(&str, ScopeOutcome)],
    start: i64,
    end: i64,
) -> SweepSnapshot {
    let account = account("123456789012");
    let service = match ServiceId::parse("health") {
        Ok(service) => service,
        Err(_) => kani::assert(false, "bounded service fixture is valid"),
    };
    let operation = operation();
    let identity = match SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: regions.iter().map(|name| region(name)).collect(),
        services: vec![service.clone()],
        operations: vec![operation.clone()],
        mode: SweepMode::Full,
        started_at: instant(start),
        finished_at: instant(end),
        completion: SweepCompletion::Incomplete,
        sweep_id: match ResourceId::parse("health-coverage-proof") {
            Ok(id) => id,
            Err(_) => kani::assert(false, "bounded sweep identifier fixture is valid"),
        },
    }) {
        Ok(identity) => identity,
        Err(_) => kani::assert(false, "bounded sweep identity fixture is valid"),
    };
    let coverage = coverage_outcomes
        .iter()
        .map(|(name, outcome)| {
            ScopeCoverage::new(
                account.clone(),
                region(name),
                service.clone(),
                operation.clone(),
                *outcome,
            )
        })
        .collect();
    match SweepSnapshot::new(identity, coverage) {
        Ok(snapshot) => snapshot,
        Err(_) => kani::assert(false, "bounded validated coverage fixture is valid"),
    }
}

fn event(
    region: Region,
    targets: Option<Vec<ResourceKey>>,
    start: i64,
    end: Option<i64>,
) -> ScheduledChange {
    match ScheduledChange::new(ScheduledChangeInput {
        event_arn: "arn:aws:health:us-west-2::event/EC2/MAINTENANCE/abc".to_owned(),
        source_id: "health:coverage-proof".to_owned(),
        status: HealthEventStatus::Scheduled,
        affected_resources: targets,
        region,
        start: instant(start),
        end: end.map(instant),
    }) {
        Ok(event) => event,
        Err(_) => kani::assert(false, "bounded scheduled-change fixture is valid"),
    }
}

fn resource_key(account_value: &str, region_value: &str) -> ResourceKey {
    ResourceKey {
        account: account(account_value),
        region: region(region_value),
        kind: match Kind::parse("AWS::Test::Node") {
            Ok(kind) => kind,
            Err(_) => kani::assert(false, "bounded resource kind fixture is valid"),
        },
        id: match ResourceId::parse("node-1") {
            Ok(id) => id,
            Err(_) => kani::assert(false, "bounded resource identifier fixture is valid"),
        },
    }
}

fn classify_with_operation<'a>(
    snapshot: &'a SweepSnapshot,
    operation: &OperationId,
    events: &[ScheduledChange],
) -> Result<Vec<HealthCoverage<'a>>, HealthCoverageError> {
    classify_health_coverage(snapshot, operation, events)
}

fn classify<'a>(
    snapshot: &'a SweepSnapshot,
    events: &[ScheduledChange],
) -> Result<Vec<HealthCoverage<'a>>, HealthCoverageError> {
    classify_with_operation(snapshot, &operation(), events)
}

#[kani::proof]
#[kani::unwind(16)]
fn validated_complete_region_is_clear_without_clearing_unobserved_region() {
    let validated_snapshot = snapshot(
        &["us-west-2", "us-east-1"],
        &[("us-west-2", ScopeOutcome::Complete)],
        1_000,
        2_000,
    );
    let first = match classify(&validated_snapshot, &[]) {
        Ok(result) => result,
        Err(_) => kani::assert(false, "bounded coverage input is accepted"),
    };
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].region, &region("us-east-1"));
    assert_eq!(
        first[0].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved)
    );
    assert_eq!(first[1].region, &region("us-west-2"));
    assert_eq!(first[1].status, HealthCoverageStatus::NoEventsObserved);

    let failed_snapshot = snapshot(
        &["us-west-2", "us-east-1"],
        &[("us-west-2", ScopeOutcome::Failed)],
        1_000,
        2_000,
    );
    let failed_after_success = match classify(&failed_snapshot, &[]) {
        Ok(result) => result,
        Err(_) => kani::assert(false, "bounded failed coverage input is accepted"),
    };
    assert_eq!(
        failed_after_success[1].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed),
    );
    assert_eq!(
        failed_after_success[0].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );
    assert_eq!(first[1].status, HealthCoverageStatus::NoEventsObserved);
    kani::cover!(first[1].status == HealthCoverageStatus::NoEventsObserved);
    kani::cover!(matches!(
        failed_after_success[1].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed)
    ));
}

#[kani::proof]
#[kani::unwind(16)]
fn scheduled_event_adjacency_and_invalid_scope_intervals_are_distinguished() {
    let validated_snapshot = snapshot(
        &["us-west-2", "us-east-1"],
        &[("us-west-2", ScopeOutcome::Complete)],
        1_000,
        2_000,
    );
    let west = region("us-west-2");
    let targets = Some(vec![resource_key("123456789012", "us-west-2")]);
    let boundary_event = event(west.clone(), targets.clone(), 2_000, Some(3_000));
    let observed = match classify(&validated_snapshot, &[boundary_event]) {
        Ok(result) => result,
        Err(_) => kani::assert(false, "bounded boundary event is accepted"),
    };
    assert_eq!(observed[1].status, HealthCoverageStatus::EventsObserved);
    assert_eq!(
        observed[0].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );

    let adjacent_event = event(west, targets, 2_001, Some(3_000));
    let adjacent = match classify(&validated_snapshot, &[adjacent_event]) {
        Ok(result) => result,
        Err(_) => kani::assert(false, "bounded adjacent event is accepted"),
    };
    assert_eq!(adjacent[1].status, HealthCoverageStatus::NoEventsObserved);
    assert_eq!(
        adjacent[0].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );

    let account = account("123456789012");
    let region = region("us-west-2");
    let invalid_scope = super::HealthScope {
        account: &account,
        region: &region,
        start: instant(2_000),
        end: instant(1_000),
        outcome: ScopeOutcome::Complete,
    };
    let invalid = super::decision::classify_scope(&invalid_scope, &[]);
    assert_eq!(
        invalid,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::InvalidInterval),
    );
    kani::cover!(observed[1].status == HealthCoverageStatus::EventsObserved);
    kani::cover!(adjacent[1].status == HealthCoverageStatus::NoEventsObserved);
    kani::cover!(matches!(
        invalid,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::InvalidInterval)
    ));
}

#[kani::proof]
#[kani::unwind(16)]
fn missing_operation_evidence_remains_unobserved() {
    let snapshot = snapshot(
        &["us-west-2"],
        &[("us-west-2", ScopeOutcome::Complete)],
        1_000,
        2_000,
    );
    let unrecorded_operation = match OperationId::parse("ListEvents") {
        Ok(operation) => operation,
        Err(_) => kani::assert(false, "bounded operation fixture is valid"),
    };
    let result = match classify_with_operation(&snapshot, &unrecorded_operation, &[]) {
        Ok(result) => result,
        Err(_) => kani::assert(false, "bounded snapshot input is accepted"),
    };
    assert_eq!(result.len(), 1);
    assert_eq!(
        result[0].status,
        HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    );
    kani::cover!(
        result[0].status == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved)
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn reversed_snapshot_interval_is_rejected_at_the_validated_boundary() {
    let result = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account("123456789012")],
        regions: vec![region("us-west-2")],
        services: vec![match ServiceId::parse("health") {
            Ok(service) => service,
            Err(_) => kani::assert(false, "bounded service fixture is valid"),
        }],
        operations: vec![operation()],
        mode: SweepMode::Full,
        started_at: instant(2_000),
        finished_at: instant(1_000),
        completion: SweepCompletion::Incomplete,
        sweep_id: match ResourceId::parse("health-coverage-invalid-interval") {
            Ok(id) => id,
            Err(_) => kani::assert(false, "bounded sweep identifier fixture is valid"),
        },
    });
    assert!(result.is_err());
    kani::cover!(result.is_err());
}

#[kani::proof]
#[kani::unwind(16)]
fn every_non_complete_snapshot_scope_remains_unknown() {
    let selector: u8 = kani::any();
    let outcome = match selector {
        0 => ScopeOutcome::Partial,
        1 => ScopeOutcome::Inaccessible,
        2 => ScopeOutcome::Unsupported,
        3 => ScopeOutcome::Failed,
        _ => ScopeOutcome::Unobserved,
    };
    let snapshot = snapshot(&["us-west-2"], &[("us-west-2", outcome)], 1_000, 2_000);
    let result = match classify(&snapshot, &[]) {
        Ok(result) => result,
        Err(_) => kani::assert(false, "bounded snapshot coverage is accepted"),
    };
    assert_eq!(result.len(), 1);
    assert_eq!(
        result[0].status,
        HealthCoverageStatus::Unknown(match outcome {
            ScopeOutcome::Partial => HealthCoverageUnknownReason::Partial,
            ScopeOutcome::Inaccessible => HealthCoverageUnknownReason::Inaccessible,
            ScopeOutcome::Unsupported => HealthCoverageUnknownReason::Unsupported,
            ScopeOutcome::Failed => HealthCoverageUnknownReason::Failed,
            ScopeOutcome::Unobserved => HealthCoverageUnknownReason::Unobserved,
            ScopeOutcome::Complete => kani::assert(false, "selected outcome is incomplete"),
        })
    );
    kani::cover!(selector == 0);
    kani::cover!(selector == 1);
    kani::cover!(selector == 2);
    kani::cover!(selector == 3);
    kani::cover!(selector > 3);
    kani::cover!(matches!(result[0].status, HealthCoverageStatus::Unknown(_)));
}

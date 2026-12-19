use super::{
    RdsDeployment, RdsDeploymentError, RdsExposureStatus, RdsExposureUnknownReason,
    assess_rds_exposure,
};
use crate::ops::calendar::{CalendarDate, LifecycleInputError, MilestoneKind};
use crate::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, RdsMilestone, parse_rds_milestone,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use time::Month;

fn date(year: i32, month: Month, day: u8) -> CalendarDate {
    match CalendarDate::from_calendar_date(year, month, day) {
        Ok(date) => date,
        Err(_) => kani::assert(false, "bounded RDS date fixture is valid"),
    }
}

fn resource(kind: &str, id: &str) -> ResourceKey {
    ResourceKey {
        account: match AccountId::parse("123456789012") {
            Ok(account) => account,
            Err(_) => kani::assert(false, "bounded account fixture is valid"),
        },
        region: match Region::parse("us-west-2") {
            Ok(region) => region,
            Err(_) => kani::assert(false, "bounded region fixture is valid"),
        },
        kind: match Kind::parse(kind) {
            Ok(kind) => kind,
            Err(_) => kani::assert(false, "bounded resource kind fixture is valid"),
        },
        id: match ResourceId::parse(id) {
            Ok(id) => id,
            Err(_) => kani::assert(false, "bounded resource identifier fixture is valid"),
        },
    }
}

fn engine(value: &str) -> EngineId {
    match EngineId::parse(value) {
        Ok(engine) => engine,
        Err(_) => kani::assert(false, "bounded RDS engine fixture is valid"),
    }
}

fn version(engine: &str, value: &str) -> EngineVersion {
    match EngineVersion::parse(engine, value) {
        Ok(version) => version,
        Err(_) => kani::assert(false, "bounded RDS engine version fixture is valid"),
    }
}

fn deployment<'a>(
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    version: &'a EngineVersion,
) -> RdsDeployment<'a> {
    match RdsDeployment::new(resource, engine, version) {
        Ok(deployment) => deployment,
        Err(_) => kani::assert(false, "bounded RDS deployment fixture is supported"),
    }
}

fn milestone(
    engine: &str,
    version: &str,
    kind: MilestoneKind,
    date: &str,
    source_id: &str,
) -> RdsMilestone {
    match parse_rds_milestone(&RdsCalendarRow {
        engine,
        version,
        kind,
        date,
        source_id,
    }) {
        Ok(milestone) => milestone,
        Err(_) => kani::assert(false, "bounded RDS lifecycle fixture is valid"),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn public_assessment_retains_matching_instance_and_cluster_dates() {
    let instance = resource("AWS::RDS::DBInstance", "orders-db");
    let cluster = resource("AWS::RDS::DBCluster", "orders-cluster");
    let postgres = engine("postgres");
    let version_17 = version("postgres", "17");
    let deployments = [
        deployment(&instance, &postgres, &version_17),
        deployment(&cluster, &postgres, &version_17),
    ];
    let calendar = [milestone(
        "postgres",
        "17",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aws/rds/postgres-17/standard-end",
    )];

    let report = assess_rds_exposure(
        &deployments,
        &calendar,
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(report.status, RdsExposureStatus::Complete);
    assert_eq!(report.exposures.len(), 2);
    assert!(report.unknowns.is_empty());
    assert!(!report.absence_asserted);
    for (exposure, expected_resource) in report.exposures.iter().zip([&instance, &cluster]) {
        assert_eq!(exposure.resource, expected_resource);
        assert_eq!(exposure.engine.as_str(), "postgres");
        assert_eq!(exposure.version.as_str(), "17");
        assert_eq!(exposure.milestone_kind, MilestoneKind::StandardSupportEnd);
        assert_eq!(exposure.milestone_date, date(2031, Month::April, 5));
        assert_eq!(
            exposure.milestone_source_id,
            "aws/rds/postgres-17/standard-end"
        );
    }
    kani::cover!(
        report.exposures.len() == 2,
        "instance and cluster dates are published"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn public_assessment_rejects_missing_calendar_without_stale_results() {
    let instance = resource("AWS::RDS::DBInstance", "payments-db");
    let postgres = engine("postgres");
    let version_17 = version("postgres", "17");
    let deployment = deployment(&instance, &postgres, &version_17);
    let matching_calendar = [milestone(
        "postgres",
        "17",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aws/rds/postgres-17/standard-end",
    )];
    let accepted = assess_rds_exposure(
        &[deployment],
        &matching_calendar,
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(accepted.status, RdsExposureStatus::Complete);
    assert_eq!(accepted.exposures.len(), 1);
    assert_eq!(accepted.exposures[0].resource, &instance);

    let unmatched = resource("AWS::RDS::DBInstance", "unmatched-db");
    let version_16 = version("postgres", "16");
    let mixed = assess_rds_exposure(
        &[deployment, deployment(&unmatched, &postgres, &version_16)],
        &matching_calendar,
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(mixed.status, RdsExposureStatus::Unknown);
    assert_eq!(mixed.exposures.len(), 1);
    assert_eq!(mixed.exposures[0].resource, &instance);
    assert_eq!(
        mixed.exposures[0].milestone_date,
        date(2031, Month::April, 5)
    );
    assert_eq!(
        mixed.exposures[0].milestone_source_id,
        "aws/rds/postgres-17/standard-end"
    );
    assert_eq!(mixed.unknowns.len(), 1);
    assert_eq!(mixed.unknowns[0].resource, &unmatched);
    assert_eq!(
        mixed.unknowns[0].reason,
        RdsExposureUnknownReason::NoMatchingLifecycle
    );
    assert!(!mixed.absence_asserted);

    let rejected = assess_rds_exposure(
        &[deployment],
        &[],
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(rejected.status, RdsExposureStatus::Unknown);
    assert!(rejected.exposures.is_empty());
    assert_eq!(rejected.unknowns.len(), 1);
    assert_eq!(rejected.unknowns[0].resource, &instance);
    assert_eq!(rejected.unknowns[0].engine.as_str(), "postgres");
    assert_eq!(rejected.unknowns[0].version.as_str(), "17");
    assert_eq!(
        rejected.unknowns[0].reason,
        RdsExposureUnknownReason::NoMatchingLifecycle
    );
    assert!(!rejected.absence_asserted);

    let accepted_again = assess_rds_exposure(
        &[deployment],
        &matching_calendar,
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(accepted_again, accepted);
    kani::cover!(
        rejected.status == RdsExposureStatus::Unknown,
        "missing lifecycle follows a valid result"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn public_assessment_keeps_incomplete_coverage_and_adjacent_date_boundaries() {
    let before = resource("AWS::RDS::DBInstance", "before-window-db");
    let boundary = resource("AWS::RDS::DBCluster", "boundary-db");
    let after = resource("AWS::RDS::DBInstance", "after-window-db");
    let postgres = engine("postgres");
    let version_16 = version("postgres", "16");
    let version_17 = version("postgres", "17");
    let version_18 = version("postgres", "18");
    let deployments = [
        deployment(&before, &postgres, &version_16),
        deployment(&boundary, &postgres, &version_17),
        deployment(&after, &postgres, &version_18),
    ];
    let calendar = [
        milestone(
            "postgres",
            "16",
            MilestoneKind::StandardSupportEnd,
            "2030-12-31",
            "calendar/before-window",
        ),
        milestone(
            "postgres",
            "17",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "calendar/horizon-end",
        ),
        milestone(
            "postgres",
            "18",
            MilestoneKind::StandardSupportEnd,
            "2031-04-06",
            "calendar/after-horizon",
        ),
    ];
    let coverage_selector: u8 = kani::any();
    let coverage = match coverage_selector {
        0 => ScopeOutcome::Complete,
        1 => ScopeOutcome::Partial,
        2 => ScopeOutcome::Inaccessible,
        3 => ScopeOutcome::Unsupported,
        4 => ScopeOutcome::Failed,
        _ => ScopeOutcome::Unobserved,
    };

    let report = assess_rds_exposure(
        &deployments,
        &calendar,
        date(2031, Month::January, 1),
        94,
        coverage,
    );
    assert_eq!(report.coverage, coverage);
    assert_eq!(report.exposures.len(), 1);
    assert_eq!(report.exposures[0].resource, &boundary);
    assert_eq!(
        report.exposures[0].milestone_date,
        date(2031, Month::April, 5)
    );
    assert_eq!(
        report.exposures[0].milestone_source_id,
        "calendar/horizon-end"
    );
    assert!(report.unknowns.is_empty());
    assert!(!report.absence_asserted);
    if coverage == ScopeOutcome::Complete {
        assert_eq!(report.status, RdsExposureStatus::Complete);
    } else {
        assert_eq!(report.status, RdsExposureStatus::Incomplete);
    }
    kani::cover!(coverage_selector == 0, "complete coverage is reachable");
    kani::cover!(
        coverage_selector == 1 && !report.absence_asserted,
        "partial coverage cannot assert fleet-wide absence"
    );
    kani::cover!(
        coverage_selector == 2 && !report.absence_asserted,
        "inaccessible coverage cannot assert fleet-wide absence"
    );
    kani::cover!(
        coverage_selector == 3 && !report.absence_asserted,
        "unsupported coverage cannot assert fleet-wide absence"
    );
    kani::cover!(
        coverage_selector == 4 && !report.absence_asserted,
        "failed coverage cannot assert fleet-wide absence"
    );
    kani::cover!(
        coverage_selector == 5 && !report.absence_asserted,
        "unobserved coverage is reachable"
    );
    kani::cover!(
        coverage_selector == u8::MAX && !report.absence_asserted,
        "invalid selector maps to unobserved coverage"
    );

    let empty_report = assess_rds_exposure(&[], &[], date(2031, Month::January, 1), 94, coverage);
    assert!(empty_report.exposures.is_empty());
    if coverage == ScopeOutcome::Complete {
        assert_eq!(empty_report.status, RdsExposureStatus::Complete);
        assert!(empty_report.absence_asserted);
    } else {
        assert_eq!(empty_report.status, RdsExposureStatus::Incomplete);
        assert!(!empty_report.absence_asserted);
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn public_assessment_marks_duplicate_and_reversed_milestones_unknown() {
    let instance = resource("AWS::RDS::DBInstance", "ambiguous-db");
    let cluster = resource("AWS::RDS::DBCluster", "reversed-window-db");
    let postgres = engine("postgres");
    let version_17 = version("postgres", "17");
    let deployments = [
        deployment(&instance, &postgres, &version_17),
        deployment(&cluster, &postgres, &version_17),
    ];
    let duplicate_calendar = [
        milestone(
            "postgres",
            "17",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "calendar/standard-one",
        ),
        milestone(
            "postgres",
            "17",
            MilestoneKind::StandardSupportEnd,
            "2031-04-06",
            "calendar/standard-two",
        ),
    ];
    let duplicate_report = assess_rds_exposure(
        &deployments[..1],
        &duplicate_calendar,
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(duplicate_report.status, RdsExposureStatus::Unknown);
    assert!(duplicate_report.exposures.is_empty());
    assert_eq!(duplicate_report.unknowns.len(), 1);
    assert_eq!(
        duplicate_report.unknowns[0].reason,
        RdsExposureUnknownReason::AmbiguousMilestone
    );
    assert!(!duplicate_report.absence_asserted);

    let reversed_calendar = [
        milestone(
            "postgres",
            "17",
            MilestoneKind::StandardSupportEnd,
            "2031-04-06",
            "calendar/standard-end",
        ),
        milestone(
            "postgres",
            "17",
            MilestoneKind::ExtendedSupportEnd,
            "2031-04-05",
            "calendar/extended-end",
        ),
    ];
    let reversed_report = assess_rds_exposure(
        &deployments[1..],
        &reversed_calendar,
        date(2031, Month::January, 1),
        94,
        ScopeOutcome::Complete,
    );
    assert_eq!(reversed_report.status, RdsExposureStatus::Unknown);
    assert!(reversed_report.exposures.is_empty());
    assert_eq!(reversed_report.unknowns.len(), 1);
    assert_eq!(
        reversed_report.unknowns[0].reason,
        RdsExposureUnknownReason::InvalidSupportWindow
    );
    assert!(!reversed_report.absence_asserted);
}

#[kani::proof]
fn public_boundary_rejects_invalid_and_unsupported_values() {
    let ec2 = resource("AWS::EC2::Instance", "not-rds");
    let postgres = engine("postgres");
    let version_17 = version("postgres", "17");
    assert_eq!(
        RdsDeployment::new(&ec2, &postgres, &version_17),
        Err(RdsDeploymentError::UnsupportedResourceKind)
    );
    assert_eq!(
        EngineId::parse("postgress"),
        Err(LifecycleInputError::InvalidEngineId)
    );
    assert_eq!(
        EngineVersion::parse("postgres", "invalid"),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&RdsCalendarRow {
            engine: "postgres",
            version: "17",
            kind: MilestoneKind::StandardSupportEnd,
            date: "2031-02-29",
            source_id: "invalid/date",
        }),
        Err(LifecycleInputError::InvalidDate)
    );
}

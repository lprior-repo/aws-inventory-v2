use inventory_assessment::ops::calendar::{
    CalendarDate, LifecycleInputError, MilestoneKind, parse_date,
};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuild, CalendarBuildError, CalendarEntry, CalendarSignalKind, CalendarTarget,
    LifecycleSignal, build_calendar_entries,
};
use inventory_assessment::ops::rds_exposure::{
    RdsDeployment, RdsExposureReport, RdsExposureStatus, RdsExposureUnknownReason,
    assess_rds_exposure,
};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, RdsMilestone, parse_rds_milestone,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};

fn date(value: &str) -> CalendarDate {
    parse_date(value).expect("valid TLA+ date fixture")
}

fn resource(kind: &str, id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid TLA+ account fixture"),
        region: Region::parse("us-east-1").expect("valid TLA+ region fixture"),
        kind: Kind::parse(kind).expect("valid TLA+ resource kind fixture"),
        id: ResourceId::parse(id).expect("valid TLA+ resource id fixture"),
    }
}

fn milestone(
    engine: &str,
    version: &str,
    kind: MilestoneKind,
    date: &str,
    source_id: &str,
) -> Result<RdsMilestone, LifecycleInputError> {
    parse_rds_milestone(&RdsCalendarRow {
        engine,
        version,
        kind,
        date,
        source_id,
    })
}

fn entry_matches_milestone(entry: &CalendarEntry<'_>, milestone: &RdsMilestone) -> bool {
    entry.date == milestone.date()
        && entry.source_id == milestone.source_id()
        && entry.kind == CalendarSignalKind::RdsLifecycle(milestone.kind())
        && matches!(
            &entry.target,
            CalendarTarget::RdsEngine { engine, version }
                if *engine == milestone.engine() && *version == milestone.version()
        )
}

fn assess_through_calendar_consumer<'resource, 'calendar>(
    deployments: &'resource [RdsDeployment<'resource>],
    calendar: &'calendar [RdsMilestone],
    signals: &'calendar [LifecycleSignal<'calendar>],
    as_of: CalendarDate,
    horizon_days: u16,
    coverage: ScopeOutcome,
) -> Result<
    (
        CalendarBuild<'calendar>,
        RdsExposureReport<'resource, 'calendar>,
    ),
    CalendarBuildError,
> {
    let published = build_calendar_entries(&[], signals, &[], &[])?;
    let publication_matches_input = published.dated().len() == calendar.len()
        && published.dated().iter().all(|entry| {
            calendar
                .iter()
                .filter(|milestone| entry_matches_milestone(entry, milestone))
                .count()
                == 1
        })
        && calendar.iter().all(|milestone| {
            published
                .dated()
                .iter()
                .filter(|entry| entry_matches_milestone(entry, milestone))
                .count()
                == 1
        });
    let assessed_calendar = if publication_matches_input {
        calendar
    } else {
        &[]
    };
    let report = assess_rds_exposure(
        deployments,
        assessed_calendar,
        as_of,
        horizon_days,
        coverage,
    );
    Ok((published, report))
}

fn assert_published_calendar(published: &CalendarBuild<'_>, milestones: &[RdsMilestone]) {
    assert_eq!(published.dated().len(), milestones.len());
    assert!(published.undated().is_empty());
    assert!(published.rejected().is_empty());
    for milestone in milestones {
        assert_eq!(
            published
                .dated()
                .iter()
                .filter(|entry| entry_matches_milestone(entry, milestone))
                .count(),
            1
        );
    }
    assert!(published.dated().iter().all(|entry| {
        milestones
            .iter()
            .filter(|milestone| entry_matches_milestone(entry, milestone))
            .count()
            == 1
    }));
}

fn assert_exposures(
    report: &RdsExposureReport<'_, '_>,
    expected: &[(&ResourceKey, &str, &str, MilestoneKind, CalendarDate, &str)],
) {
    assert_eq!(report.exposures.len(), expected.len());
    for (actual, (resource, engine, version, kind, date, source_id)) in
        report.exposures.iter().zip(expected)
    {
        assert_eq!(actual.resource, *resource);
        assert_eq!(actual.engine.as_str(), *engine);
        assert_eq!(actual.version.as_str(), *version);
        assert_eq!(actual.milestone_kind, *kind);
        assert_eq!(actual.milestone_date, *date);
        assert_eq!(actual.milestone_source_id, *source_id);
    }
}

#[test]
fn happy_input_matches_tla_exposures_and_published_calendar()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = resource("AWS::RDS::DBInstance", "db-instance-prod");
    let cluster = resource("AWS::RDS::DBCluster", "db-cluster-prod");
    let postgres = EngineId::parse("postgres")?;
    let postgres_version = EngineVersion::parse("postgres", "17.2")?;
    let aurora_postgres = EngineId::parse("aurora-postgresql")?;
    let aurora_version = EngineVersion::parse("aurora-postgresql", "16.4")?;
    let deployments = [
        RdsDeployment::new(&instance, &postgres, &postgres_version)
            .expect("RDS DB instance is supported"),
        RdsDeployment::new(&cluster, &aurora_postgres, &aurora_version)
            .expect("RDS DB cluster is supported"),
    ];
    let calendar = [
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::StandardSupportEnd,
            "2026-12-17",
            "rds:postgres:17.2:standard",
        )?,
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::ExtendedSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2:extended",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::StandardSupportEnd,
            "2026-12-16",
            "rds:aurora-postgresql:16.4:standard",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::ExtendedSupportEnd,
            "2027-12-17",
            "rds:aurora-postgresql:16.4:extended",
        )?,
        milestone(
            "postgres",
            "17.2.0",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2.0:standard",
        )?,
        milestone(
            "aurora-postgresql",
            "16.5",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:aurora-postgresql:16.5:standard",
        )?,
    ];
    let signals = [
        LifecycleSignal::Rds(&calendar[0]),
        LifecycleSignal::Rds(&calendar[1]),
        LifecycleSignal::Rds(&calendar[2]),
        LifecycleSignal::Rds(&calendar[3]),
        LifecycleSignal::Rds(&calendar[4]),
        LifecycleSignal::Rds(&calendar[5]),
    ];
    let (published, report) = assess_through_calendar_consumer(
        &deployments,
        &calendar,
        &signals,
        date("2026-12-17"),
        365,
        ScopeOutcome::Complete,
    )?;

    assert_published_calendar(&published, &calendar);
    assert_eq!(report.status, RdsExposureStatus::Complete);
    assert_eq!(report.coverage, ScopeOutcome::Complete);
    assert!(report.unknowns.is_empty());
    assert_eq!(report.issue, None);
    assert!(!report.absence_asserted);
    assert_exposures(
        &report,
        &[
            (
                &instance,
                "postgres",
                "17.2",
                MilestoneKind::StandardSupportEnd,
                date("2026-12-17"),
                "rds:postgres:17.2:standard",
            ),
            (
                &instance,
                "postgres",
                "17.2",
                MilestoneKind::ExtendedSupportEnd,
                date("2027-06-30"),
                "rds:postgres:17.2:extended",
            ),
            (
                &cluster,
                "aurora-postgresql",
                "16.4",
                MilestoneKind::ExtendedSupportEnd,
                date("2027-12-17"),
                "rds:aurora-postgresql:16.4:extended",
            ),
        ],
    );
    Ok(())
}

#[test]
fn failure_input_after_success_is_unknown_without_stale_or_partial_exposure()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = resource("AWS::RDS::DBInstance", "db-instance-prod");
    let cluster = resource("AWS::RDS::DBCluster", "db-cluster-prod");
    let postgres = EngineId::parse("postgres")?;
    let postgres_version = EngineVersion::parse("postgres", "17.2")?;
    let aurora_postgres = EngineId::parse("aurora-postgresql")?;
    let aurora_version = EngineVersion::parse("aurora-postgresql", "16.4")?;
    let deployments = [
        RdsDeployment::new(&instance, &postgres, &postgres_version)
            .expect("RDS DB instance is supported"),
        RdsDeployment::new(&cluster, &aurora_postgres, &aurora_version)
            .expect("RDS DB cluster is supported"),
    ];
    let happy_calendar = [
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::StandardSupportEnd,
            "2026-12-17",
            "rds:postgres:17.2:standard",
        )?,
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::ExtendedSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2:extended",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::StandardSupportEnd,
            "2026-12-16",
            "rds:aurora-postgresql:16.4:standard",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::ExtendedSupportEnd,
            "2027-12-17",
            "rds:aurora-postgresql:16.4:extended",
        )?,
        milestone(
            "postgres",
            "17.2.0",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2.0:standard",
        )?,
        milestone(
            "aurora-postgresql",
            "16.5",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:aurora-postgresql:16.5:standard",
        )?,
    ];
    let happy_signals = [
        LifecycleSignal::Rds(&happy_calendar[0]),
        LifecycleSignal::Rds(&happy_calendar[1]),
        LifecycleSignal::Rds(&happy_calendar[2]),
        LifecycleSignal::Rds(&happy_calendar[3]),
        LifecycleSignal::Rds(&happy_calendar[4]),
        LifecycleSignal::Rds(&happy_calendar[5]),
    ];
    let (published_happy, accepted) = assess_through_calendar_consumer(
        &deployments,
        &happy_calendar,
        &happy_signals,
        date("2026-12-17"),
        365,
        ScopeOutcome::Complete,
    )?;
    assert_published_calendar(&published_happy, &happy_calendar);
    assert_eq!(accepted.status, RdsExposureStatus::Complete);
    assert_eq!(accepted.exposures.len(), 3);

    let failure_calendar = [
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::StandardSupportEnd,
            "2027-12-17",
            "rds:aurora-postgresql:16.4:standard-failure",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::ExtendedSupportEnd,
            "2027-06-30",
            "rds:aurora-postgresql:16.4:extended-failure",
        )?,
        milestone(
            "postgres",
            "17.2.0",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2.0:standard",
        )?,
        milestone(
            "aurora-postgresql",
            "16.5",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:aurora-postgresql:16.5:standard",
        )?,
    ];
    let failure_signals = [
        LifecycleSignal::Rds(&failure_calendar[0]),
        LifecycleSignal::Rds(&failure_calendar[1]),
        LifecycleSignal::Rds(&failure_calendar[2]),
        LifecycleSignal::Rds(&failure_calendar[3]),
    ];
    let (published_failure, failure) = assess_through_calendar_consumer(
        &deployments,
        &failure_calendar,
        &failure_signals,
        date("2026-12-17"),
        365,
        ScopeOutcome::Complete,
    )?;

    assert_published_calendar(&published_failure, &failure_calendar);
    assert_eq!(failure.status, RdsExposureStatus::Unknown);
    assert_eq!(failure.coverage, ScopeOutcome::Complete);
    assert!(failure.exposures.is_empty());
    assert_eq!(failure.unknowns.len(), 2);
    assert_eq!(failure.unknowns[0].resource, &instance);
    assert_eq!(failure.unknowns[0].engine.as_str(), "postgres");
    assert_eq!(failure.unknowns[0].version.as_str(), "17.2");
    assert_eq!(
        failure.unknowns[0].reason,
        RdsExposureUnknownReason::NoMatchingLifecycle
    );
    assert_eq!(failure.unknowns[1].resource, &cluster);
    assert_eq!(failure.unknowns[1].engine.as_str(), "aurora-postgresql");
    assert_eq!(failure.unknowns[1].version.as_str(), "16.4");
    assert_eq!(
        failure.unknowns[1].reason,
        RdsExposureUnknownReason::InvalidSupportWindow
    );
    assert_eq!(failure.issue, None);
    assert!(!failure.absence_asserted);

    let (published_recovery, recovered) = assess_through_calendar_consumer(
        &deployments,
        &happy_calendar,
        &happy_signals,
        date("2026-12-17"),
        365,
        ScopeOutcome::Complete,
    )?;
    assert_published_calendar(&published_recovery, &happy_calendar);
    assert_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn edge_input_preserves_partial_coverage_and_excludes_after_horizon_date()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = resource("AWS::RDS::DBInstance", "db-instance-prod");
    let cluster = resource("AWS::RDS::DBCluster", "db-cluster-prod");
    let postgres = EngineId::parse("postgres")?;
    let postgres_version = EngineVersion::parse("postgres", "17.2")?;
    let aurora_postgres = EngineId::parse("aurora-postgresql")?;
    let aurora_version = EngineVersion::parse("aurora-postgresql", "16.4")?;
    let deployments = [
        RdsDeployment::new(&instance, &postgres, &postgres_version)
            .expect("RDS DB instance is supported"),
        RdsDeployment::new(&cluster, &aurora_postgres, &aurora_version)
            .expect("RDS DB cluster is supported"),
    ];
    let calendar = [
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::StandardSupportEnd,
            "2026-12-17",
            "rds:postgres:17.2:standard",
        )?,
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::ExtendedSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2:extended",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:aurora-postgresql:16.4:standard-edge",
        )?,
        milestone(
            "aurora-postgresql",
            "16.4",
            MilestoneKind::ExtendedSupportEnd,
            "2027-12-18",
            "rds:aurora-postgresql:16.4:extended-after-horizon",
        )?,
    ];
    let signals = [
        LifecycleSignal::Rds(&calendar[0]),
        LifecycleSignal::Rds(&calendar[1]),
        LifecycleSignal::Rds(&calendar[2]),
        LifecycleSignal::Rds(&calendar[3]),
    ];
    let (published, report) = assess_through_calendar_consumer(
        &deployments,
        &calendar,
        &signals,
        date("2026-12-17"),
        365,
        ScopeOutcome::Partial,
    )?;

    assert_published_calendar(&published, &calendar);
    assert_eq!(report.status, RdsExposureStatus::Incomplete);
    assert_eq!(report.coverage, ScopeOutcome::Partial);
    assert!(report.unknowns.is_empty());
    assert_eq!(report.issue, None);
    assert!(!report.absence_asserted);
    assert_exposures(
        &report,
        &[
            (
                &instance,
                "postgres",
                "17.2",
                MilestoneKind::StandardSupportEnd,
                date("2026-12-17"),
                "rds:postgres:17.2:standard",
            ),
            (
                &instance,
                "postgres",
                "17.2",
                MilestoneKind::ExtendedSupportEnd,
                date("2027-06-30"),
                "rds:postgres:17.2:extended",
            ),
            (
                &cluster,
                "aurora-postgresql",
                "16.4",
                MilestoneKind::StandardSupportEnd,
                date("2027-06-30"),
                "rds:aurora-postgresql:16.4:standard-edge",
            ),
        ],
    );
    Ok(())
}

use inventory_assessment::ops::calendar::{CalendarDate, LifecycleInputError, MilestoneKind};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuild, CalendarBuildError, CalendarEntry, CalendarSignalKind, CalendarTarget,
    LifecycleSignal, build_calendar_entries,
};
use inventory_assessment::ops::rds_exposure::{
    RdsDeployment, RdsDeploymentError, RdsExposureReport, RdsExposureReportIssue,
    RdsExposureStatus, RdsExposureUnknownReason, assess_rds_exposure,
};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, RdsMilestone, parse_rds_milestone,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use time::Month;

fn date(year: i32, month: Month, day: u8) -> CalendarDate {
    CalendarDate::from_calendar_date(year, month, day).expect("valid fixture date")
}

fn resource(kind: &str, id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid fixture account"),
        region: Region::parse("us-west-2").expect("valid fixture region"),
        kind: Kind::parse(kind).expect("valid fixture resource kind"),
        id: ResourceId::parse(id).expect("valid fixture resource id"),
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

fn milestone_matches(left: &RdsMilestone, right: &RdsMilestone) -> bool {
    left.engine() == right.engine()
        && left.version() == right.version()
        && left.kind() == right.kind()
        && left.date() == right.date()
        && left.source_id() == right.source_id()
}

fn calendar_entry_matches_milestone(entry: &CalendarEntry<'_>, milestone: &RdsMilestone) -> bool {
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
        && calendar.iter().all(|milestone| {
            let input_count = calendar
                .iter()
                .filter(|candidate| milestone_matches(candidate, milestone))
                .count();
            let published_count = published
                .dated()
                .iter()
                .filter(|entry| calendar_entry_matches_milestone(entry, milestone))
                .count();
            input_count == published_count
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

#[test]
fn matching_instance_and_cluster_exposures_preserve_identity_and_replay_exactly()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = resource("AWS::RDS::DBInstance", "orders-db");
    let cluster = resource("AWS::RDS::DBCluster", "orders-cluster");
    let engine = EngineId::parse("postgres")?;
    let version = EngineVersion::parse("postgres", "17.2")?;
    let cluster_engine = EngineId::parse("aurora-postgresql")?;
    let cluster_version = EngineVersion::parse("aurora-postgresql", "16.4")?;
    let deployments = [
        RdsDeployment::new(&instance, &engine, &version)
            .expect("RDS DB instance deployment is supported"),
        RdsDeployment::new(&cluster, &cluster_engine, &cluster_version)
            .expect("RDS DB cluster deployment is supported"),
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
            "postgres",
            "17.2.0",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2.0:standard",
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
    ];

    let signals = [
        LifecycleSignal::Rds(&calendar[0]),
        LifecycleSignal::Rds(&calendar[1]),
        LifecycleSignal::Rds(&calendar[2]),
        LifecycleSignal::Rds(&calendar[3]),
        LifecycleSignal::Rds(&calendar[4]),
    ];
    let (published, report) = assess_through_calendar_consumer(
        &deployments,
        &calendar,
        &signals,
        date(2027, Month::January, 1),
        365,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(report.status, RdsExposureStatus::Complete);
    assert_eq!(report.coverage, ScopeOutcome::Complete);
    assert_eq!(report.exposures.len(), 2);
    assert!(report.unknowns.is_empty());
    assert_eq!(report.issue, None);
    assert!(!report.absence_asserted);
    for (exposure, expected) in report.exposures.iter().zip([
        (
            &instance,
            "postgres",
            "17.2",
            date(2027, Month::June, 30),
            "rds:postgres:17.2:extended",
        ),
        (
            &cluster,
            "aurora-postgresql",
            "16.4",
            date(2027, Month::December, 17),
            "rds:aurora-postgresql:16.4:extended",
        ),
    ]) {
        let (expected_resource, expected_engine, expected_version, expected_date, expected_source) =
            expected;
        assert_eq!(exposure.resource, expected_resource);
        assert_eq!(exposure.engine.as_str(), expected_engine);
        assert_eq!(exposure.version.as_str(), expected_version);
        assert_eq!(exposure.milestone_kind, MilestoneKind::ExtendedSupportEnd);
        assert_eq!(exposure.milestone_date, expected_date);
        assert_eq!(exposure.milestone_source_id, expected_source);
    }

    let (_, replayed) = assess_through_calendar_consumer(
        &deployments,
        &calendar,
        &signals,
        date(2027, Month::January, 1),
        365,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(replayed, report);

    assert_eq!(published.dated().len(), calendar.len());
    assert!(published.undated().is_empty());
    assert!(published.rejected().is_empty());
    for (entry, expected) in published.dated().iter().zip([
        (&calendar[3], date(2026, Month::December, 16)),
        (&calendar[0], date(2026, Month::December, 17)),
        (&calendar[2], date(2027, Month::June, 30)),
        (&calendar[1], date(2027, Month::June, 30)),
        (&calendar[4], date(2027, Month::December, 17)),
    ]) {
        let (milestone, expected_date) = expected;
        assert_eq!(entry.date, expected_date);
        assert_eq!(entry.source_id, milestone.source_id());
        assert_eq!(
            entry.kind,
            CalendarSignalKind::RdsLifecycle(milestone.kind())
        );
        assert_eq!(
            entry.target,
            CalendarTarget::RdsEngine {
                engine: milestone.engine(),
                version: milestone.version(),
            }
        );
    }
    Ok(())
}

#[test]
fn unmatched_calendar_after_success_is_unknown_without_stale_exposure()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = resource("AWS::RDS::DBInstance", "payments-db");
    let engine = EngineId::parse("postgres")?;
    let version = EngineVersion::parse("postgres", "17.2")?;
    let deployments = [RdsDeployment::new(&instance, &engine, &version)
        .expect("RDS DB instance deployment is supported")];
    let matching_calendar = [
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
    ];

    let matching_signals = [
        LifecycleSignal::Rds(&matching_calendar[0]),
        LifecycleSignal::Rds(&matching_calendar[1]),
    ];
    let (matching_publication, accepted) = assess_through_calendar_consumer(
        &deployments,
        &matching_calendar,
        &matching_signals,
        date(2026, Month::December, 17),
        180,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(matching_publication.dated().len(), 2);
    assert_eq!(accepted.status, RdsExposureStatus::Complete);
    assert_eq!(accepted.exposures.len(), 1);
    assert_eq!(accepted.exposures[0].resource, &instance);
    assert_eq!(
        accepted.exposures[0].milestone_date,
        date(2026, Month::December, 17)
    );
    assert_eq!(
        accepted.exposures[0].milestone_source_id,
        "rds:postgres:17.2:standard"
    );

    let standard_only = assess_through_calendar_consumer(
        &deployments,
        &matching_calendar[..1],
        &matching_signals[..1],
        date(2026, Month::December, 17),
        180,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(standard_only.1.status, RdsExposureStatus::Unknown);
    assert!(standard_only.1.exposures.is_empty());
    assert_eq!(standard_only.1.unknowns.len(), 1);
    assert_eq!(
        standard_only.1.unknowns[0].reason,
        RdsExposureUnknownReason::InvalidSupportWindow
    );

    let extended_only = assess_through_calendar_consumer(
        &deployments,
        &matching_calendar[1..],
        &matching_signals[1..],
        date(2026, Month::December, 17),
        180,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(extended_only.1.status, RdsExposureStatus::Unknown);
    assert!(extended_only.1.exposures.is_empty());
    assert_eq!(extended_only.1.unknowns.len(), 1);
    assert_eq!(
        extended_only.1.unknowns[0].reason,
        RdsExposureUnknownReason::InvalidSupportWindow
    );

    let unpublished = assess_through_calendar_consumer(
        &deployments,
        &matching_calendar,
        &[],
        date(2026, Month::December, 17),
        180,
        ScopeOutcome::Complete,
    )?;
    assert!(unpublished.0.dated().is_empty());
    assert_eq!(unpublished.1.status, RdsExposureStatus::Unknown);
    assert!(unpublished.1.exposures.is_empty());
    assert_eq!(unpublished.1.unknowns.len(), 1);
    assert_eq!(unpublished.1.unknowns[0].resource, &instance);
    assert_eq!(
        unpublished.1.unknowns[0].reason,
        RdsExposureUnknownReason::NoMatchingLifecycle
    );

    let unmatched_calendar = [milestone(
        "postgres",
        "17.2.0",
        MilestoneKind::StandardSupportEnd,
        "2027-06-30",
        "rds:postgres:17.2.0:standard",
    )?];
    let unmatched_signals = [LifecycleSignal::Rds(&unmatched_calendar[0])];
    let (unmatched_publication, rejected) = assess_through_calendar_consumer(
        &deployments,
        &unmatched_calendar,
        &unmatched_signals,
        date(2026, Month::December, 17),
        180,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(unmatched_publication.dated().len(), 1);
    assert_eq!(
        unmatched_publication.dated()[0].source_id,
        "rds:postgres:17.2.0:standard"
    );
    assert_eq!(rejected.status, RdsExposureStatus::Unknown);
    assert_eq!(rejected.coverage, ScopeOutcome::Complete);
    assert!(rejected.exposures.is_empty());
    assert_eq!(rejected.unknowns.len(), 1);
    assert_eq!(rejected.unknowns[0].resource, &instance);
    assert_eq!(rejected.unknowns[0].engine.as_str(), "postgres");
    assert_eq!(rejected.unknowns[0].version.as_str(), "17.2");
    assert_eq!(
        rejected.unknowns[0].reason,
        RdsExposureUnknownReason::NoMatchingLifecycle
    );
    assert_eq!(rejected.issue, None);
    assert!(!rejected.absence_asserted);

    let (_, accepted_again) = assess_through_calendar_consumer(
        &deployments,
        &matching_calendar,
        &matching_signals,
        date(2026, Month::December, 17),
        180,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(accepted_again, accepted);
    Ok(())
}

#[test]
fn missing_or_untrusted_lifecycle_evidence_takes_precedence_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let known_resource = resource("AWS::RDS::DBInstance", "known-db");
    let unknown_resource = resource("AWS::RDS::DBCluster", "unknown-db");
    let engine = EngineId::parse("postgres")?;
    let known_version = EngineVersion::parse("postgres", "17.2")?;
    let unknown_engine = EngineId::parse("aurora-postgresql")?;
    let unknown_version = EngineVersion::parse("aurora-postgresql", "16.4")?;
    let deployments = [
        RdsDeployment::new(&known_resource, &engine, &known_version)
            .expect("RDS DB instance deployment is supported"),
        RdsDeployment::new(&unknown_resource, &unknown_engine, &unknown_version)
            .expect("RDS DB cluster deployment is supported"),
    ];
    let observed_calendar = [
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
            "postgres",
            "17.2.0",
            MilestoneKind::StandardSupportEnd,
            "2027-06-30",
            "rds:postgres:17.2.0:standard",
        )?,
    ];
    let missing_calendar = [observed_calendar[0].clone(), observed_calendar[1].clone()];
    let missing_signals = [
        LifecycleSignal::Rds(&missing_calendar[0]),
        LifecycleSignal::Rds(&missing_calendar[1]),
    ];
    let (missing_publication, missing) = assess_through_calendar_consumer(
        &deployments,
        &missing_calendar,
        &missing_signals,
        date(2026, Month::December, 17),
        365,
        ScopeOutcome::Partial,
    )?;
    assert_eq!(missing_publication.dated().len(), 2);
    assert_eq!(missing.status, RdsExposureStatus::Unknown);
    assert_eq!(missing.coverage, ScopeOutcome::Partial);
    assert!(missing.exposures.is_empty());
    assert_eq!(missing.unknowns.len(), 1);
    assert_eq!(missing.unknowns[0].resource, &unknown_resource);
    assert_eq!(missing.unknowns[0].engine.as_str(), "aurora-postgresql");
    assert_eq!(missing.unknowns[0].version.as_str(), "16.4");
    assert_eq!(
        missing.unknowns[0].reason,
        RdsExposureUnknownReason::NoMatchingLifecycle
    );
    assert!(!missing.absence_asserted);

    let observed_signals = [
        LifecycleSignal::Rds(&observed_calendar[0]),
        LifecycleSignal::Rds(&observed_calendar[1]),
        LifecycleSignal::Rds(&observed_calendar[2]),
    ];
    for coverage in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ] {
        let (published, adverse) = assess_through_calendar_consumer(
            &deployments,
            &observed_calendar,
            &observed_signals,
            date(2026, Month::December, 17),
            365,
            coverage,
        )?;
        assert_eq!(published.dated().len(), observed_calendar.len());
        assert_eq!(adverse.status, RdsExposureStatus::Unknown);
        assert_eq!(adverse.coverage, coverage);
        assert!(adverse.exposures.is_empty());
        assert_eq!(adverse.unknowns.len(), 1);
        assert_eq!(adverse.unknowns[0].resource, &unknown_resource);
        assert_eq!(adverse.unknowns[0].engine.as_str(), "aurora-postgresql");
        assert_eq!(adverse.unknowns[0].version.as_str(), "16.4");
        assert_eq!(
            adverse.unknowns[0].reason,
            RdsExposureUnknownReason::NoMatchingLifecycle
        );
        assert_eq!(adverse.issue, None);
        assert!(!adverse.absence_asserted);
    }

    let recovered_calendar = [
        observed_calendar[0].clone(),
        observed_calendar[1].clone(),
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
    ];
    let recovered_signals = recovered_calendar.each_ref().map(LifecycleSignal::Rds);
    let (recovered_publication, recovered) = assess_through_calendar_consumer(
        &deployments,
        &recovered_calendar,
        &recovered_signals,
        date(2026, Month::December, 17),
        365,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(
        recovered_publication.dated().len(),
        recovered_calendar.len()
    );
    assert!(recovered_publication.undated().is_empty());
    assert!(recovered_publication.rejected().is_empty());
    assert_eq!(recovered.status, RdsExposureStatus::Complete);
    assert_eq!(recovered.coverage, ScopeOutcome::Complete);
    assert!(recovered.unknowns.is_empty());
    assert_eq!(recovered.exposures.len(), 3);
    assert_eq!(recovered.exposures[0].resource, &known_resource);
    assert_eq!(
        recovered.exposures[0].milestone_kind,
        MilestoneKind::StandardSupportEnd
    );
    assert_eq!(
        recovered.exposures[0].milestone_date,
        date(2026, Month::December, 17)
    );
    assert_eq!(
        recovered.exposures[0].milestone_source_id,
        "rds:postgres:17.2:standard"
    );
    assert_eq!(recovered.exposures[1].resource, &known_resource);
    assert_eq!(
        recovered.exposures[1].milestone_kind,
        MilestoneKind::ExtendedSupportEnd
    );
    assert_eq!(
        recovered.exposures[1].milestone_date,
        date(2027, Month::June, 30)
    );
    assert_eq!(
        recovered.exposures[1].milestone_source_id,
        "rds:postgres:17.2:extended"
    );
    assert_eq!(recovered.exposures[2].resource, &unknown_resource);
    assert_eq!(
        recovered.exposures[2].milestone_kind,
        MilestoneKind::ExtendedSupportEnd
    );
    assert_eq!(
        recovered.exposures[2].milestone_date,
        date(2027, Month::December, 17)
    );
    assert_eq!(
        recovered.exposures[2].milestone_source_id,
        "rds:aurora-postgresql:16.4:extended"
    );
    assert_eq!(recovered.issue, None);
    assert!(!recovered.absence_asserted);
    Ok(())
}

#[test]
fn horizon_includes_as_of_and_end_dates_but_excludes_the_next_day()
-> Result<(), Box<dyn std::error::Error>> {
    let as_of_resource = resource("AWS::RDS::DBInstance", "as-of-db");
    let end_resource = resource("AWS::RDS::DBInstance", "end-db");
    let extended_as_of_resource = resource("AWS::RDS::DBInstance", "extended-as-of-db");
    let after_resource = resource("AWS::RDS::DBInstance", "after-db");
    let engine = EngineId::parse("postgres")?;
    let as_of_version = EngineVersion::parse("postgres", "17.2")?;
    let end_version = EngineVersion::parse("postgres", "17.2.0")?;
    let extended_as_of_version = EngineVersion::parse("postgres", "18.4-R2")?;
    let after_version = EngineVersion::parse("postgres", "13.23-rds.20260819")?;
    let deployments = [
        RdsDeployment::new(&as_of_resource, &engine, &as_of_version)
            .expect("RDS DB instance deployment is supported"),
        RdsDeployment::new(&end_resource, &engine, &end_version)
            .expect("RDS DB instance deployment is supported"),
        RdsDeployment::new(&extended_as_of_resource, &engine, &extended_as_of_version)
            .expect("RDS DB instance deployment is supported"),
        RdsDeployment::new(&after_resource, &engine, &after_version)
            .expect("RDS DB instance deployment is supported"),
    ];
    let calendar = [
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::StandardSupportEnd,
            "2031-01-01",
            "calendar/as-of",
        )?,
        milestone(
            "postgres",
            "17.2",
            MilestoneKind::ExtendedSupportEnd,
            "2032-01-01",
            "calendar/as-of-extended",
        )?,
        milestone(
            "postgres",
            "17.2.0",
            MilestoneKind::StandardSupportEnd,
            "2030-12-31",
            "calendar/horizon-end-standard",
        )?,
        milestone(
            "postgres",
            "17.2.0",
            MilestoneKind::ExtendedSupportEnd,
            "2031-01-12",
            "calendar/horizon-end",
        )?,
        milestone(
            "postgres",
            "18.4-R2",
            MilestoneKind::StandardSupportEnd,
            "2030-12-31",
            "calendar/extended-as-of-standard",
        )?,
        milestone(
            "postgres",
            "18.4-R2",
            MilestoneKind::ExtendedSupportEnd,
            "2031-01-01",
            "calendar/extended-as-of",
        )?,
        milestone(
            "postgres",
            "13.23-rds.20260819",
            MilestoneKind::StandardSupportEnd,
            "2030-12-31",
            "calendar/after-horizon-standard",
        )?,
        milestone(
            "postgres",
            "13.23-rds.20260819",
            MilestoneKind::ExtendedSupportEnd,
            "2031-01-13",
            "calendar/after-horizon",
        )?,
    ];

    let report = assess_rds_exposure(
        &deployments,
        &calendar,
        date(2031, Month::January, 1),
        11,
        ScopeOutcome::Complete,
    );
    assert_eq!(report.status, RdsExposureStatus::Complete);
    assert_eq!(report.exposures.len(), 3);
    assert_eq!(report.exposures[0].resource, &as_of_resource);
    assert_eq!(
        report.exposures[0].milestone_kind,
        MilestoneKind::StandardSupportEnd
    );
    assert_eq!(
        report.exposures[0].milestone_date,
        date(2031, Month::January, 1)
    );
    assert_eq!(report.exposures[0].milestone_source_id, "calendar/as-of");
    assert_eq!(report.exposures[1].resource, &end_resource);
    assert_eq!(
        report.exposures[1].milestone_kind,
        MilestoneKind::ExtendedSupportEnd
    );
    assert_eq!(
        report.exposures[1].milestone_date,
        date(2031, Month::January, 12)
    );
    assert_eq!(
        report.exposures[1].milestone_source_id,
        "calendar/horizon-end"
    );
    assert_eq!(report.exposures[2].resource, &extended_as_of_resource);
    assert_eq!(
        report.exposures[2].milestone_kind,
        MilestoneKind::ExtendedSupportEnd
    );
    assert_eq!(
        report.exposures[2].milestone_date,
        date(2031, Month::January, 1)
    );
    assert_eq!(
        report.exposures[2].milestone_source_id,
        "calendar/extended-as-of"
    );
    assert!(report.unknowns.is_empty());
    assert!(!report.absence_asserted);
    let replay = assess_rds_exposure(
        &deployments,
        &calendar,
        date(2031, Month::January, 1),
        11,
        ScopeOutcome::Complete,
    );
    assert_eq!(replay, report);
    Ok(())
}

#[test]
fn incomplete_coverage_never_asserts_a_fleet_wide_clear_result()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = resource("AWS::RDS::DBInstance", "partially-observed-db");
    let extended_instance = resource("AWS::RDS::DBCluster", "partially-observed-extended-db");
    let engine = EngineId::parse("postgres")?;
    let version = EngineVersion::parse("postgres", "17.2")?;
    let extended_engine = EngineId::parse("aurora-postgresql")?;
    let extended_version = EngineVersion::parse("aurora-postgresql", "16.4")?;
    let deployments = [
        RdsDeployment::new(&instance, &engine, &version)
            .expect("RDS DB instance deployment is supported"),
        RdsDeployment::new(&extended_instance, &extended_engine, &extended_version)
            .expect("RDS DB cluster deployment is supported"),
    ];
    let in_horizon_calendar = [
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
    ];
    let in_horizon_signals = [
        LifecycleSignal::Rds(&in_horizon_calendar[0]),
        LifecycleSignal::Rds(&in_horizon_calendar[1]),
        LifecycleSignal::Rds(&in_horizon_calendar[2]),
        LifecycleSignal::Rds(&in_horizon_calendar[3]),
    ];

    for coverage in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ] {
        let (published, report) = assess_through_calendar_consumer(
            &deployments,
            &in_horizon_calendar,
            &in_horizon_signals,
            date(2027, Month::January, 1),
            365,
            coverage,
        )?;
        assert_eq!(published.dated().len(), in_horizon_calendar.len());
        assert!(published.undated().is_empty());
        assert!(published.rejected().is_empty());
        assert_eq!(report.status, RdsExposureStatus::Incomplete);
        assert_eq!(report.coverage, coverage);
        assert_eq!(report.exposures.len(), 2);
        assert_eq!(report.exposures[0].resource, &instance);
        assert_eq!(
            report.exposures[0].milestone_kind,
            MilestoneKind::ExtendedSupportEnd
        );
        assert_eq!(
            report.exposures[0].milestone_date,
            date(2027, Month::June, 30)
        );
        assert_eq!(
            report.exposures[0].milestone_source_id,
            "rds:postgres:17.2:extended"
        );
        assert_eq!(report.exposures[1].resource, &extended_instance);
        assert_eq!(
            report.exposures[1].milestone_kind,
            MilestoneKind::ExtendedSupportEnd
        );
        assert_eq!(
            report.exposures[1].milestone_date,
            date(2027, Month::December, 17)
        );
        assert_eq!(
            report.exposures[1].milestone_source_id,
            "rds:aurora-postgresql:16.4:extended"
        );
        assert!(report.unknowns.is_empty());
        assert_eq!(report.issue, None);
        assert!(!report.absence_asserted);
    }

    let outside_horizon_calendar = [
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
    ];
    for coverage in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ] {
        let no_observed_exposure = assess_rds_exposure(
            &deployments,
            &outside_horizon_calendar,
            date(2027, Month::January, 1),
            11,
            coverage,
        );
        assert_eq!(no_observed_exposure.status, RdsExposureStatus::Incomplete);
        assert_eq!(no_observed_exposure.coverage, coverage);
        assert!(no_observed_exposure.exposures.is_empty());
        assert!(no_observed_exposure.unknowns.is_empty());
        assert_eq!(no_observed_exposure.issue, None);
        assert!(!no_observed_exposure.absence_asserted);
    }

    let recovered = assess_through_calendar_consumer(
        &deployments,
        &in_horizon_calendar,
        &in_horizon_signals,
        date(2027, Month::January, 1),
        365,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(recovered.0.dated().len(), in_horizon_calendar.len());
    assert_eq!(recovered.1.status, RdsExposureStatus::Complete);
    assert_eq!(recovered.1.coverage, ScopeOutcome::Complete);
    assert_eq!(recovered.1.exposures.len(), 2);
    assert_eq!(recovered.1.exposures[0].resource, &instance);
    assert_eq!(
        recovered.1.exposures[0].milestone_kind,
        MilestoneKind::ExtendedSupportEnd
    );
    assert_eq!(
        recovered.1.exposures[0].milestone_date,
        date(2027, Month::June, 30)
    );
    assert_eq!(
        recovered.1.exposures[0].milestone_source_id,
        "rds:postgres:17.2:extended"
    );
    assert_eq!(recovered.1.exposures[1].resource, &extended_instance);
    assert_eq!(
        recovered.1.exposures[1].milestone_kind,
        MilestoneKind::ExtendedSupportEnd
    );
    assert_eq!(
        recovered.1.exposures[1].milestone_date,
        date(2027, Month::December, 17)
    );
    assert_eq!(
        recovered.1.exposures[1].milestone_source_id,
        "rds:aurora-postgresql:16.4:extended"
    );
    assert!(recovered.1.unknowns.is_empty());
    assert_eq!(recovered.1.issue, None);
    assert!(!recovered.1.absence_asserted);
    Ok(())
}

#[test]
fn unsupported_resource_kind_is_rejected_before_assessment()
-> Result<(), Box<dyn std::error::Error>> {
    let ec2_instance = resource("AWS::EC2::Instance", "not-an-rds-resource");
    let engine = EngineId::parse("postgres")?;
    let version = EngineVersion::parse("postgres", "17.2")?;
    assert_eq!(
        RdsDeployment::new(&ec2_instance, &engine, &version),
        Err(RdsDeploymentError::UnsupportedResourceKind)
    );
    Ok(())
}

#[test]
fn input_over_limit_does_not_publish_a_partial_result() -> Result<(), Box<dyn std::error::Error>> {
    use inventory_assessment::ops::maintenance_calendar::MAX_CALENDAR_ENTRIES;

    let instance = resource("AWS::RDS::DBInstance", "bounded-input-db");
    let engine = EngineId::parse("postgres")?;
    let version = EngineVersion::parse("postgres", "17.2")?;
    let deployments = [RdsDeployment::new(&instance, &engine, &version)
        .expect("RDS DB instance deployment is supported")];
    let entry = milestone(
        "postgres",
        "17.2",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "calendar/within-limit",
    )?;
    let calendar = vec![entry; MAX_CALENDAR_ENTRIES + 1];
    let [first, ..] = calendar.as_slice() else {
        return Err("oversized calendar must be nonempty".into());
    };

    let report = assess_rds_exposure(
        &deployments,
        &calendar,
        date(2026, Month::December, 17),
        365,
        ScopeOutcome::Complete,
    );
    assert_eq!(report.status, RdsExposureStatus::Unknown);
    assert_eq!(report.coverage, ScopeOutcome::Complete);
    assert!(report.exposures.is_empty());
    assert!(report.unknowns.is_empty());
    assert_eq!(
        report.issue,
        Some(RdsExposureReportIssue::InputLimitExceeded)
    );
    assert!(!report.absence_asserted);

    let oversized_deployments = vec![deployments[0]; MAX_CALENDAR_ENTRIES + 1];
    let next_report = assess_rds_exposure(
        &oversized_deployments,
        std::slice::from_ref(first),
        date(2026, Month::December, 17),
        365,
        ScopeOutcome::Complete,
    );
    assert_eq!(next_report.status, RdsExposureStatus::Unknown);
    assert_eq!(next_report.coverage, ScopeOutcome::Complete);
    assert!(next_report.exposures.is_empty());
    assert!(next_report.unknowns.is_empty());
    assert_eq!(
        next_report.issue,
        Some(RdsExposureReportIssue::InputLimitExceeded)
    );
    assert!(!next_report.absence_asserted);
    Ok(())
}

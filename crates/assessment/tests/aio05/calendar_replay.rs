use super::{
    Date, EngineVersion, Error, LifecycleInputError, MilestoneKind, Month,
    assert_rds_calendar_entry, row, row_with_source,
};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarSignalKind, CalendarTarget, LifecycleSignal, build_calendar_entries,
};
#[path = "calendar_replay/aws_aurora.rs"]
mod aws_aurora;

use inventory_assessment::ops::rds_lifecycle::{RdsCalendarRow, RdsMilestone, parse_rds_milestone};

#[derive(Clone, Debug, PartialEq, Eq)]
struct PublishedRdsEntry {
    date: Date,
    kind: CalendarSignalKind,
    source_id: String,
    engine: String,
    version: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
enum ReplayError {
    #[error(transparent)]
    Input(LifecycleInputError),
    #[error(transparent)]
    Calendar(inventory_assessment::ops::maintenance_calendar::CalendarBuildError),
    #[error("unexpected calendar projection")]
    UnexpectedCalendar,
}

fn calendar_entry(row: &RdsCalendarRow<'_>) -> Result<PublishedRdsEntry, ReplayError> {
    let milestone = parse_rds_milestone(row).map_err(ReplayError::Input)?;
    project_milestone(&milestone)
}

fn project_milestone(milestone: &RdsMilestone) -> Result<PublishedRdsEntry, ReplayError> {
    let lifecycle = [LifecycleSignal::Rds(milestone)];
    let mut entries = project_calendar(&lifecycle)?;
    if entries.len() != 1 {
        return Err(ReplayError::UnexpectedCalendar);
    }
    entries.pop().ok_or(ReplayError::UnexpectedCalendar)
}

fn project_calendar(
    signals: &[LifecycleSignal<'_>],
) -> Result<Vec<PublishedRdsEntry>, ReplayError> {
    let calendar = build_calendar_entries(&[], signals, &[], &[]).map_err(ReplayError::Calendar)?;
    if !calendar.undated().is_empty()
        || !calendar.rejected().is_empty()
        || calendar.dated().is_empty()
    {
        return Err(ReplayError::UnexpectedCalendar);
    }
    calendar
        .dated()
        .iter()
        .map(|entry| {
            let CalendarTarget::RdsEngine { engine, version } = &entry.target else {
                return Err(ReplayError::UnexpectedCalendar);
            };
            Ok(PublishedRdsEntry {
                date: entry.date,
                kind: entry.kind.clone(),
                source_id: entry.source_id.to_owned(),
                engine: engine.as_str().to_owned(),
                version: version.as_str().to_owned(),
            })
        })
        .collect()
}

#[test]
fn oracle_major_and_full_release_remain_distinct_in_calendar() -> Result<(), Box<dyn Error>> {
    let major = parse_rds_milestone(&row_with_source(
        "oracle-ee",
        "19",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:oracle-ee:19:standard",
    ))?;
    let full_release = parse_rds_milestone(&row_with_source(
        "oracle-ee",
        "19.0.0.0",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:oracle-ee:19.0.0.0:extended",
    ))?;
    assert_eq!(major.engine().as_str(), "oracle-ee");
    assert_eq!(major.version().as_str(), "19");
    assert_eq!(EngineVersion::parse("oracle-ee", "21")?.as_str(), "21");
    assert_eq!(
        EngineVersion::parse("oracle-ee", "021"),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(full_release.engine().as_str(), "oracle-ee");
    assert_eq!(full_release.version().as_str(), "19.0.0.0");
    assert_ne!(major.version(), full_release.version());
    assert_ne!(major, full_release);

    let signals = [
        LifecycleSignal::Rds(&major),
        LifecycleSignal::Rds(&full_release),
    ];
    let calendar = build_calendar_entries(&[], &signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 2);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let major_entry = calendar
        .dated()
        .iter()
        .find(|entry| entry.source_id == major.source_id())
        .expect("Oracle major-version calendar entry");
    assert_eq!(
        major_entry.date,
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(
        major_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        major_entry.target,
        CalendarTarget::RdsEngine {
            engine: major.engine(),
            version: major.version(),
        }
    );
    let full_release_entry = calendar
        .dated()
        .iter()
        .find(|entry| entry.source_id == full_release.source_id())
        .expect("Oracle full-release calendar entry");
    assert_eq!(
        full_release_entry.date,
        Date::from_calendar_date(2031, Month::October, 5)?
    );
    assert_eq!(
        full_release_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        full_release_entry.target,
        CalendarTarget::RdsEngine {
            engine: full_release.engine(),
            version: full_release.version(),
        }
    );
    Ok(())
}

#[test]
fn postgres_calendar_projection_preserves_exact_key_kind_and_date() -> Result<(), Box<dyn Error>> {
    let row = row_with_source(
        "postgres",
        "13.23-rds.20260819",
        MilestoneKind::ExtendedSupportEnd,
        "2028-03-31",
        "rds:postgres:13.23-rds.20260819:extended-support-end",
    );
    assert_eq!(
        calendar_entry(&row)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2028, Month::March, 31)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: "rds:postgres:13.23-rds.20260819:extended-support-end".to_owned(),
            engine: "postgres".to_owned(),
            version: "13.23-rds.20260819".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn mysql_and_postgres_revisions_project_exactly_and_recover_with_leap_date_control()
-> Result<(), Box<dyn Error>> {
    let mysql_row = row_with_source(
        "mysql",
        "8.0.46-RDS.20261202",
        MilestoneKind::ExtendedSupportEnd,
        "2027-12-31",
        "rds:mysql:8.0.46-RDS.20261202:extended-support-end",
    );
    let postgres_row = row_with_source(
        "postgres",
        "13.23-rds.20260819",
        MilestoneKind::ExtendedSupportEnd,
        "2028-03-31",
        "rds:postgres:13.23-rds.20260819:extended-support-end",
    );
    let leap_control_row = row_with_source(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2028-02-29",
        "rds:testdb:1.2.3:leap-control",
    );
    let mysql = parse_rds_milestone(&mysql_row)?;
    let postgres = parse_rds_milestone(&postgres_row)?;
    let leap_control = parse_rds_milestone(&leap_control_row)?;
    let signals = [
        LifecycleSignal::Rds(&mysql),
        LifecycleSignal::Rds(&postgres),
        LifecycleSignal::Rds(&leap_control),
    ];

    let calendar = build_calendar_entries(&[], &signals, &[], &[])?;
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    assert_eq!(calendar.dated().len(), 3);
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2027, Month::December, 31)?,
        MilestoneKind::ExtendedSupportEnd,
        mysql_row.source_id,
        mysql_row.engine,
        mysql_row.version,
    );
    assert_rds_calendar_entry(
        &calendar,
        1,
        Date::from_calendar_date(2028, Month::February, 29)?,
        MilestoneKind::StandardSupportEnd,
        leap_control_row.source_id,
        leap_control_row.engine,
        leap_control_row.version,
    );
    assert_rds_calendar_entry(
        &calendar,
        2,
        Date::from_calendar_date(2028, Month::March, 31)?,
        MilestoneKind::ExtendedSupportEnd,
        postgres_row.source_id,
        postgres_row.engine,
        postgres_row.version,
    );

    let repeated = build_calendar_entries(&[], &signals, &[], &[])?;
    assert_eq!(repeated, calendar);

    let malformed = row_with_source(
        "postgres",
        "13.23-rds.20260819.1",
        MilestoneKind::ExtendedSupportEnd,
        "2028-03-31",
        "rds:postgres:13.23-rds.20260819.1:extended-support-end",
    );
    assert_eq!(
        parse_rds_milestone(&malformed),
        Err(LifecycleInputError::InvalidEngineVersion)
    );

    let recovered_mysql = parse_rds_milestone(&mysql_row)?;
    let recovered_postgres = parse_rds_milestone(&postgres_row)?;
    let recovered_leap_control = parse_rds_milestone(&leap_control_row)?;
    let recovered_signals = [
        LifecycleSignal::Rds(&recovered_mysql),
        LifecycleSignal::Rds(&recovered_postgres),
        LifecycleSignal::Rds(&recovered_leap_control),
    ];
    let recovered = build_calendar_entries(&[], &recovered_signals, &[], &[])?;
    assert_eq!(recovered, calendar);
    Ok(())
}

#[test]
fn custom_oracle_cev_rejection_replacement_and_calendar_recovery() -> Result<(), Box<dyn Error>> {
    let accepted = row_with_source(
        "custom-oracle-ee",
        "19.my_cev1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-oracle-ee:19.my_cev1:standard",
    );
    let prior = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::April, 5)?,
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
        source_id: "rds:custom-oracle-ee:19.my_cev1:standard".to_owned(),
        engine: "custom-oracle-ee".to_owned(),
        version: "19.my_cev1".to_owned(),
    };
    assert_eq!(calendar_entry(&accepted)?, prior);

    let terminal_dot = row_with_source(
        "custom-oracle-ee",
        "19.my_cev1.",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-oracle-ee:19.my_cev1.:standard",
    );
    assert_eq!(
        calendar_entry(&terminal_dot),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(calendar_entry(&accepted)?, prior);
    assert_eq!(calendar_entry(&accepted)?, prior);

    let malformed = row_with_source(
        "custom-oracle-ee",
        "19.bad..cev",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-oracle-ee:19.my_cev1:standard",
    );
    assert_eq!(
        calendar_entry(&malformed),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(calendar_entry(&accepted)?, prior);

    let replacement = row_with_source(
        "custom-oracle-ee-cdb",
        "19.cdb_cev1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee-cdb:19.cdb_cev1:extended",
    );
    assert_eq!(
        calendar_entry(&replacement)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::October, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: "rds:custom-oracle-ee-cdb:19.cdb_cev1:extended".to_owned(),
            engine: "custom-oracle-ee-cdb".to_owned(),
            version: "19.cdb_cev1".to_owned(),
        }
    );

    let numeric = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-04.rur-2024-04.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r1:extended",
    );
    assert_eq!(
        calendar_entry(&numeric)?.version,
        "19.0.0.0.ru-2024-04.rur-2024-04.r1"
    );
    Ok(())
}

#[test]
fn custom_sqlserver_cev_calendar_replay_rejects_standard_engine_suffixes()
-> Result<(), Box<dyn Error>> {
    let cev_15 = row_with_source(
        "custom-sqlserver-ee",
        "15.00.4249.2.my_cevtest",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-sqlserver-ee:15.00.4249.2.my_cevtest:standard",
    );
    let expected_15 = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::April, 5)?,
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
        source_id: "rds:custom-sqlserver-ee:15.00.4249.2.my_cevtest:standard".to_owned(),
        engine: "custom-sqlserver-ee".to_owned(),
        version: "15.00.4249.2.my_cevtest".to_owned(),
    };
    assert_eq!(calendar_entry(&cev_15)?, expected_15);
    assert_eq!(calendar_entry(&cev_15)?, expected_15);

    let adjacent_invalid = row_with_source(
        "custom-sqlserver-ee",
        "15.00.4249.2.my_cevtest.",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-sqlserver-ee:15.00.4249.2.my_cevtest.:standard",
    );
    assert_eq!(
        calendar_entry(&adjacent_invalid),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(calendar_entry(&cev_15)?, expected_15);

    let cev_16 = row_with_source(
        "custom-sqlserver-ee",
        "16.00.4215.2.my_cev1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-sqlserver-ee:16.00.4215.2.my_cev1:extended",
    );
    let expected_16 = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::October, 5)?,
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
        source_id: "rds:custom-sqlserver-ee:16.00.4215.2.my_cev1:extended".to_owned(),
        engine: "custom-sqlserver-ee".to_owned(),
        version: "16.00.4215.2.my_cev1".to_owned(),
    };
    assert_eq!(calendar_entry(&cev_16)?, expected_16);
    assert_eq!(calendar_entry(&cev_16)?, expected_16);

    for version in ["15.00.4249.2.my_cevtest", "16.00.4215.2.my_cev1"] {
        let standard_engine = row_with_source(
            "sqlserver-ee",
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "rds:sqlserver-ee:custom-version:standard",
        );
        assert_eq!(
            calendar_entry(&standard_engine),
            Err(ReplayError::Input(
                LifecycleInputError::InvalidEngineVersion
            )),
            "standard SQL Server must reject custom version {version:?}"
        );
    }

    let ordering_custom = row_with_source(
        "custom-sqlserver-ee",
        "16.00.4215.2.my_cev1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:sqlserver-calendar-order:standard",
    );
    let ordering_standard = row_with_source(
        "sqlserver-ee",
        "15.00.4249.2.v1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:sqlserver-calendar-order:standard",
    );
    let custom_milestone = parse_rds_milestone(&ordering_custom)?;
    let standard_milestone = parse_rds_milestone(&ordering_standard)?;
    let expected_order = vec![
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: "rds:sqlserver-calendar-order:standard".to_owned(),
            engine: "custom-sqlserver-ee".to_owned(),
            version: "16.00.4215.2.my_cev1".to_owned(),
        },
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: "rds:sqlserver-calendar-order:standard".to_owned(),
            engine: "sqlserver-ee".to_owned(),
            version: "15.00.4249.2.v1".to_owned(),
        },
    ];
    let forward = [
        LifecycleSignal::Rds(&custom_milestone),
        LifecycleSignal::Rds(&standard_milestone),
    ];
    assert_eq!(project_calendar(&forward)?, expected_order);

    let reverse = [
        LifecycleSignal::Rds(&standard_milestone),
        LifecycleSignal::Rds(&custom_milestone),
    ];
    assert_eq!(project_calendar(&reverse)?, expected_order);
    Ok(())
}

#[test]
fn postgres_three_part_r_releases_remain_distinct_in_calendar() -> Result<(), Box<dyn Error>> {
    let r2 = parse_rds_milestone(&row_with_source(
        "postgres",
        "17.2.4-R2",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:postgres:17.2.4-R2:standard",
    ))?;
    assert_eq!(
        parse_rds_milestone(&row(
            "postgres",
            "17.2.4-R02",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&row(
            "postgres",
            "17.2.4-R3",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        ))?
        .version()
        .as_str(),
        "17.2.4-R3"
    );
    assert_eq!(r2.version().as_str(), "17.2.4-R2");
    let r3 = parse_rds_milestone(&row_with_source(
        "postgres",
        "17.2.4-R3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:postgres:17.2.4-R3:standard",
    ))?;
    assert_eq!(r2.engine().as_str(), "postgres");
    assert_eq!(r2.version().as_str(), "17.2.4-R2");
    assert_eq!(r3.engine().as_str(), "postgres");
    assert_eq!(r3.version().as_str(), "17.2.4-R3");
    assert_ne!(r2.version(), r3.version());

    let signals = [LifecycleSignal::Rds(&r2), LifecycleSignal::Rds(&r3)];
    let calendar = build_calendar_entries(&[], &signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 2);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    for (milestone, version) in [(&r2, "17.2.4-R2"), (&r3, "17.2.4-R3")] {
        let entry = calendar
            .dated()
            .iter()
            .find(|entry| entry.source_id == milestone.source_id())
            .expect("PostgreSQL release calendar entry");
        assert_eq!(entry.date, milestone.date());
        assert_eq!(
            entry.kind,
            CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
        );
        assert_eq!(
            entry.target,
            CalendarTarget::RdsEngine {
                engine: milestone.engine(),
                version: milestone.version(),
            }
        );
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(
            milestone.standard_support_end(),
            Some(Date::from_calendar_date(2031, Month::April, 5)?)
        );
        assert_eq!(milestone.extended_support_end(), None);
    }
    Ok(())
}

#[test]
fn aws_release_keys_reach_calendar_exactly_and_recover_after_malformed_key()
-> Result<(), Box<dyn Error>> {
    let postgres = parse_rds_milestone(&row_with_source(
        "postgres",
        "11.22-RDS.20240208.R2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:postgres:11.22-RDS.20240208.R2:extended-support-end",
    ))?;
    assert_eq!(postgres.engine().as_str(), "postgres");
    assert_eq!(postgres.version().as_str(), "11.22-RDS.20240208.R2");
    assert_eq!(postgres.kind(), MilestoneKind::ExtendedSupportEnd);
    assert_eq!(postgres.date().to_string(), "2031-10-05");

    for version in [
        "11.22-RDS.20240208.R02",
        "11.22-RDS.20260230.R2",
        "11.22-RDS.20240208.R2.extra",
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                "postgres",
                version,
                MilestoneKind::ExtendedSupportEnd,
                "2031-10-05"
            )),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
    }
    assert_eq!(postgres.version().as_str(), "11.22-RDS.20240208.R2");

    let signals = [LifecycleSignal::Rds(&postgres)];
    let calendar = build_calendar_entries(&[], &signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = &calendar.dated()[0];
    assert_eq!(entry.date.to_string(), "2031-10-05");
    assert_eq!(
        entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        entry.target,
        CalendarTarget::RdsEngine {
            engine: postgres.engine(),
            version: postgres.version(),
        }
    );
    Ok(())
}

#[test]
fn postgres_r2_replay_rejects_r02_and_recovers_exactly_to_r3() -> Result<(), Box<dyn Error>> {
    let source_id = "rds:postgres:17.2.4:standard";
    let r2 = row_with_source(
        "postgres",
        "17.2.4-R2",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    let expected_r2 = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::April, 5)?,
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
        source_id: source_id.to_owned(),
        engine: "postgres".to_owned(),
        version: "17.2.4-R2".to_owned(),
    };
    assert_eq!(calendar_entry(&r2)?, expected_r2);
    assert_eq!(calendar_entry(&r2)?, expected_r2);

    let malformed = row_with_source(
        "postgres",
        "17.2.4-R02",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&malformed),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );

    let r3 = row_with_source(
        "postgres",
        "17.2.4-R3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&r3)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: source_id.to_owned(),
            engine: "postgres".to_owned(),
            version: "17.2.4-R3".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn calendar_order_is_stable_for_identical_date_source_and_kind() -> Result<(), Box<dyn Error>> {
    let source_id = "rds:postgres:17.2.4:standard";
    let r2 = parse_rds_milestone(&row_with_source(
        "postgres",
        "17.2.4-R2",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    ))?;
    let r3 = parse_rds_milestone(&row_with_source(
        "postgres",
        "17.2.4-R3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    ))?;
    let expected = vec![
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: source_id.to_owned(),
            engine: "postgres".to_owned(),
            version: "17.2.4-R2".to_owned(),
        },
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: source_id.to_owned(),
            engine: "postgres".to_owned(),
            version: "17.2.4-R3".to_owned(),
        },
    ];
    let forward = [LifecycleSignal::Rds(&r2), LifecycleSignal::Rds(&r3)];
    assert_eq!(project_calendar(&forward)?, expected);

    let reverse = [LifecycleSignal::Rds(&r3), LifecycleSignal::Rds(&r2)];
    assert_eq!(project_calendar(&reverse)?, expected);
    Ok(())
}

#[test]
fn aws_release_rejection_after_success_does_not_block_exact_calendar_recovery()
-> Result<(), Box<dyn Error>> {
    let accepted = parse_rds_milestone(&row_with_source(
        "postgres",
        "11.22-RDS.20240208.R2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:postgres:11.22-RDS.20240208.R2:extended-support-end",
    ))?;
    assert_eq!(accepted.engine().as_str(), "postgres");
    assert_eq!(accepted.version().as_str(), "11.22-RDS.20240208.R2");
    assert_eq!(accepted.kind(), MilestoneKind::ExtendedSupportEnd);
    assert_eq!(accepted.date().to_string(), "2031-10-05");

    for version in [
        "11.22-RDS.20240208.R02",
        "11.22-RDS.20260230.R2",
        "11.22-RDS.20240208.R2.extra",
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                "postgres",
                version,
                MilestoneKind::ExtendedSupportEnd,
                "2031-10-05"
            )),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
    }
    assert_eq!(accepted.version().as_str(), "11.22-RDS.20240208.R2");
    assert_eq!(accepted.date().to_string(), "2031-10-05");

    let recovery = parse_rds_milestone(&row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2026-10.mrp-2026-11.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-11.r1:standard-support-end",
    ))?;
    let signals = [
        LifecycleSignal::Rds(&accepted),
        LifecycleSignal::Rds(&recovery),
    ];
    let calendar = build_calendar_entries(&[], &signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 2);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let accepted_entry = calendar
        .dated()
        .iter()
        .find(|entry| entry.source_id == accepted.source_id())
        .expect("accepted PostgreSQL RDS entry");
    assert_eq!(accepted_entry.date.to_string(), "2031-10-05");
    assert_eq!(
        accepted_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        accepted_entry.target,
        CalendarTarget::RdsEngine {
            engine: accepted.engine(),
            version: accepted.version(),
        }
    );
    let recovery_entry = calendar
        .dated()
        .iter()
        .find(|entry| entry.source_id == recovery.source_id())
        .expect("recovered Oracle RDS entry");
    assert_eq!(recovery_entry.date.to_string(), "2031-04-05");
    assert_eq!(
        recovery_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        recovery_entry.target,
        CalendarTarget::RdsEngine {
            engine: recovery.engine(),
            version: recovery.version(),
        }
    );
    Ok(())
}

#[test]
fn mysql_release_stamp_uses_gregorian_calendar_validation() -> Result<(), Box<dyn Error>> {
    let leap_day = parse_rds_milestone(&row(
        "mysql",
        "8.0.46-RDS.20240229",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(leap_day.engine().as_str(), "mysql");
    assert_eq!(leap_day.version().as_str(), "8.0.46-RDS.20240229");
    assert_eq!(leap_day.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        leap_day.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(
        EngineVersion::parse("mysql", "8.0.46-RDS.20240229")?.as_str(),
        "8.0.46-RDS.20240229"
    );

    for version in ["8.0.46-RDS.20230229", "8.0.46-RDS.20260230"] {
        assert_eq!(
            parse_rds_milestone(&row(
                "mysql",
                version,
                MilestoneKind::ExtendedSupportEnd,
                "2031-10-05"
            )),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
        assert_eq!(
            EngineVersion::parse("mysql", version),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
    }
    Ok(())
}

#[test]
fn aurora_mysql_84_release_rejects_adjacent_malformed_key_then_recovers()
-> Result<(), Box<dyn Error>> {
    let source_id = "rds:aurora-mysql:8.4.mysql_aurora.8.4.7:standard";
    let accepted = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.7",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&accepted)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: source_id.to_owned(),
            engine: "aurora-mysql".to_owned(),
            version: "8.4.mysql_aurora.8.4.7".to_owned(),
        }
    );

    let malformed = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.07",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&malformed),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );

    let recovery_source_id = "rds:aurora-mysql:8.4.mysql_aurora.8.4.8:extended";
    let recovery = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.8",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        recovery_source_id,
    );
    assert_eq!(
        calendar_entry(&recovery)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::October, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: recovery_source_id.to_owned(),
            engine: "aurora-mysql".to_owned(),
            version: "8.4.mysql_aurora.8.4.8".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn oracle_calendar_consumer_replay_rejects_bad_month_and_recovers_to_distinct_key()
-> Result<(), Box<dyn Error>> {
    let accepted = row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2026-10.mrp-2026-11.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-11.r1:standard",
    );
    let expected = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::April, 5)?,
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
        source_id: "rds:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-11.r1:standard".to_owned(),
        engine: "oracle-ee".to_owned(),
        version: "19.0.0.0.ru-2026-10.mrp-2026-11.r1".to_owned(),
    };
    let first = calendar_entry(&accepted).expect("valid Oracle MRP key reaches calendar");
    assert_eq!(first, expected);
    let replay = calendar_entry(&accepted).expect("replayed Oracle MRP key reaches calendar");
    assert_eq!(replay, expected);

    let malformed = row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2026-13.mrp-2026-11.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:oracle-ee:19.0.0.0.ru-2026-13.mrp-2026-11.r1:standard",
    );
    assert_eq!(
        calendar_entry(&malformed),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );

    let recovery = row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2026-10.spb-1.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:oracle-ee:19.0.0.0.ru-2026-10.spb-1.r1:extended",
    );
    let recovered = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::October, 5)?,
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
        source_id: "rds:oracle-ee:19.0.0.0.ru-2026-10.spb-1.r1:extended".to_owned(),
        engine: "oracle-ee".to_owned(),
        version: "19.0.0.0.ru-2026-10.spb-1.r1".to_owned(),
    };
    let recovery_entry =
        calendar_entry(&recovery).expect("distinct Oracle SPB key reaches calendar");
    assert_eq!(recovery_entry, recovered);
    Ok(())
}

#[test]
fn postgres_consumer_replay_preserves_major_then_minor_versions() -> Result<(), Box<dyn Error>> {
    let major = row_with_source(
        "postgres",
        "17",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:postgres:17:standard",
    );
    let first = calendar_entry(&major)?;
    let replay = calendar_entry(&major)?;
    assert_eq!(first, replay);
    assert_eq!(
        first,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: "rds:postgres:17:standard".to_owned(),
            engine: "postgres".to_owned(),
            version: "17".to_owned(),
        }
    );

    let minor = row_with_source(
        "postgres",
        "17.1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:postgres:17.1:extended",
    );
    let updated = calendar_entry(&minor)?;
    assert_eq!(updated.engine, "postgres");
    assert_eq!(updated.version, "17.1");
    assert_eq!(
        updated.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        updated.date,
        Date::from_calendar_date(2031, Month::October, 5)?
    );
    assert_ne!(first.version, updated.version);
    Ok(())
}

#[test]
fn postgres_ambiguous_key_after_publication_rejects_then_reenters_without_stale_result()
-> Result<(), Box<dyn Error>> {
    let source_id = "rds:postgres:17:consumer-replay";
    let published = row_with_source(
        "postgres",
        "17.1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&published)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: source_id.to_owned(),
            engine: "postgres".to_owned(),
            version: "17.1".to_owned(),
        }
    );

    let ambiguous = row_with_source(
        "postgres",
        "17.x",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    let mut history = Vec::new();
    let first = super::expected_rds_entry(
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        source_id,
        "postgres",
        "17.1",
    );
    assert_eq!(
        super::rds_adapter::consume_rds_row(&published, &mut history),
        Ok(())
    );
    assert_eq!(history.as_slice(), std::slice::from_ref(&first));
    assert_eq!(
        super::rds_adapter::consume_rds_row(&ambiguous, &mut history),
        Err(super::rds_adapter::RdsAdapterError::Input(
            LifecycleInputError::AmbiguousEngineVersion,
        ))
    );
    assert_eq!(history.as_slice(), std::slice::from_ref(&first));
    assert_eq!(
        calendar_entry(&ambiguous),
        Err(ReplayError::Input(
            LifecycleInputError::AmbiguousEngineVersion
        ))
    );

    let reentry = row_with_source(
        "postgres",
        "17.2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        source_id,
    );
    assert_eq!(
        super::rds_adapter::consume_rds_row(&reentry, &mut history),
        Ok(())
    );
    assert_eq!(
        history,
        [
            first,
            super::expected_rds_entry(
                Date::from_calendar_date(2031, Month::October, 5)?,
                MilestoneKind::ExtendedSupportEnd,
                source_id,
                "postgres",
                "17.2",
            )
        ]
    );
    assert_eq!(
        calendar_entry(&reentry)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::October, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: source_id.to_owned(),
            engine: "postgres".to_owned(),
            version: "17.2".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn postgres_calendar_replay_enforces_version_byte_limit_and_recovers() -> Result<(), Box<dyn Error>>
{
    let source_id = "rds:postgres:version-limit:replay";
    let at_limit = format!("{}.4-R10", "1".repeat(250));
    assert_eq!(at_limit.len(), 256);
    let accepted = row_with_source(
        "postgres",
        &at_limit,
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    let accepted_entry = calendar_entry(&accepted)?;
    assert_eq!(accepted_entry.engine, "postgres");
    assert_eq!(accepted_entry.version, at_limit);
    assert_eq!(
        accepted_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        accepted_entry.date,
        Date::from_calendar_date(2031, Month::April, 5)?
    );

    let over_limit = format!("{}.4-R100", "1".repeat(250));
    assert_eq!(over_limit.len(), 257);
    let rejected = row_with_source(
        "postgres",
        &over_limit,
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&rejected),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );

    let recovery = row_with_source(
        "postgres",
        "17.3",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        source_id,
    );
    assert_eq!(
        calendar_entry(&recovery)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::October, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: source_id.to_owned(),
            engine: "postgres".to_owned(),
            version: "17.3".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn oracle_rur_release_key_reaches_calendar_consumer() -> Result<(), Box<dyn Error>> {
    let row = row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2024-04.rur-2024-04.r2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r2:extended",
    );
    assert_eq!(
        calendar_entry(&row)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::October, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: "rds:oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r2:extended".to_owned(),
            engine: "oracle-ee".to_owned(),
            version: "19.0.0.0.ru-2024-04.rur-2024-04.r2".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn oracle_same_month_mrp_reaches_calendar_consumer() -> Result<(), Box<dyn Error>> {
    let row = row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2026-10.mrp-2026-10.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-10.r1:standard",
    );
    assert_eq!(
        calendar_entry(&row)?,
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: "rds:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-10.r1:standard".to_owned(),
            engine: "oracle-ee".to_owned(),
            version: "19.0.0.0.ru-2026-10.mrp-2026-10.r1".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn aurora_mysql_21201_bare_and_57_prefixed_keys_reach_calendar() -> Result<(), Box<dyn Error>> {
    for (version, source_id) in [
        ("2.12.0.1", "rds:aurora-mysql:2.12.0.1:standard"),
        (
            "5.7.mysql_aurora.2.12.0.1",
            "rds:aurora-mysql:5.7.mysql_aurora.2.12.0.1:standard",
        ),
    ] {
        let row = row_with_source(
            "aurora-mysql",
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            source_id,
        );
        assert_eq!(
            calendar_entry(&row)?,
            PublishedRdsEntry {
                date: Date::from_calendar_date(2031, Month::April, 5)?,
                kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
                source_id: source_id.to_owned(),
                engine: "aurora-mysql".to_owned(),
                version: version.to_owned(),
            }
        );
    }

    for version in ["8.0.mysql_aurora.2.12.0.1", "8.4.mysql_aurora.2.12.0.1"] {
        let row = row_with_source(
            "aurora-mysql",
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "rds:aurora-mysql:crossed-prefix:standard",
        );
        assert_eq!(
            calendar_entry(&row),
            Err(ReplayError::Input(
                LifecycleInputError::InvalidEngineVersion
            )),
            "crossed AWS Aurora prefix {version:?}"
        );
    }
    Ok(())
}

#[test]
fn mysql_r2_rejects_r02_then_recovers_with_retained_calendar_rows() -> Result<(), Box<dyn Error>> {
    let accepted = row_with_source(
        "mysql",
        "5.7.44-RDS.20240208.R2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:mysql:5.7.44-RDS.20240208.R2:extended",
    );
    let accepted_entry = calendar_entry(&accepted)?;
    assert_eq!(accepted_entry.engine, "mysql");
    assert_eq!(accepted_entry.version, "5.7.44-RDS.20240208.R2");
    assert_eq!(
        accepted_entry.date,
        Date::from_calendar_date(2031, Month::October, 5)?
    );

    let malformed = row_with_source(
        "mysql",
        "5.7.44-RDS.20240208.R02",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:mysql:5.7.44-RDS.20240208.R02:extended",
    );
    assert_eq!(
        calendar_entry(&malformed),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );

    let recovery = row_with_source(
        "oracle-ee",
        "19.0.0.0.ru-2026-10.spb-1.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:oracle-ee:19.0.0.0.ru-2026-10.spb-1.r1:standard",
    );
    let recovery_entry = calendar_entry(&recovery)?;
    assert_eq!(recovery_entry.engine, "oracle-ee");
    assert_eq!(recovery_entry.version, "19.0.0.0.ru-2026-10.spb-1.r1");
    assert_eq!(
        recovery_entry.date,
        Date::from_calendar_date(2031, Month::April, 5)?
    );

    let retained = [
        parse_rds_milestone(&accepted)?,
        parse_rds_milestone(&recovery)?,
    ];
    let expected = vec![
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::April, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            source_id: "rds:oracle-ee:19.0.0.0.ru-2026-10.spb-1.r1:standard".to_owned(),
            engine: "oracle-ee".to_owned(),
            version: "19.0.0.0.ru-2026-10.spb-1.r1".to_owned(),
        },
        PublishedRdsEntry {
            date: Date::from_calendar_date(2031, Month::October, 5)?,
            kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd),
            source_id: "rds:mysql:5.7.44-RDS.20240208.R2:extended".to_owned(),
            engine: "mysql".to_owned(),
            version: "5.7.44-RDS.20240208.R2".to_owned(),
        },
    ];
    let forward = [
        LifecycleSignal::Rds(&retained[0]),
        LifecycleSignal::Rds(&retained[1]),
    ];
    assert_eq!(project_calendar(&forward)?, expected);

    let reverse = [
        LifecycleSignal::Rds(&retained[1]),
        LifecycleSignal::Rds(&retained[0]),
    ];
    assert_eq!(project_calendar(&reverse)?, expected);
    Ok(())
}

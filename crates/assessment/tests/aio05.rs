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
    LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind,
};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuild, CalendarSignalKind, CalendarTarget, LifecycleSignal,
};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, parse_rds_milestone,
};
use std::error::Error;
use time::{Date, Month};

fn row<'a>(
    engine: &'a str,
    version: &'a str,
    kind: MilestoneKind,
    date: &'a str,
) -> RdsCalendarRow<'a> {
    RdsCalendarRow {
        engine,
        version,
        kind,
        date,
        source_id: "rds:testdb:1.2.3:standard",
    }
}

fn row_with_source<'a>(
    engine: &'a str,
    version: &'a str,
    kind: MilestoneKind,
    date: &'a str,
    source_id: &'a str,
) -> RdsCalendarRow<'a> {
    RdsCalendarRow {
        engine,
        version,
        kind,
        date,
        source_id,
    }
}

fn expected_rds_entry(
    date: Date,
    kind: MilestoneKind,
    source_id: &str,
    engine: &str,
    version: &str,
) -> rds_adapter::RdsCalendarEntry {
    rds_adapter::RdsCalendarEntry {
        date,
        kind: CalendarSignalKind::RdsLifecycle(kind),
        source_id: source_id.to_owned(),
        target: rds_adapter::RdsCalendarTarget {
            engine: engine.to_owned(),
            version: version.to_owned(),
        },
    }
}

fn assert_rds_calendar_entry(
    calendar: &CalendarBuild<'_>,
    index: usize,
    date: Date,
    kind: MilestoneKind,
    source_id: &str,
    engine: &str,
    version: &str,
) {
    let Some(entry) = calendar.dated().get(index) else {
        panic!("missing RDS calendar entry at index {index}");
    };
    assert_eq!(entry.date, date);
    assert_eq!(entry.kind, CalendarSignalKind::RdsLifecycle(kind));
    assert_eq!(entry.source_id, source_id);
    let CalendarTarget::RdsEngine {
        engine: actual_engine,
        version: actual_version,
    } = &entry.target
    else {
        panic!("calendar entry is not an RDS engine target");
    };
    assert_eq!(actual_engine.as_str(), engine);
    assert_eq!(actual_version.as_str(), version);
}

fn sqlserver_boundary_entry(
    engine: &str,
    version: &str,
    date: Date,
) -> rds_adapter::RdsCalendarEntry {
    expected_rds_entry(
        date,
        MilestoneKind::StandardSupportEnd,
        "rds:sqlserver:boundary",
        engine,
        version,
    )
}

fn consume_sqlserver_boundary(
    engine: &str,
    version: &str,
) -> (
    Result<(), rds_adapter::RdsAdapterError>,
    Vec<rds_adapter::RdsCalendarEntry>,
) {
    let input = row_with_source(
        engine,
        version,
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:sqlserver:boundary",
    );
    let mut published = Vec::new();
    let result = rds_adapter::consume_rds_row(&input, &mut published);
    (result, published)
}

#[test]
fn source_error_after_success_does_not_change_prior_result() -> Result<(), Box<dyn Error>> {
    let valid = row_with_source(
        "mysql",
        "8.4",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "source-a",
    );
    let prior = parse_rds_milestone(&valid)?;
    let rejected = row_with_source(
        "mysql",
        "8.4",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "",
    );
    assert_eq!(
        parse_rds_milestone(&rejected),
        Err(LifecycleInputError::MissingSourceId)
    );
    assert_eq!(prior.source_id(), "source-a");
    assert_eq!(prior.version().as_str(), "8.4");
    Ok(())
}

#[test]
fn mysql_major_keys_preserve_exact_granularity_and_date() -> Result<(), Box<dyn Error>> {
    let major = parse_rds_milestone(&row(
        "mysql",
        "8.4",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    let patch = parse_rds_milestone(&row(
        "mysql",
        "8.4.0",
        MilestoneKind::StandardSupportEnd,
        "2031-10-05",
    ))?;
    assert_eq!(major.engine().as_str(), "mysql");
    assert_eq!(major.version().as_str(), "8.4");
    assert_eq!(
        major.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(patch.version().as_str(), "8.4.0");
    assert_eq!(
        patch.date(),
        Date::from_calendar_date(2031, Month::October, 5)?
    );
    assert_ne!(major.version(), patch.version());
    assert_ne!(major, patch);
    Ok(())
}

#[test]
fn aurora_mysql_published_major_version_key_is_exact() -> Result<(), Box<dyn Error>> {
    let milestone = parse_rds_milestone(&row(
        "aurora-mysql",
        "5.7.12",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    ))?;
    assert_eq!(milestone.version().as_str(), "5.7.12");
    assert_eq!(
        milestone.date(),
        Date::from_calendar_date(2031, Month::October, 5)?
    );
    Ok(())
}

#[test]
fn aurora_mysql_hotfixes_remain_distinct_across_padded_revision_rejection()
-> Result<(), Box<dyn Error>> {
    let prior = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.7",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:aurora-mysql:8.4.mysql_aurora.8.4.7:standard",
    );
    let published = row_with_source(
        "aurora-mysql",
        "8.4.7.1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:aurora-mysql:8.4.7.1:extended",
    );
    let invalid = row_with_source(
        "aurora-mysql",
        "8.4.7.02",
        MilestoneKind::ExtendedSupportEnd,
        "2032-04-05",
        "rds:aurora-mysql:8.4.7.02:extended",
    );
    let recovery = row_with_source(
        "aurora-mysql",
        "8.4.7.2",
        MilestoneKind::ExtendedSupportEnd,
        "2032-04-05",
        "rds:aurora-mysql:8.4.7.2:extended",
    );
    let prior_milestone = parse_rds_milestone(&prior)?;
    let mut calendar = CalendarBuild::default();
    let prior_signal = [LifecycleSignal::Rds(&prior_milestone)];
    calendar.replace(&[], &prior_signal, &[], &[])?;
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        prior.source_id,
        prior.engine,
        prior.version,
    );
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());

    let published_milestone = parse_rds_milestone(&published)?;
    let published_signals = [
        LifecycleSignal::Rds(&prior_milestone),
        LifecycleSignal::Rds(&published_milestone),
    ];
    calendar.replace(&[], &published_signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 2);
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        prior.source_id,
        prior.engine,
        prior.version,
    );
    assert_rds_calendar_entry(
        &calendar,
        1,
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        published.source_id,
        published.engine,
        published.version,
    );

    assert_eq!(
        parse_rds_milestone(&invalid),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(calendar.dated().len(), 2);
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        prior.source_id,
        prior.engine,
        prior.version,
    );
    assert_rds_calendar_entry(
        &calendar,
        1,
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        published.source_id,
        published.engine,
        published.version,
    );

    let recovery_milestone = parse_rds_milestone(&recovery)?;
    let recovery_signals = [
        LifecycleSignal::Rds(&prior_milestone),
        LifecycleSignal::Rds(&published_milestone),
        LifecycleSignal::Rds(&recovery_milestone),
    ];
    calendar.replace(&[], &recovery_signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 3);
    assert_rds_calendar_entry(
        &calendar,
        2,
        Date::from_calendar_date(2032, Month::April, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        recovery.source_id,
        recovery.engine,
        recovery.version,
    );
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    Ok(())
}

#[test]
fn source_ids_are_required_bounded_and_preserved_exactly() -> Result<(), Box<dyn Error>> {
    let expected = LifecycleInputError::MissingSourceId;
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.2.3",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            ""
        )),
        Err(expected)
    );

    let at_limit = "s".repeat(MAX_SOURCE_ID_BYTES);
    let accepted = parse_rds_milestone(&row_with_source(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        &at_limit,
    ));
    assert_eq!(accepted?.source_id(), at_limit);

    let over_limit = "s".repeat(MAX_SOURCE_ID_BYTES + 1);
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.2.3",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            &over_limit
        )),
        Err(LifecycleInputError::SourceIdTooLong)
    );
    Ok(())
}

#[test]
fn validation_error_precedence_is_stable_before_source_validation() {
    let overlong_invalid_engine = "A".repeat(129);
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            &overlong_invalid_engine,
            "1.x",
            MilestoneKind::Block,
            "2031-02-30",
            ""
        )),
        Err(LifecycleInputError::InvalidEngineId)
    );
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.x",
            MilestoneKind::Block,
            "2031-02-30",
            ""
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "postgress",
            "8.x",
            MilestoneKind::Block,
            "2031-02-30",
            ""
        )),
        Err(LifecycleInputError::InvalidEngineId)
    );
    assert_eq!(
        EngineId::parse("postgress"),
        Err(LifecycleInputError::InvalidEngineId)
    );
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.2.3",
            MilestoneKind::Block,
            "2031-02-30",
            ""
        )),
        Err(LifecycleInputError::InvalidDate)
    );
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.2.3",
            MilestoneKind::Block,
            "2031-04-05",
            ""
        )),
        Err(LifecycleInputError::MissingSourceId)
    );
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.2.3",
            MilestoneKind::StandardSupportEnd,
            "2031-02-30",
            ""
        )),
        Err(LifecycleInputError::InvalidDate)
    );
}

#[test]
fn source_id_byte_limit_counts_utf8_bytes() {
    let source_id = format!("{}é", "s".repeat(MAX_SOURCE_ID_BYTES - 1));
    assert_eq!(source_id.len(), MAX_SOURCE_ID_BYTES + 1);
    assert_eq!(
        parse_rds_milestone(&row_with_source(
            "testdb",
            "1.2.3",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            &source_id
        )),
        Err(LifecycleInputError::SourceIdTooLong)
    );
}

#[test]
fn accepted_entry_preserves_exact_engine_version_kind_and_date() -> Result<(), Box<dyn Error>> {
    let milestone = parse_rds_milestone(&row(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(milestone.engine().as_str(), "testdb");
    assert_eq!(milestone.version().as_str(), "1.2.3");
    assert_eq!(
        milestone.version(),
        &EngineVersion::parse("testdb", "1.2.3")?
    );
    assert_eq!(milestone.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        milestone.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(
        milestone.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(milestone.source_id(), "rds:testdb:1.2.3:standard");
    Ok(())
}

#[test]
fn repeated_parse_is_identical() -> Result<(), Box<dyn Error>> {
    let input = row(
        "postgres",
        "17.2.0",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    );
    assert_eq!(parse_rds_milestone(&input)?, parse_rds_milestone(&input)?);
    Ok(())
}

#[test]
fn ambiguous_version_after_success_is_rejected() -> Result<(), Box<dyn Error>> {
    let good_input = row(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    );
    let good = parse_rds_milestone(&good_input)?;
    assert_eq!(good.version().as_str(), "1.2.3");
    for version in ["1.x", "8.AnY"] {
        assert_eq!(
            parse_rds_milestone(&row(
                "testdb",
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(LifecycleInputError::AmbiguousEngineVersion),
            "version {version:?}"
        );
    }
    assert_eq!(parse_rds_milestone(&good_input)?, good);
    Ok(())
}

#[test]
fn single_milestone_leaves_other_kind_absent() -> Result<(), Box<dyn Error>> {
    let standard = parse_rds_milestone(&row(
        "postgres",
        "17.2.0",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(
        standard.standard_support_end(),
        Some(Date::from_calendar_date(2031, Month::April, 5)?)
    );
    assert_eq!(standard.extended_support_end(), None);

    let extended = parse_rds_milestone(&row(
        "postgres",
        "17.2.0",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    ))?;
    assert_eq!(
        extended.extended_support_end(),
        Some(Date::from_calendar_date(2031, Month::October, 5)?)
    );
    assert_eq!(extended.standard_support_end(), None);
    Ok(())
}

#[test]
fn adjacent_versions_stay_distinct() -> Result<(), Box<dyn Error>> {
    let first = parse_rds_milestone(&row(
        "postgres",
        "17.2.0",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    let second = parse_rds_milestone(&row(
        "postgres",
        "17.2.1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_ne!(first.version(), second.version());
    assert_ne!(first, second);
    assert_eq!(first.engine(), second.engine());
    Ok(())
}

#[test]
fn custom_oracle_displaced_release_tag_rejects_and_recovers_through_the_calendar_adapter()
-> Result<(), Box<dyn Error>> {
    let accepted = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-04.rur-2024-04.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r1:standard",
    );
    let malformed = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-13.rur-2024-04.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-13.rur-2024-04.r1:extended",
    );
    let displaced_versions = [
        "19.0.0.0.bad.ru-2024-04.rur-2024-04.r1",
        "19.0.0.0.bad.rur-2024-04.ru-2024-04.r1",
        "19.0.0.0.bad.mrp-2024-04.ru-2024-04.r1",
        "19.0.0.0.bad.spb-1.ru-2024-04.r1",
    ];
    let recovery = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-05.rur-2024-05.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-05.rur-2024-05.r1:extended",
    );
    let expected_standard = expected_rds_entry(
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        accepted.source_id,
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-04.rur-2024-04.r1",
    );
    let expected_extended = expected_rds_entry(
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        recovery.source_id,
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-05.rur-2024-05.r1",
    );
    let mut published = Vec::new();

    assert_eq!(
        rds_adapter::consume_rds_row(&accepted, &mut published),
        Ok(())
    );
    assert_eq!(published, [expected_standard.clone()]);
    assert_eq!(
        rds_adapter::consume_rds_row(&malformed, &mut published),
        Err(rds_adapter::RdsAdapterError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(published, [expected_standard.clone()]);
    for version in displaced_versions {
        let displaced = row_with_source(
            "custom-oracle-ee",
            version,
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
            "rds:custom-oracle-ee:displaced-release-tag:extended",
        );
        assert_eq!(
            rds_adapter::consume_rds_row(&displaced, &mut published),
            Err(rds_adapter::RdsAdapterError::Input(
                LifecycleInputError::InvalidEngineVersion
            )),
            "displaced Oracle release tag in {version:?}"
        );
        assert_eq!(published, [expected_standard.clone()]);
    }
    assert_eq!(
        rds_adapter::consume_rds_row(&recovery, &mut published),
        Ok(())
    );
    let expected_pair = [expected_standard, expected_extended];
    assert_eq!(published, expected_pair);
    let [next_expected_standard, next_expected_extended] = expected_pair;
    let team_cev = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.team_cev.rc1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.team_cev.rc1:extended",
    );
    let expected_cev = expected_rds_entry(
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        team_cev.source_id,
        team_cev.engine,
        team_cev.version,
    );
    assert_eq!(
        rds_adapter::consume_rds_row(&team_cev, &mut published),
        Ok(())
    );
    assert_eq!(
        published,
        [next_expected_standard, next_expected_extended, expected_cev]
    );
    Ok(())
}

#[test]
fn legacy_aurora_published_key_rejects_uppercase_neighbor_and_public_calendar_recovers()
-> Result<(), Box<dyn Error>> {
    let legacy = row_with_source(
        "aurora",
        "5.6.10a",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:aurora:5.6.10a:standard",
    );
    let invalid = row_with_source(
        "aurora",
        "5.6.10A",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:aurora:5.6.10A:extended",
    );
    let recovery = row_with_source(
        "aurora",
        "5.6.10",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:aurora:5.6.10:extended",
    );
    let legacy_milestone = parse_rds_milestone(&legacy)?;
    let mut calendar = CalendarBuild::default();
    let legacy_signal = [LifecycleSignal::Rds(&legacy_milestone)];
    calendar.replace(&[], &legacy_signal, &[], &[])?;
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        legacy.source_id,
        legacy.engine,
        legacy.version,
    );
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());

    assert_eq!(
        parse_rds_milestone(&invalid),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(calendar.dated().len(), 1);
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        legacy.source_id,
        legacy.engine,
        legacy.version,
    );

    let recovery_milestone = parse_rds_milestone(&recovery)?;
    let recovered_signals = [
        LifecycleSignal::Rds(&legacy_milestone),
        LifecycleSignal::Rds(&recovery_milestone),
    ];
    calendar.replace(&[], &recovered_signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), 2);
    assert_rds_calendar_entry(
        &calendar,
        0,
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        legacy.source_id,
        legacy.engine,
        legacy.version,
    );
    assert_rds_calendar_entry(
        &calendar,
        1,
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        recovery.source_id,
        recovery.engine,
        recovery.version,
    );
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    Ok(())
}

#[test]
fn synthetic_sqlserver_developer_cevs_and_published_v1_recover_through_the_calendar_adapter()
-> Result<(), Box<dyn Error>> {
    let developer_ee = row_with_source(
        "sqlserver-dev-ee",
        "16.00.4215.2.my_cev1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:sqlserver-dev-ee:16.00.4215.2.my_cev1:standard",
    );
    let developer_se = row_with_source(
        "sqlserver-dev-se",
        "17.00.4075.5.cev-dev-se-ss2025-cu8",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:sqlserver-dev-se:17.00.4075.5.cev-dev-se-ss2025-cu8:extended",
    );
    let malformed = row_with_source(
        "sqlserver-dev-se",
        "17.00.4075.5.cev-dev-se-ss2025-cu8.",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:sqlserver-dev-se:17.00.4075.5.cev-dev-se-ss2025-cu8.:extended",
    );
    let recovery = row_with_source(
        "sqlserver-dev-se",
        "17.00.4075.5.v1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:sqlserver-dev-se:17.00.4075.5.v1:standard",
    );
    let expected_ee = expected_rds_entry(
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        developer_ee.source_id,
        "sqlserver-dev-ee",
        "16.00.4215.2.my_cev1",
    );
    let expected_se = expected_rds_entry(
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        developer_se.source_id,
        "sqlserver-dev-se",
        "17.00.4075.5.cev-dev-se-ss2025-cu8",
    );
    let expected_recovery = expected_rds_entry(
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        recovery.source_id,
        "sqlserver-dev-se",
        "17.00.4075.5.v1",
    );
    let mut published = Vec::new();

    assert_eq!(
        rds_adapter::consume_rds_row(&developer_ee, &mut published),
        Ok(())
    );
    assert_eq!(published.as_slice(), std::slice::from_ref(&expected_ee));
    assert_eq!(
        rds_adapter::consume_rds_row(&developer_se, &mut published),
        Ok(())
    );
    let expected = [expected_ee, expected_se, expected_recovery];
    assert_eq!(
        published.as_slice(),
        expected.first_chunk::<2>().ok_or("missing milestones")?
    );
    assert_eq!(
        rds_adapter::consume_rds_row(&malformed, &mut published),
        Err(rds_adapter::RdsAdapterError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(
        published.as_slice(),
        expected.first_chunk::<2>().ok_or("missing milestones")?
    );
    assert_eq!(
        rds_adapter::consume_rds_row(&recovery, &mut published),
        Ok(())
    );
    assert_eq!(published, expected);
    Ok(())
}

#[test]
fn synthetic_sqlserver_cev_boundaries_use_a_50_byte_suffix_and_60_byte_total()
-> Result<(), Box<dyn Error>> {
    let date = Date::from_calendar_date(2031, Month::April, 5)?;
    for engine in ["sqlserver-dev-ee", "sqlserver-dev-se"] {
        let realistic_51_byte_version = format!("17.00.4075.5.{}", "a".repeat(38));
        assert_eq!(realistic_51_byte_version.len(), 51);
        let (result, published) = consume_sqlserver_boundary(engine, &realistic_51_byte_version);
        assert_eq!(result, Ok(()));
        assert_eq!(
            published,
            [sqlserver_boundary_entry(
                engine,
                &realistic_51_byte_version,
                date
            )]
        );

        let at_total_limit = format!("10.00.0.0.{}", "a".repeat(50));
        assert_eq!(at_total_limit.len(), 60);
        let (next_result, next_published) = consume_sqlserver_boundary(engine, &at_total_limit);
        assert_eq!(next_result, Ok(()));
        assert_eq!(
            next_published,
            [sqlserver_boundary_entry(engine, &at_total_limit, date)]
        );

        let over_suffix_limit = format!("1.00.0.0.{}", "a".repeat(51));
        assert_eq!(over_suffix_limit.len(), 60);
        let (fetched_result, published_overflow) =
            consume_sqlserver_boundary(engine, &over_suffix_limit);
        assert_eq!(
            fetched_result,
            Err(rds_adapter::RdsAdapterError::Input(
                LifecycleInputError::InvalidEngineVersion
            ))
        );
        assert!(published_overflow.is_empty());

        let over_total_limit = format!("100.00.0.0.{}", "a".repeat(50));
        assert_eq!(over_total_limit.len(), 61);
        let (pending_result, publish_cursor) =
            consume_sqlserver_boundary(engine, &over_total_limit);
        assert_eq!(
            pending_result,
            Err(rds_adapter::RdsAdapterError::Input(
                LifecycleInputError::InvalidEngineVersion
            ))
        );
        assert!(publish_cursor.is_empty());
    }

    let custom_limit = format!("17.00.4075.5.{}", "a".repeat(37));
    let (result, published) = consume_sqlserver_boundary("custom-sqlserver-ee", &custom_limit);
    assert_eq!(result, Ok(()));
    assert_eq!(
        published,
        [sqlserver_boundary_entry(
            "custom-sqlserver-ee",
            &custom_limit,
            date
        )]
    );
    for engine in [
        "sqlserver",
        "sqlserver-ee",
        "sqlserver-se",
        "custom-sqlserver-ee",
    ] {
        let custom_version = format!("17.00.4075.5.{}", "a".repeat(38));
        let (next_result, next_published) = consume_sqlserver_boundary(engine, &custom_version);
        assert_eq!(
            next_result,
            Err(rds_adapter::RdsAdapterError::Input(
                LifecycleInputError::InvalidEngineVersion
            ))
        );
        assert!(next_published.is_empty());
    }
    Ok(())
}

#[test]
fn sqlserver_numeric_v_tags_are_independent_of_the_cev_suffix_limit() -> Result<(), Box<dyn Error>>
{
    let date = Date::from_calendar_date(2031, Month::April, 5)?;
    for engine in [
        "sqlserver",
        "sqlserver-ee",
        "sqlserver-se",
        "sqlserver-dev-ee",
        "sqlserver-dev-se",
    ] {
        let at_total_limit = format!("16.00.4215.2.v{}", "1".repeat(46));
        assert_eq!(at_total_limit.len(), 60);
        let (result, published) = consume_sqlserver_boundary(engine, &at_total_limit);
        assert_eq!(result, Ok(()));
        assert_eq!(
            published,
            [sqlserver_boundary_entry(engine, &at_total_limit, date)]
        );

        for len in [61, 256] {
            let tag = format!("16.00.4215.2.v{}", "1".repeat(len - 14));
            assert_eq!(tag.len(), len);
            let (next_result, next_published) = consume_sqlserver_boundary(engine, &tag);
            assert_eq!(next_result, Ok(()));
            assert_eq!(
                next_published,
                [sqlserver_boundary_entry(engine, &tag, date)]
            );
        }
        let over_total_limit = format!("16.00.4215.2.v{}", "1".repeat(243));
        assert_eq!(over_total_limit.len(), 257);
        let (next_result, next_published) = consume_sqlserver_boundary(engine, &over_total_limit);
        assert_eq!(
            next_result,
            Err(rds_adapter::RdsAdapterError::Input(
                LifecycleInputError::InvalidEngineVersion
            ))
        );
        assert!(next_published.is_empty());
    }
    Ok(())
}

#[test]
fn engine_specific_version_grammar_preserves_exact_versions() -> Result<(), Box<dyn Error>> {
    for (engine, version) in [
        ("mysql", "8.0"),
        ("mysql", "8.4"),
        ("postgres", "17.2"),
        ("aurora-postgresql", "15.4.0"),
        ("mysql", "8.0.35"),
        ("postgres", "17.2"),
        ("postgres", "13.23-rds.20260819"),
        ("aurora-postgresql", "15.4.0"),
        ("aurora-postgresql", "13"),
        ("aurora-postgresql", "17"),
        ("mariadb", "10.11.6"),
        ("aurora-mysql", "3"),
        ("aurora-mysql", "3.04"),
        ("aurora-mysql", "3.04.0"),
        ("aurora-mysql", "3.04.1"),
        ("aurora-mysql", "3.05.0"),
        ("aurora-mysql", "8.0.mysql_aurora.3.04.0"),
        ("oracle", "19.0.0.0.ru-2023-01.rur-2023-01.r1"),
        ("sqlserver", "15.00.4073.23.v1"),
        ("sqlserver", "15.00.4073.23"),
        ("db2", "11.5.9.0"),
        ("testdb", "999999999999999999999.0.0"),
    ] {
        let milestone = parse_rds_milestone(&row(
            engine,
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ))?;
        assert_eq!(milestone.engine().as_str(), engine);
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(milestone.version(), &EngineVersion::parse(engine, version)?);
    }
    let postgres_short = parse_rds_milestone(&row(
        "postgres",
        "1.2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    ))?;
    assert_eq!(postgres_short.version().as_str(), "1.2");
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.2",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    Ok(())
}

#[test]
fn malformed_key_after_success_preserves_prior_result() -> Result<(), Box<dyn Error>> {
    let valid_input = row(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    );
    let good = parse_rds_milestone(&valid_input)?;
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.2.3.4",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(parse_rds_milestone(&valid_input)?, good);
    assert_eq!(good.engine().as_str(), "testdb");
    assert_eq!(good.version().as_str(), "1.2.3");
    assert_eq!(
        good.standard_support_end(),
        Some(Date::from_calendar_date(2031, Month::April, 5)?)
    );
    assert_eq!(good.extended_support_end(), None);
    Ok(())
}

#[test]
fn malformed_mysql_key_is_rejected_after_success_without_publication() -> Result<(), Box<dyn Error>>
{
    let accepted = parse_rds_milestone(&row(
        "mysql",
        "8.4.0",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(accepted.engine().as_str(), "mysql");
    assert_eq!(accepted.version().as_str(), "8.4.0");
    assert_eq!(accepted.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        accepted.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(
        accepted.standard_support_end(),
        Some(Date::from_calendar_date(2031, Month::April, 5)?)
    );
    assert_eq!(accepted.extended_support_end(), None);

    let rejected = parse_rds_milestone(&row(
        "mysql",
        "8.4.0.1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    ));
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    assert_eq!(accepted.version().as_str(), "8.4.0");
    assert_eq!(accepted.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        accepted.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(
        accepted.standard_support_end(),
        Some(Date::from_calendar_date(2031, Month::April, 5)?)
    );
    assert_eq!(accepted.extended_support_end(), None);
    Ok(())
}

#[test]
fn engine_specific_versions_and_canonical_numbers_are_retained() -> Result<(), Box<dyn Error>> {
    for (engine, version) in [
        ("mysql", "8.0"),
        ("mysql", "8.4"),
        ("mysql", "8.0.46-RDS.20260624"),
        ("mysql", "8.0.46-RDS.20261202"),
        ("mysql", "8.4.13.R5"),
        ("mysql", "5.7.44-RDS.20240208.R2"),
        ("postgres", "17"),
        ("postgres", "17.2"),
        ("postgres", "17.2.0"),
        ("postgres", "13.23-rds.20260819"),
        ("aurora-postgresql", "15.4.0"),
        ("aurora-postgresql", "13"),
        ("aurora-postgresql", "17"),
        ("mariadb", "10.11.6"),
        ("aurora-mysql", "3"),
        ("aurora-mysql", "3.04"),
        ("aurora-mysql", "3.04.0"),
        ("aurora-mysql", "3.04.1"),
        ("aurora-mysql", "3.05.0"),
        ("aurora-mysql", "8.0.mysql_aurora.3.04.0"),
        ("oracle", "19.0.0.0.ru-2023-01.rur-2023-01.r1"),
        ("sqlserver", "15.00.4073.23.v1"),
        ("sqlserver", "15.00.4073.23"),
        ("db2", "11.5.9.0"),
        ("testdb", "65535.65535.65535"),
        ("testdb", "65536.0.0"),
        ("testdb", "4294967296.999999999999999999999.0"),
    ] {
        let milestone = parse_rds_milestone(&row(
            engine,
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ))?;
        assert_eq!(milestone.engine().as_str(), engine);
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(milestone.version(), &EngineVersion::parse(engine, version)?);
        assert_eq!(
            milestone.standard_support_end(),
            Some(Date::from_calendar_date(2031, Month::April, 5)?)
        );
        assert_eq!(milestone.extended_support_end(), None);
    }
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.2",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "00.0.0",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    Ok(())
}

#[test]
fn published_postgres_and_mariadb_versions_reach_exact_decisions() -> Result<(), Box<dyn Error>> {
    let postgres_major = parse_rds_milestone(&row_with_source(
        "postgres",
        "17",
        MilestoneKind::StandardSupportEnd,
        "2030-02-28",
        "rds:postgres:17:standard-support-end",
    ))?;
    assert_eq!(postgres_major.engine().as_str(), "postgres");
    assert_eq!(postgres_major.version().as_str(), "17");
    assert_eq!(postgres_major.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        postgres_major.date(),
        Date::from_calendar_date(2030, Month::February, 28)?
    );
    assert_eq!(
        postgres_major.standard_support_end(),
        Some(Date::from_calendar_date(2030, Month::February, 28)?)
    );
    assert_eq!(postgres_major.extended_support_end(), None);
    assert_eq!(
        postgres_major.source_id(),
        "rds:postgres:17:standard-support-end"
    );

    let postgres_revision = parse_rds_milestone(&row_with_source(
        "postgres",
        "13.23-rds.20260819",
        MilestoneKind::ExtendedSupportEnd,
        "2028-03-31",
        "rds:postgres:13.23-rds.20260819:extended-support-end",
    ))?;
    assert_eq!(postgres_revision.engine().as_str(), "postgres");
    assert_eq!(postgres_revision.version().as_str(), "13.23-rds.20260819");
    assert_eq!(
        postgres_revision.source_id(),
        "rds:postgres:13.23-rds.20260819:extended-support-end"
    );
    assert_eq!(postgres_revision.kind(), MilestoneKind::ExtendedSupportEnd);
    assert_eq!(
        postgres_revision.date(),
        Date::from_calendar_date(2028, Month::March, 31)?
    );
    assert_eq!(postgres_revision.standard_support_end(), None);
    assert_eq!(
        postgres_revision.extended_support_end(),
        Some(Date::from_calendar_date(2028, Month::March, 31)?)
    );

    let mariadb_track = parse_rds_milestone(&row_with_source(
        "mariadb",
        "10.6",
        MilestoneKind::StandardSupportEnd,
        "2026-12-31",
        "rds:mariadb:10.6:standard-support-end",
    ))?;
    let mariadb_patch = parse_rds_milestone(&row_with_source(
        "mariadb",
        "10.6.28",
        MilestoneKind::StandardSupportEnd,
        "2026-12-31",
        "rds:mariadb:10.6.28:standard-support-end",
    ))?;
    assert_eq!(mariadb_track.engine().as_str(), "mariadb");
    assert_eq!(mariadb_track.version().as_str(), "10.6");
    assert_eq!(mariadb_track.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        mariadb_track.source_id(),
        "rds:mariadb:10.6:standard-support-end"
    );
    assert_eq!(
        mariadb_track.date(),
        Date::from_calendar_date(2026, Month::December, 31)?
    );
    assert_eq!(
        mariadb_track.standard_support_end(),
        Some(Date::from_calendar_date(2026, Month::December, 31)?)
    );
    assert_eq!(mariadb_track.extended_support_end(), None);
    assert_eq!(mariadb_patch.version().as_str(), "10.6.28");
    assert_eq!(mariadb_patch.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        mariadb_patch.date(),
        Date::from_calendar_date(2026, Month::December, 31)?
    );
    assert_eq!(
        mariadb_patch.source_id(),
        "rds:mariadb:10.6.28:standard-support-end"
    );
    assert_ne!(mariadb_track.version(), mariadb_patch.version());
    assert_ne!(mariadb_track, mariadb_patch);

    assert_eq!(
        parse_rds_milestone(&row(
            "postgres",
            "17.x",
            MilestoneKind::StandardSupportEnd,
            "2030-02-28"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&row(
            "postgres",
            "13.23-rds.2026081",
            MilestoneKind::ExtendedSupportEnd,
            "2028-03-31"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&row(
            "mariadb",
            "10.6.28.1",
            MilestoneKind::StandardSupportEnd,
            "2026-12-31"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(postgres_major.version().as_str(), "17");
    assert_eq!(
        postgres_major.date(),
        Date::from_calendar_date(2030, Month::February, 28)?
    );
    Ok(())
}

#[test]
fn malformed_engine_specific_suffixes_are_rejected() {
    for (engine, version) in [
        ("postgres", "17.2.3.4"),
        ("postgres", "17.2."),
        ("postgres", "13.23-rds.2026081"),
        ("postgres", "13.23-rds.20261319"),
        ("postgres", "13.23-rds.20260819.1"),
        ("postgres", "17-rds.20260819"),
        ("postgres", "17.2.4-R02"),
        ("mysql", "8.0.46-RDS.2026062"),
        ("mysql", "8.0.46-RDS.2026-062"),
        ("mysql", "8.4.R5"),
        ("mysql", "8.4.13R5"),
        ("mysql", "8.4.13..R5"),
        ("mysql", "8.0.46-RDS.20260624.extra"),
        ("mysql", "8.4.13.r5"),
        ("mysql", "8.4.13.R5.extra"),
        ("mysql", "5.7.44-RDS.20240208.R2.extra"),
        ("mysql", "8.0.46-rds.20260624"),
        ("mysql", "8.0.46-RDS.20260624-RDS.20261202"),
        ("aurora-postgresql", "13.0.0.0"),
        ("aurora-postgresql", "16.11-Limitless"),
        ("aurora-postgresql", "16.11.0-limitless"),
        ("aurora-postgresql", "16.11-limitless-extra"),
        ("aurora-postgresql", "16.11.2-limitless"),
        ("mariadb", "10.11.6.1"),
        ("aurora-mysql", "3.004.0"),
        ("aurora-mysql", "3.04.1.0"),
        ("aurora-mysql", "3.04.0.1"),
        ("aurora-mysql", "3.004"),
        ("aurora-mysql", "8.0.mysql_aurora.3.04"),
        ("aurora-mysql", "8.0.wrong_marker.3.04.0"),
        ("oracle", "19.0.0"),
        ("oracle", "19.0.0.0."),
        ("oracle", "19.0.0.0.bad_"),
        ("oracle", "19.0.0.0.ru_2023"),
        ("oracle", "19.0.0.0.ru-2026-10.mrp-2026-13.r1"),
        ("oracle", "19.0.0.0.ru-2026-10.mrp-2026-11.r1.extra"),
        ("oracle", "19.0.0.0.ru-2026-10.spb-1.r1.extra"),
        ("sqlserver", "15.00.4073.23.v"),
        ("sqlserver", "15.00.4073.23.v1.1"),
        ("db2", "11.5.9"),
        ("testdb", "1.2.3.4"),
        ("testdb", "1.02.3"),
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                engine,
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(LifecycleInputError::InvalidEngineVersion),
            "engine {engine:?} version {version:?}"
        );
    }
}

#[test]
fn synthetic_custom_oracle_cev_grammar_is_bounded_and_engine_scoped() {
    for (engine, version) in [
        ("custom-oracle-ee", "19.my_cev1"),
        ("custom-oracle-ee-cdb", "19.cdb_cev1"),
        ("custom-oracle-ee", "19.0.0"),
        ("custom-oracle-se2", "19.team_cev3"),
        ("custom-oracle-ee", "19.0.0.0.team_cev.rc1"),
        ("custom-oracle-ee", "19.0.0.ru-2024-04"),
    ] {
        assert_eq!(
            EngineVersion::parse(engine, version).map(|parsed| parsed.as_str().to_owned()),
            Ok(version.to_owned()),
            "engine {engine:?} version {version:?}"
        );
    }

    let at_limit = format!("19.{}", "a".repeat(47));
    assert_eq!(at_limit.len(), 50);
    assert_eq!(
        EngineVersion::parse("custom-oracle-ee", &at_limit)
            .map(|parsed| parsed.as_str().to_owned()),
        Ok(at_limit)
    );

    for version in [
        "19..cdb_cev1".to_owned(),
        "19.".to_owned(),
        "19.My_cev1".to_owned(),
        "19.bad+cev".to_owned(),
        format!("19.{}", "a".repeat(48)),
        format!("19.{}", "a".repeat(51)),
    ] {
        assert_eq!(
            EngineVersion::parse("custom-oracle-ee", &version),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
    }

    for version in ["19.my_cev1", "19.0.0"] {
        assert_eq!(
            EngineVersion::parse("oracle", version),
            Err(LifecycleInputError::InvalidEngineVersion),
            "non-custom Oracle version {version:?}"
        );
    }
}

#[test]
fn oracle_and_sqlserver_rds_release_suffixes_are_numeric_and_boundary_exact() {
    for (engine, version) in [
        ("oracle", "19.0.0.0.ru-2023-01.rur-2023-01.r1"),
        ("sqlserver", "15.00.4073.23.v1"),
        ("db2", "11.5.9.0"),
    ] {
        assert!(
            EngineVersion::parse(engine, version).is_ok(),
            "{engine} {version}"
        );
    }
    for (engine, version) in [
        ("oracle", "19.0.0.0.ru_2023"),
        ("oracle", "19.0.0.0.ru-2023-01.rur-2023-01.r1.extra"),
        ("sqlserver", "15.00.4073.23.v"),
        ("sqlserver", "15.00.4073.23.v1.1"),
        ("db2", "11.5.9"),
    ] {
        assert_eq!(
            EngineVersion::parse(engine, version),
            Err(LifecycleInputError::InvalidEngineVersion),
            "{engine} {version}"
        );
    }
}

#[test]
fn aurora_postgresql_limitless_key_is_preserved() -> Result<(), Box<dyn Error>> {
    let milestone = parse_rds_milestone(&row(
        "aurora-postgresql",
        "16.11-limitless",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(milestone.engine().as_str(), "aurora-postgresql");
    assert_eq!(milestone.version().as_str(), "16.11-limitless");
    assert_eq!(milestone.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(
        milestone.date(),
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(milestone.extended_support_end(), None);
    assert_ne!(
        milestone.version(),
        &EngineVersion::parse("aurora-postgresql", "16.11")?
    );
    Ok(())
}

#[test]
fn documented_aws_version_keys_preserve_caller_supplied_milestones() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "mysql",
            "8.0.46-RDS.20260624",
            MilestoneKind::ExtendedSupportEnd,
            "2027-07-31",
        ),
        (
            "mysql",
            "8.0.46-RDS.20261202",
            MilestoneKind::ExtendedSupportEnd,
            "2027-12-31",
        ),
        (
            "mysql",
            "8.4.13.R5",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ),
        (
            "mysql",
            "5.7.44-RDS.20240208.R2",
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
        ),
        (
            "aurora-mysql",
            "3.04",
            MilestoneKind::StandardSupportEnd,
            "2026-10-31",
        ),
        (
            "aurora-mysql",
            "3.04.0",
            MilestoneKind::StandardSupportEnd,
            "2026-10-31",
        ),
        (
            "aurora-postgresql",
            "13",
            MilestoneKind::StandardSupportEnd,
            "2026-02-28",
        ),
        (
            "aurora-postgresql",
            "17",
            MilestoneKind::StandardSupportEnd,
            "2030-02-28",
        ),
        (
            "aurora-postgresql",
            "16.11-limitless",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ),
    ];
    for (engine, version, kind, date_text) in cases {
        let milestone = parse_rds_milestone(&row(engine, version, kind, date_text))?;
        assert_eq!(milestone.engine().as_str(), engine);
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(milestone.kind(), kind);
        assert_eq!(milestone.date().to_string(), date_text);
        assert_eq!(
            milestone.standard_support_end(),
            if kind == MilestoneKind::StandardSupportEnd {
                Some(milestone.date())
            } else {
                None
            }
        );
        assert_eq!(
            milestone.extended_support_end(),
            if kind == MilestoneKind::ExtendedSupportEnd {
                Some(milestone.date())
            } else {
                None
            }
        );
    }

    let aurora_calendar_track = parse_rds_milestone(&row(
        "aurora-mysql",
        "3.04",
        MilestoneKind::StandardSupportEnd,
        "2026-10-31",
    ))?;
    let aurora_release_key = EngineVersion::parse("aurora-mysql", "3.04.0")?;
    let aurora_release = parse_rds_milestone(&row(
        "aurora-mysql",
        "3.04.0",
        MilestoneKind::StandardSupportEnd,
        "2026-10-31",
    ))?;
    assert_eq!(aurora_calendar_track.version().as_str(), "3.04");
    assert_eq!(aurora_release.version().as_str(), "3.04.0");
    assert_ne!(aurora_calendar_track.version(), &aurora_release_key);
    assert_ne!(aurora_calendar_track, aurora_release);
    let limitless_key = EngineVersion::parse("aurora-postgresql", "16.11-limitless")?;
    assert_eq!(limitless_key.as_str(), "16.11-limitless");
    let limitless_calendar = parse_rds_milestone(&row(
        "aurora-postgresql",
        "16.11-limitless",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(limitless_calendar.version(), &limitless_key);
    assert_eq!(
        limitless_calendar.standard_support_end(),
        Some(Date::from_calendar_date(2031, Month::April, 5)?)
    );
    let revision_five = EngineVersion::parse("mysql", "8.4.13.R5")?;
    let extended_revision = EngineVersion::parse("mysql", "5.7.44-RDS.20240208.R2")?;
    assert_eq!(revision_five.as_str(), "8.4.13.R5");
    assert_eq!(extended_revision.as_str(), "5.7.44-RDS.20240208.R2");
    let first_revision = parse_rds_milestone(&row(
        "mysql",
        "8.0.46-RDS.20260624",
        MilestoneKind::ExtendedSupportEnd,
        "2027-07-31",
    ))?;
    let parsed_aurora_release = parse_rds_milestone(&row(
        "aurora-mysql",
        "3.04.0",
        MilestoneKind::StandardSupportEnd,
        "2026-10-31",
    ))?;
    assert_ne!(
        aurora_calendar_track.version(),
        parsed_aurora_release.version()
    );
    assert_ne!(aurora_calendar_track, parsed_aurora_release);

    let standard_track = EngineVersion::parse("aurora-postgresql", "16.11")?;
    assert_ne!(limitless_key, standard_track);
    let second_revision = parse_rds_milestone(&row(
        "mysql",
        "8.0.46-RDS.20261202",
        MilestoneKind::ExtendedSupportEnd,
        "2027-12-31",
    ))?;
    assert_ne!(first_revision.version(), second_revision.version());
    assert_ne!(first_revision, second_revision);
    Ok(())
}

#[path = "aio05/calendar_replay.rs"]
mod calendar_replay;
#[path = "aio14/rds_adapter.rs"]
mod rds_adapter;
#[path = "aio05/vendor.rs"]
mod vendor;

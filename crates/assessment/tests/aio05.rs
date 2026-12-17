use inventory_assessment::ops::calendar::{
    LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date,
};
use inventory_assessment::ops::rds_lifecycle::{
    EngineVersion, RdsCalendarRow, parse_rds_milestone,
};
use proptest::prelude::*;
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
            "testdb",
            "1.2.3",
            MilestoneKind::Block,
            "2031-02-30",
            ""
        )),
        Err(LifecycleInputError::UnsupportedMilestoneKind)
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
    assert_eq!(milestone.date(), parse_date("2031-04-05")?);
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
        Some(parse_date("2031-04-05")?)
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
        Some(parse_date("2031-10-05")?)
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
    assert_eq!(good.standard_support_end(), Some(parse_date("2031-04-05")?));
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
    assert_eq!(accepted.date(), parse_date("2031-04-05")?);
    assert_eq!(
        accepted.standard_support_end(),
        Some(parse_date("2031-04-05")?)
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
    assert_eq!(accepted.date(), parse_date("2031-04-05")?);
    assert_eq!(
        accepted.standard_support_end(),
        Some(parse_date("2031-04-05")?)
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
            Some(parse_date("2031-04-05")?)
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
        ("postgres", "13.23-rds.20260819.1"),
        ("postgres", "17-rds.20260819"),
        ("mysql", "8.0.46-RDS.2026062"),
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
        ("oracle", "19.0.0.0"),
        ("oracle", "19.0.0.0."),
        ("oracle", "19.0.0.0.bad_"),
        ("oracle", "19.0.0.0.ru_2023"),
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
    assert_eq!(milestone.date(), parse_date("2031-04-05")?);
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
        assert_eq!(milestone.date(), parse_date(date_text)?);
        assert_eq!(
            milestone.standard_support_end(),
            if kind == MilestoneKind::StandardSupportEnd {
                Some(parse_date(date_text)?)
            } else {
                None
            }
        );
        assert_eq!(
            milestone.extended_support_end(),
            if kind == MilestoneKind::ExtendedSupportEnd {
                Some(parse_date(date_text)?)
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
        Some(parse_date("2031-04-05")?)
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
    let aurora_release = parse_rds_milestone(&row(
        "aurora-mysql",
        "3.04.0",
        MilestoneKind::StandardSupportEnd,
        "2026-10-31",
    ))?;
    assert_ne!(aurora_calendar_track.version(), aurora_release.version());
    assert_ne!(aurora_calendar_track, aurora_release);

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

#[test]
fn max_version_length_is_checked_before_ambiguity() {
    let at_limit = format!("8.4.{}", "7".repeat(256 - "8.4.".len()));
    assert_eq!(at_limit.len(), 256);
    assert_eq!(
        parse_rds_milestone(&row(
            "mysql",
            &at_limit,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        ))
        .map(|milestone| milestone.version().as_str().to_owned()),
        Ok(at_limit)
    );

    let ambiguous_at_limit = format!("8.4.{}.Any", "7".repeat(256 - "8.4..Any".len()));
    assert_eq!(ambiguous_at_limit.len(), 256);
    assert_eq!(
        parse_rds_milestone(&row(
            "mysql",
            &ambiguous_at_limit,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );

    let over_limit_ambiguous = format!("8.4.{}.Any", "7".repeat(257 - "8.4..Any".len()));
    assert_eq!(over_limit_ambiguous.len(), 257);
    assert_eq!(
        parse_rds_milestone(&row(
            "mysql",
            &over_limit_ambiguous,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
}

#[test]
fn malformed_engine_version_after_success_preserves_prior_result() -> Result<(), Box<dyn Error>> {
    let good_input = row(
        "oracle",
        "19.0.0.0.ru-2023-01.rur-2023-01.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    );
    let good = parse_rds_milestone(&good_input)?;
    assert_eq!(
        parse_rds_milestone(&row(
            "oracle",
            "19.0.0.0.bad_",
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(parse_rds_milestone(&good_input)?, good);
    assert_eq!(good.engine().as_str(), "oracle");
    assert_eq!(
        good.version().as_str(),
        "19.0.0.0.ru-2023-01.rur-2023-01.r1"
    );
    assert_eq!(good.standard_support_end(), None);
    assert_eq!(good.extended_support_end(), Some(parse_date("2031-10-05")?));
    Ok(())
}

#[test]
fn malformed_or_ambiguous_keys_and_dates_are_rejected() {
    for (version, expected) in [
        ("1.x", LifecycleInputError::AmbiguousEngineVersion),
        ("1.2.x", LifecycleInputError::AmbiguousEngineVersion),
        ("1.*", LifecycleInputError::AmbiguousEngineVersion),
        ("1.2", LifecycleInputError::AmbiguousEngineVersion),
        ("", LifecycleInputError::InvalidEngineVersion),
        ("1.2.3.4", LifecycleInputError::InvalidEngineVersion),
        ("1..2", LifecycleInputError::InvalidEngineVersion),
        ("1.02.3", LifecycleInputError::InvalidEngineVersion),
        ("1.two.3", LifecycleInputError::InvalidEngineVersion),
        ("00.0.0", LifecycleInputError::InvalidEngineVersion),
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                "testdb",
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(expected),
            "version {version:?}"
        );
    }
    for engine in ["", "TestDB", "bad engine", "-bad", "bad-"] {
        assert_eq!(
            parse_rds_milestone(&row(
                engine,
                "1.2.3",
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(LifecycleInputError::InvalidEngineId),
            "engine {engine:?}"
        );
    }
    for date in ["2031-02-30", "2031-13-01", "2031-4-5", ""] {
        assert_eq!(
            parse_rds_milestone(&row(
                "testdb",
                "1.2.3",
                MilestoneKind::StandardSupportEnd,
                date
            )),
            Err(LifecycleInputError::InvalidDate),
            "date {date:?}"
        );
    }
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.2.3",
            MilestoneKind::Deprecation,
            "2031-04-05"
        )),
        Err(LifecycleInputError::UnsupportedMilestoneKind)
    );
}

#[test]
fn real_vendor_engine_ids_retain_exact_engine_and_version() -> Result<(), Box<dyn Error>> {
    for (engine, version) in [
        ("sqlserver-ee", "15.00.4073.23.v1"),
        ("sqlserver-se", "16.00.4095.4.v1"),
        ("sqlserver-ex", "14.00.3401.7"),
        ("sqlserver-web", "15.00.4430.1.v1"),
        ("sqlserver-dev-ee", "16.00.4095.4.v1"),
        ("sqlserver-dev-se", "16.00.4095.4.v1"),
        ("custom-sqlserver-ee", "15.00.4073.23.v1"),
        ("custom-sqlserver-se", "15.00.4073.23.v1"),
        ("custom-sqlserver-web", "15.00.4073.23.v1"),
        ("custom-sqlserver-dev", "15.00.4073.23.v1"),
        ("custom-oracle-ee", "19.0.0.0.ru-2024-04.rur-2024-04.r1"),
        ("custom-oracle-ee-cdb", "19.0.0.0.ru-2024-04.rur-2024-04.r1"),
        ("custom-oracle-se2", "19.0.0.0.ru-2024-04.rur-2024-04.r1"),
        (
            "custom-oracle-se2-cdb",
            "19.0.0.0.ru-2024-04.rur-2024-04.r1",
        ),
        ("db2-ce", "11.5.9.0"),
        ("oracle-ee", "19.0.0.0.ru-2024-04.rur-2024-04.r1"),
        ("oracle-ee-cdb", "19.0.0.0.ru-2024-04.rur-2024-04.r1"),
        ("oracle-se2", "12.1.0.2.v20"),
        ("oracle-se2-cdb", "19.0.0.0.ru-2023-10.rur-2023-10.r1"),
        ("db2-se", "11.5.9.0.sb00000000.r1"),
        ("db2-ae", "11.5.9.0.sb00000000.r1"),
        ("db2-se", "11.5.9.0"),
    ] {
        let milestone = parse_rds_milestone(&row(
            engine,
            version,
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
        ))?;
        assert_eq!(milestone.engine().as_str(), engine);
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(milestone.version(), &EngineVersion::parse(engine, version)?);
        assert_eq!(
            milestone.extended_support_end(),
            Some(parse_date("2031-10-05")?)
        );
    }
    Ok(())
}

#[test]
fn wildcard_suffixes_remain_ambiguous_even_after_vendor_tags() {
    for (engine, version) in [
        ("oracle-ee", "19.0.0.0.ru-2024-04.rur-2024-04.r1.x"),
        ("db2-se", "11.5.9.0.sb00000000.r1.x"),
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                engine,
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(LifecycleInputError::AmbiguousEngineVersion)
        );
    }
}

#[test]
fn malformed_vendor_versions_are_rejected_per_engine() {
    for (engine, version) in [
        ("sqlserver-ee", "15.00.4073"),
        ("sqlserver-dev-ee", "15.0.1"),
        ("custom-sqlserver-se", "15.0.1"),
        ("custom-oracle-ee-cdb", "19.0.0"),
        ("db2-ce", "11.5.9"),
        ("sqlserver-ee", "15.00.4073.23.x1"),
        ("sqlserver-ee", "15.00.4073.23.V1"),
        ("sqlserver-ee", "15.00.4073.23.v"),
        ("sqlserver-se", "15.0a.4073.23"),
        ("sqlserver-ex", "15.00.4073.23.v1.1"),
        ("sqlserver-web", "15.00.4073.23.sb1"),
        ("oracle-ee", "19.0.0.0"),
        ("oracle-ee", "19.0.0.0.v"),
        ("oracle-ee", "19.0.0.0.v1.2"),
        ("oracle-ee", "19.0.0.0.ru-2024-04.rur-2024-04"),
        ("oracle-ee", "19.0.0.0.ru-2024-13.rur-2024-13.r1"),
        ("oracle-ee", "19.0.0.0.ru-2024-00.rur-2024-00.r1"),
        ("oracle-ee", "19.0.0.0.ru-24-04.rur-24-04.r1"),
        ("oracle-ee", "19.0.0.0.ru-2024-04.rur-2024-04.r"),
        ("oracle-ee", "19.0.0.0.ru-2024-04.rur-2024-04.r1.extra"),
        ("oracle-se2-cdb", "19.0.0.0.rur-2024-04.ru-2024-04.r1"),
        ("oracle-se2-cdb", "19.0.0.0.bad_"),
        ("db2-se", "11.5.9"),
        ("db2-se", "11.5.9.0.sb00000000"),
        ("db2-se", "11.5.9.0.sb.r1"),
        ("db2-se", "11.5.9.0.sb00000000.r"),
        ("db2-se", "11.5.9.0.sb00000000.r1.extra"),
        ("db2-ae", "11.5.9.0.v1"),
        ("sqlserver-ee", "11.5.9.0.sb00000000.r1"),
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
fn vendor_engine_ids_do_not_match_by_prefix() {
    for (engine, version) in [
        ("sqlserver-ee-extra", "15.00.4073.23.v1"),
        ("oracle-ee-x", "19.0.0.0.v1"),
        ("oracle-se", "19.0.0.0.v1"),
        ("db2-se-x", "11.5.9.0.sb00000000.r1"),
        ("db2-s", "11.5.9.0"),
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
fn malformed_vendor_version_after_success_preserves_prior_result() -> Result<(), Box<dyn Error>> {
    let valid_input = row(
        "sqlserver-ee",
        "15.00.4073.23.v1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    );
    let good = parse_rds_milestone(&valid_input)?;
    assert_eq!(
        parse_rds_milestone(&row(
            "sqlserver-ee",
            "15.00.4073.23.v",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(parse_rds_milestone(&valid_input)?, good);
    assert_eq!(good.engine().as_str(), "sqlserver-ee");
    assert_eq!(good.version().as_str(), "15.00.4073.23.v1");
    assert_eq!(good.standard_support_end(), Some(parse_date("2031-04-05")?));
    assert_eq!(good.extended_support_end(), None);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(505), ..ProptestConfig::default() })]
    #[test]
    fn only_one_milestone_kind_is_published_per_input(kind_index in 0_u8..=1) {
        let kind = if kind_index == 0 {
            MilestoneKind::StandardSupportEnd
        } else {
            MilestoneKind::ExtendedSupportEnd
        };
        let (date, expected_date) = if kind == MilestoneKind::StandardSupportEnd {
            ("2031-04-05", Date::from_calendar_date(2031, Month::April, 5).map_err(|error| TestCaseError::fail(error.to_string()))?)
        } else {
            ("2031-10-05", Date::from_calendar_date(2031, Month::October, 5).map_err(|error| TestCaseError::fail(error.to_string()))?)
        };
        let milestone = parse_rds_milestone(&row("mysql", "8.4", kind, date))?;
        prop_assert_eq!(milestone.kind(), kind);
        prop_assert_eq!(milestone.date(), expected_date);
        prop_assert_eq!(
            milestone.standard_support_end(),
            if kind == MilestoneKind::StandardSupportEnd { Some(expected_date) } else { None }
        );
        prop_assert_eq!(
            milestone.extended_support_end(),
            if kind == MilestoneKind::ExtendedSupportEnd { Some(expected_date) } else { None }
        );
    }

    #[test]
    fn mysql_adjacent_granularity_and_invalid_keys_are_independent(
        major in 1_u16..100,
        minor in 0_u16..100,
        patch in 0_u16..100,
        kind_index in 0_u8..=1,
    ) {
        let major_key = format!("{major}.{minor}");
        let patch_key = format!("{major}.{minor}.{patch}");
        let kind = if kind_index == 0 {
            MilestoneKind::StandardSupportEnd
        } else {
            MilestoneKind::ExtendedSupportEnd
        };
        let (date, expected_date) = if kind == MilestoneKind::StandardSupportEnd {
            ("2031-04-05", Date::from_calendar_date(2031, Month::April, 5).map_err(|error| TestCaseError::fail(error.to_string()))?)
        } else {
            ("2031-10-05", Date::from_calendar_date(2031, Month::October, 5).map_err(|error| TestCaseError::fail(error.to_string()))?)
        };

        let major_milestone = parse_rds_milestone(&row("mysql", &major_key, kind, date))?;
        let patch_milestone = parse_rds_milestone(&row("mysql", &patch_key, kind, date))?;
        prop_assert_eq!(major_milestone.engine().as_str(), "mysql");
        prop_assert_eq!(major_milestone.version().as_str(), major_key.as_str());
        prop_assert_eq!(major_milestone.kind(), kind);
        prop_assert_eq!(major_milestone.date(), expected_date);
        prop_assert_eq!(patch_milestone.version().as_str(), patch_key.as_str());
        prop_assert_eq!(patch_milestone.kind(), kind);
        prop_assert_eq!(patch_milestone.date(), expected_date);
        prop_assert_ne!(major_milestone.version(), patch_milestone.version());

        let ambiguous_key = format!("{major}.{minor}.x");
        prop_assert_eq!(
            parse_rds_milestone(&row("mysql", &ambiguous_key, kind, date)),
            Err(LifecycleInputError::AmbiguousEngineVersion)
        );
        let malformed_key = format!("{major}.{minor}.{patch}.0");
        prop_assert_eq!(
            parse_rds_milestone(&row("mysql", &malformed_key, kind, date)),
            Err(LifecycleInputError::InvalidEngineVersion)
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(505), ..ProptestConfig::default() })]
    #[test]
    fn exact_versions_round_trip_independently(
        major in 0_u16..=99,
        minor in 0_u16..=99,
        patch in 0_u16..=99,
        kind_index in 0_u8..=1,
    ) {
        let text = format!("{major}.{minor}.{patch}");
        let kind = if kind_index == 0 {
            MilestoneKind::StandardSupportEnd
        } else {
            MilestoneKind::ExtendedSupportEnd
        };
        let milestone = parse_rds_milestone(&row(
            "postgres",
            &text,
            kind,
            "2031-04-05",
        ))?;
        prop_assert_eq!(milestone.version().as_str(), text.as_str());
        prop_assert_eq!(
            milestone.version(),
            &EngineVersion::parse("postgres", &text)?
        );
        prop_assert_eq!(milestone.kind(), kind);
        prop_assert_eq!(milestone.engine().as_str(), "postgres");
        prop_assert_eq!(
            milestone.standard_support_end().is_some(),
            kind == MilestoneKind::StandardSupportEnd
        );
        prop_assert_eq!(
            milestone.extended_support_end().is_some(),
            kind == MilestoneKind::ExtendedSupportEnd
        );
    }
}

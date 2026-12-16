use inventory_assessment::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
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

#[test]
fn accepted_entry_preserves_exact_engine_version_kind_and_date() -> Result<(), Box<dyn Error>> {
    let milestone = parse_rds_milestone(&row(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(milestone.engine.as_str(), "testdb");
    assert_eq!(milestone.version.as_str(), "1.2.3");
    assert_eq!(milestone.version, EngineVersion::parse("testdb", "1.2.3")?);
    assert_eq!(milestone.kind, MilestoneKind::StandardSupportEnd);
    assert_eq!(
        milestone.date,
        Date::from_calendar_date(2031, Month::April, 5)?
    );
    assert_eq!(milestone.date, parse_date("2031-04-05")?);
    assert_eq!(milestone.source_id, "rds:testdb:1.2.3:standard");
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
    let good = parse_rds_milestone(&row(
        "testdb",
        "1.2.3",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(good.version.as_str(), "1.2.3");
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.x",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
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
    assert_ne!(first.version, second.version);
    assert_ne!(first, second);
    assert_eq!(first.engine, second.engine);
    Ok(())
}

#[test]
fn engine_specific_version_grammar_preserves_exact_versions() -> Result<(), Box<dyn Error>> {
    for (engine, version) in [
        ("postgres", "17.2"),
        ("aurora-postgresql", "15.4.0"),
        ("mysql", "8.0.35"),
        ("mariadb", "10.11.6"),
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
        assert_eq!(milestone.engine.as_str(), engine);
        assert_eq!(milestone.version.as_str(), version);
        assert_eq!(milestone.version, EngineVersion::parse(engine, version)?);
    }
    let postgres_short = parse_rds_milestone(&row(
        "postgres",
        "1.2",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
    ))?;
    assert_eq!(postgres_short.version.as_str(), "1.2");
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
fn malformed_engine_specific_suffixes_are_rejected() {
    for (engine, version) in [
        ("postgres", "17"),
        ("postgres", "17.2.3.4"),
        ("mysql", "8.0"),
        ("aurora-mysql", "8.0.mysql_aurora.3.04"),
        ("aurora-mysql", "8.0.wrong_marker.3.04.0"),
        ("oracle", "19.0.0.0"),
        ("oracle", "19.0.0.0."),
        ("oracle", "19.0.0.0.bad_"),
        ("sqlserver", "15.00.4073.23.v"),
        ("sqlserver", "15.00.4073.23.v1.1"),
        ("db2", "11.5.9"),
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
    assert_eq!(good.engine.as_str(), "testdb");
    assert_eq!(good.version.as_str(), "1.2.3");
    assert_eq!(good.standard_support_end(), Some(parse_date("2031-04-05")?));
    assert_eq!(good.extended_support_end(), None);
    Ok(())
}

#[test]
fn engine_specific_versions_and_canonical_numbers_are_retained() -> Result<(), Box<dyn Error>> {
    for (engine, version) in [
        ("postgres", "17.2"),
        ("postgres", "17.2.0"),
        ("aurora-postgresql", "15.4.0"),
        ("mysql", "8.0.35"),
        ("mariadb", "10.11.6"),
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
        assert_eq!(milestone.engine.as_str(), engine);
        assert_eq!(milestone.version.as_str(), version);
        assert_eq!(milestone.version, EngineVersion::parse(engine, version)?);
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
fn malformed_engine_specific_suffixes_are_rejected() {
    for (engine, version) in [
        ("postgres", "17"),
        ("postgres", "17.2.3.4"),
        ("postgres", "17.2."),
        ("mysql", "8.0"),
        ("mariadb", "10.11.6.1"),
        ("aurora-mysql", "8.0.mysql_aurora.3.04"),
        ("aurora-mysql", "8.0.wrong_marker.3.04.0"),
        ("oracle", "19.0.0.0"),
        ("oracle", "19.0.0.0."),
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
    Ok(())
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
    assert_eq!(good.engine.as_str(), "oracle");
    assert_eq!(good.version.as_str(), "19.0.0.0.ru-2023-01.rur-2023-01.r1");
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

proptest! {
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
            "postgres" as &str,
            &text,
            kind,
            "2031-04-05",
        ))
        .expect("valid row");
        prop_assert_eq!(milestone.version.as_str(), text.as_str());
        prop_assert_eq!(
            milestone.version,
            EngineVersion::parse("postgres", &text).expect("valid version")
        );
        prop_assert_eq!(milestone.kind, kind);
        prop_assert_eq!(milestone.engine.as_str(), "postgres");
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

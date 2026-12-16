use super::{EngineVersion, RdsCalendarRow, parse_rds_milestone};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
use std::error::Error;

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
fn preserves_exact_engine_version() -> Result<(), Box<dyn Error>> {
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
    assert_eq!(milestone.date, parse_date("2031-04-05")?);
    assert_eq!(milestone.source_id, "rds:testdb:1.2.3:standard");
    assert_eq!(
        milestone.standard_support_end(),
        Some(parse_date("2031-04-05")?)
    );
    assert_eq!(milestone.extended_support_end(), None);
    Ok(())
}

#[test]
fn one_milestone_leaves_other_kind_absent() -> Result<(), Box<dyn Error>> {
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
fn versions_are_not_merged_or_normalized() -> Result<(), Box<dyn Error>> {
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
    Ok(())
}

#[test]
fn postgres_accepts_two_or_three_canonical_parts() -> Result<(), Box<dyn Error>> {
    let short = parse_rds_milestone(&row(
        "postgres",
        "17.0",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(short.version.as_str(), "17.0");
    assert_eq!(short.version, EngineVersion::parse("postgres", "17.0")?);
    assert_eq!(
        parse_rds_milestone(&row(
            "postgres",
            "17",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    Ok(())
}

#[test]
fn ambiguous_and_malformed_versions_are_rejected() {
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.x",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    for version in ["", "1", "1.2.3.4", "1..2", "1.02.3", "1.two.3", "1.-2.3"] {
        assert_eq!(
            parse_rds_milestone(&row(
                "testdb",
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(LifecycleInputError::InvalidEngineVersion),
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
}

use super::decision::{
    KeyError, MAX_ENGINE_ID_BYTES, MAX_ENGINE_VERSION_BYTES, MilestoneDecisionError,
    RdsMilestoneKind,
};
use super::grammar::classify_milestone;
use super::{EngineId, EngineVersion, RdsCalendarRow, parse_rds_milestone};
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
    assert_eq!(milestone.engine().as_str(), "testdb");
    assert_eq!(milestone.version().as_str(), "1.2.3");
    assert_eq!(
        milestone.version(),
        &EngineVersion::parse("testdb", "1.2.3")?
    );
    assert_eq!(milestone.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(milestone.date(), parse_date("2031-04-05")?);
    assert_eq!(milestone.source_id(), "rds:testdb:1.2.3:standard");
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
    assert_ne!(first.version(), second.version());
    assert_ne!(first, second);
    Ok(())
}

#[test]
fn grammar_validation_flows_into_decision_without_key_rewriting() -> Result<(), Box<dyn Error>> {
    let date = parse_date("2030-02-28")?;
    let accepted = classify_milestone(
        "postgres",
        "17",
        Some(RdsMilestoneKind::StandardSupportEnd),
        Result::<_, LifecycleInputError>::Ok(date),
    );
    assert!(matches!(accepted, Ok(decision)
        if decision.key.engine() == "postgres"
            && decision.key.version() == "17"
            && decision.kind == RdsMilestoneKind::StandardSupportEnd
            && decision.date == date));

    let rejected = classify_milestone(
        "postgres",
        "17.x",
        Some(RdsMilestoneKind::StandardSupportEnd),
        Result::<_, LifecycleInputError>::Ok(date),
    );
    assert_eq!(
        rejected,
        Err(MilestoneDecisionError::Key(
            KeyError::AmbiguousEngineVersion
        ))
    );
    Ok(())
}

#[test]
fn aws_engine_specific_minor_and_major_forms_are_validated_exactly() -> Result<(), Box<dyn Error>> {
    for (engine, version, date, kind) in [
        (
            "mysql",
            "8.0.46-RDS.20260624",
            "2027-07-31",
            MilestoneKind::ExtendedSupportEnd,
        ),
        (
            "aurora-mysql",
            "3.04",
            "2026-10-31",
            MilestoneKind::StandardSupportEnd,
        ),
        (
            "aurora-postgresql",
            "13",
            "2026-11-30",
            MilestoneKind::StandardSupportEnd,
        ),
        (
            "aurora-postgresql",
            "17",
            "2030-02-28",
            MilestoneKind::StandardSupportEnd,
        ),
    ] {
        let milestone = parse_rds_milestone(&row(engine, version, kind, date))?;
        assert_eq!(milestone.engine().as_str(), engine);
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(milestone.date(), parse_date(date)?);
        assert_eq!(milestone.kind(), kind);
    }
    for (engine, version) in [
        ("mysql", "8.0.46-RDS.2026062"),
        ("mysql", "8.0.46-RDS.20260624.extra"),
        ("mysql", "8.0.46-rds.20260624"),
        ("mysql", "8.0.46-RDS.20260624-RDS.20261202"),
        ("aurora-mysql", "3.004"),
        ("aurora-mysql", "3.04.0"),
    ] {
        assert_eq!(
            EngineVersion::parse(engine, version),
            Err(LifecycleInputError::InvalidEngineVersion),
            "engine {engine:?} version {version:?}"
        );
    }
    Ok(())
}

#[test]
fn postgres_accepts_major_and_dotted_provider_releases() -> Result<(), Box<dyn Error>> {
    for version in ["17", "17.0", "17.2.0", "13.23-rds.20260819"] {
        let milestone = parse_rds_milestone(&row(
            "postgres",
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ))?;
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(
            milestone.version(),
            &EngineVersion::parse("postgres", version)?
        );
    }
    for version in [
        "17.2.3.4",
        "17.2.",
        "13.23-rds.2026081",
        "13.23-rds.20260819.1",
    ] {
        assert_eq!(
            EngineVersion::parse("postgres", version),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
    }
    Ok(())
}

#[test]
fn source_id_byte_limit_enforces_utf8_boundary() -> Result<(), Box<dyn Error>> {
    let at_limit = format!("{}é", "s".repeat(4094));
    let at_limit_row = RdsCalendarRow {
        source_id: &at_limit,
        ..row(
            "testdb",
            "1.2.3",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        )
    };
    assert_eq!(parse_rds_milestone(&at_limit_row)?.source_id(), at_limit);

    let over_limit = format!("{}é", "s".repeat(4095));
    let over_limit_row = RdsCalendarRow {
        source_id: &over_limit,
        ..row(
            "testdb",
            "1.2.3",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        )
    };
    assert_eq!(
        parse_rds_milestone(&over_limit_row),
        Err(LifecycleInputError::SourceIdTooLong)
    );
    Ok(())
}

#[test]
fn engine_and_version_byte_limits_are_enforced_before_ownership() -> Result<(), Box<dyn Error>> {
    let engine_at_limit = "a".repeat(MAX_ENGINE_ID_BYTES);
    assert_eq!(EngineId::parse(&engine_at_limit)?.as_str(), engine_at_limit);
    assert_eq!(
        EngineId::parse(&format!("{}a", engine_at_limit)),
        Err(LifecycleInputError::InvalidEngineId)
    );

    let patch_len = MAX_ENGINE_VERSION_BYTES - "8.4.".len();
    let version_at_limit = format!("8.4.{}", "7".repeat(patch_len));
    assert_eq!(version_at_limit.len(), MAX_ENGINE_VERSION_BYTES);
    assert_eq!(
        EngineVersion::parse("mysql", &version_at_limit)?.as_str(),
        version_at_limit
    );
    let version_over_limit = format!("8.4.{}", "7".repeat(patch_len + 1));
    assert_eq!(
        EngineVersion::parse("mysql", &version_over_limit),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    Ok(())
}

#[test]
fn ambiguous_and_malformed_versions_are_rejected() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        parse_rds_milestone(&row(
            "testdb",
            "1.x",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05"
        )),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    for version in ["8.4", "8.4.0"] {
        let milestone = parse_rds_milestone(&row(
            "mysql",
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ))
        .map_err(|error| format!("published MySQL key rejected: {error}"))?;
        assert_eq!(milestone.version().as_str(), version);
    }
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
    Ok(())
}

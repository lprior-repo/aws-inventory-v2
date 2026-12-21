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
fn rds_lifecycle_kinds_preserve_dates_after_success_and_reject_invalid_followup()
-> Result<(), Box<dyn Error>> {
    let supported = parse_rds_milestone(&row(
        "mysql",
        "8.4.0",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    assert_eq!(supported.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(supported.date(), parse_date("2031-04-05")?);

    for kind in [MilestoneKind::Deprecation, MilestoneKind::Block] {
        let valid_row = row("mysql", "8.4.0", kind, "2032-02-29");
        let lifecycle = parse_rds_milestone(&valid_row)?;
        assert_eq!(lifecycle.kind(), kind);
        assert_eq!(lifecycle.date(), parse_date("2032-02-29")?);
        assert_eq!(lifecycle.standard_support_end(), None);
        assert_eq!(lifecycle.extended_support_end(), None);

        let invalid_row = RdsCalendarRow {
            date: "2031-02-29",
            ..valid_row
        };
        assert_eq!(
            parse_rds_milestone(&invalid_row),
            Err(LifecycleInputError::InvalidDate),
            "invalid date remains rejected for {kind:?}"
        );
        assert_eq!(supported.kind(), MilestoneKind::StandardSupportEnd);
        assert_eq!(supported.date(), parse_date("2031-04-05")?);
    }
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
fn classifier_rejects_malformed_key_after_acceptance_without_a_partial_decision()
-> Result<(), Box<dyn Error>> {
    let accepted_date = parse_date("2031-04-05")?;
    let accepted = classify_milestone(
        "mysql",
        "8.4.0",
        Some(RdsMilestoneKind::StandardSupportEnd),
        Ok::<_, LifecycleInputError>(accepted_date),
    );
    assert!(matches!(&accepted, Ok(decision)
        if decision.key.engine() == "mysql"
            && decision.key.version() == "8.4.0"
            && decision.kind == RdsMilestoneKind::StandardSupportEnd
            && decision.date == accepted_date));

    let rejected = classify_milestone(
        "mysql",
        "8.4.0.1",
        Some(RdsMilestoneKind::ExtendedSupportEnd),
        Ok::<_, LifecycleInputError>(parse_date("2031-10-05")?),
    );
    assert_eq!(
        rejected,
        Err(MilestoneDecisionError::Key(KeyError::InvalidEngineVersion))
    );
    assert!(matches!(&accepted, Ok(decision)
        if decision.key.version() == "8.4.0"
            && decision.kind == RdsMilestoneKind::StandardSupportEnd
            && decision.date == accepted_date));
    Ok(())
}

#[test]
fn engine_specific_minor_and_major_forms_are_validated_exactly() -> Result<(), Box<dyn Error>> {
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
            "aurora-mysql",
            "3.04.0",
            "2031-04-05",
            MilestoneKind::StandardSupportEnd,
        ),
        (
            "mysql",
            "8.4.13.R5",
            "2031-04-05",
            MilestoneKind::StandardSupportEnd,
        ),
        (
            "mysql",
            "5.7.44-RDS.20240208.R2",
            "2031-10-05",
            MilestoneKind::ExtendedSupportEnd,
        ),
        (
            "aurora-postgresql",
            "13",
            "2026-02-28",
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
    for version in ["3.04.0", "3.04"] {
        assert_eq!(
            EngineVersion::parse("aurora-mysql", version)?.as_str(),
            version
        );
    }
    let limitless = EngineVersion::parse("aurora-postgresql", "16.11-limitless")?;
    assert_eq!(limitless.as_str(), "16.11-limitless");
    for (engine, version) in [
        ("mysql", "8.0.46-RDS.2026062"),
        ("mysql", "8.0.46-RDS.20260624.extra"),
        ("mysql", "8.4.13.R5.extra"),
        ("mysql", "5.7.44-RDS.20240208.R2.extra"),
        ("mysql", "8.0.46-rds.20260624"),
        ("mysql", "8.0.46-RDS.20260624-RDS.20261202"),
        ("mysql", "8.4.13.r5"),
        ("mysql", "8.4.13.R5.extra"),
        ("mysql", "5.7.44-RDS.20240208.R2.extra"),
        ("aurora-mysql", "3.004"),
        ("aurora-mysql", "3.004.0"),
        ("aurora-postgresql", "16.11-Limitless"),
        ("aurora-postgresql", "16.11-limitless-extra"),
        ("aurora-postgresql", "16.11.2-limitless"),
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
fn published_vendor_release_grammar_preserves_keys_and_rejects_bad_numeric_fields()
-> Result<(), Box<dyn Error>> {
    let accepted_rows = [
        ("aurora-mysql", "8.0.mysql_aurora.3.04.0"),
        ("oracle-se2", "12.1.0.2.v20"),
        ("db2-se", "11.5.9.0.sb00000000.r1"),
    ];
    for (engine, version) in accepted_rows {
        let milestone = parse_rds_milestone(&row(
            engine,
            version,
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
        ))?;
        assert_eq!(milestone.engine().as_str(), engine);
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(milestone.kind(), MilestoneKind::ExtendedSupportEnd);
        assert_eq!(milestone.date(), parse_date("2031-10-05")?);
    }

    for (engine, version) in [
        ("oracle-ee", "19.0.0.0.ru-2024-13.rur-2024-13.r1"),
        ("testdb", "1.2.3.4"),
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                engine,
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05",
            )),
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

use super::{
    Date, EngineVersion, Error, LifecycleInputError, MilestoneKind, Month, parse_rds_milestone, row,
};
use proptest::prelude::*;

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
    assert_eq!(
        good.extended_support_end(),
        Some(Date::from_calendar_date(2031, Month::October, 5)?)
    );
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
        ))
        .map(|milestone| milestone.kind()),
        Ok(MilestoneKind::Deprecation)
    );
}

#[test]
fn real_vendor_engine_ids_retain_exact_engine_and_version() -> Result<(), Box<dyn Error>> {
    for (engine, version) in [
        ("oracle", "19.0.0.0"),
        ("oracle-ee", "19.0.0.0"),
        ("oracle-se2", "21.0.0.0"),
        ("db2-se", "11.5"),
        ("db2-se", "11.5.9.0"),
        ("sqlserver-ee", "15.00"),
        ("sqlserver-se", "16.00"),
        ("sqlserver-ee", "15.00.4073.23.v1"),
        ("sqlserver-se", "16.00.4095.4.v1"),
        ("sqlserver-ex", "14.00.3401.7"),
        ("sqlserver-web", "15.00.4430.1.v1"),
        ("sqlserver-dev-ee", "16.00.4095.4.v1"),
        ("sqlserver-dev-ee", "16.00.4215.2.my_cev1"),
        ("sqlserver-dev-se", "16.00.4095.4.v1"),
        ("sqlserver-dev-se", "17.00.4075.5.cev-dev-se-ss2025-cu8"),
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
            Some(Date::from_calendar_date(2031, Month::October, 5)?)
        );
    }
    Ok(())
}

#[test]
fn documented_postgres_18_4_r2_version_and_neighbor_grammar_are_exact() -> Result<(), Box<dyn Error>>
{
    let release = parse_rds_milestone(&row(
        "postgres",
        "18.4-R2",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    let base_release = parse_rds_milestone(&row(
        "postgres",
        "18.4",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
    ))?;
    let expected_date = Date::from_calendar_date(2031, Month::April, 5)?;

    assert_eq!(release.engine().as_str(), "postgres");
    assert_eq!(release.version().as_str(), "18.4-R2");
    assert_eq!(
        release.version(),
        &EngineVersion::parse("postgres", "18.4-R2")?
    );
    assert_eq!(release.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(release.date(), expected_date);
    assert_eq!(release.standard_support_end(), Some(expected_date));
    assert_eq!(release.extended_support_end(), None);
    assert_ne!(release.version(), base_release.version());

    for version in [
        "18.4-r2",
        "18.4-R",
        "18.4-R02",
        "18.4-R2x",
        "18.4-R2.1",
        "18.04-R2",
    ] {
        assert_eq!(
            parse_rds_milestone(&row(
                "postgres",
                version,
                MilestoneKind::StandardSupportEnd,
                "2031-04-05"
            )),
            Err(LifecycleInputError::InvalidEngineVersion),
            "version {version:?}"
        );
    }
    Ok(())
}

#[test]
fn mysql_tied_major_and_patch_keys_remain_distinct_in_both_orders() -> Result<(), Box<dyn Error>> {
    for [first_version, second_version] in [["8.4", "8.4.0"], ["8.4.0", "8.4"]] {
        let first = parse_rds_milestone(&row(
            "mysql",
            first_version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ))?;
        let second = parse_rds_milestone(&row(
            "mysql",
            second_version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
        ))?;
        let expected_date = Date::from_calendar_date(2031, Month::April, 5)?;

        assert_eq!(first.engine().as_str(), "mysql");
        assert_eq!(first.version().as_str(), first_version);
        assert_eq!(second.engine().as_str(), "mysql");
        assert_eq!(second.version().as_str(), second_version);
        assert_eq!(first.date(), expected_date);
        assert_eq!(second.date(), expected_date);
        assert_eq!(first.kind(), MilestoneKind::StandardSupportEnd);
        assert_eq!(second.kind(), MilestoneKind::StandardSupportEnd);
        assert_ne!(first.version(), second.version());
        assert_ne!(first, second);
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
        ("custom-oracle-ee-cdb", "19.0..0"),
        ("db2-ce", "11.5.9"),
        ("db2-se", "11.5."),
        ("db2-se", "11.05"),
        ("sqlserver-ee", "15.00.4073.23.x1"),
        ("sqlserver-ee", "15.00.4073.23.V1"),
        ("sqlserver-ee", "15.00.4073.23.v"),
        ("sqlserver-se", "15.0a.4073.23"),
        ("sqlserver-ex", "15.00.4073.23.v1.1"),
        ("sqlserver-web", "15.00.4073.23.sb1"),
        ("sqlserver-se", "16.0"),
        ("sqlserver-se", "16.00."),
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
    assert_eq!(
        good.standard_support_end(),
        Some(Date::from_calendar_date(2031, Month::April, 5)?)
    );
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

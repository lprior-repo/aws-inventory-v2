use super::super::expected_rds_entry;
use super::{
    Date, LifecycleInputError, MilestoneKind, Month, PublishedRdsEntry, ReplayError,
    row_with_source,
};
use inventory_assessment::ops::maintenance_calendar::LifecycleSignal;
use inventory_assessment::ops::rds_lifecycle::{RdsCalendarRow, parse_rds_milestone};
use proptest::prelude::*;
use std::error::Error;

fn batch_calendar(rows: &[RdsCalendarRow<'_>]) -> Result<Vec<PublishedRdsEntry>, ReplayError> {
    let milestones = rows
        .iter()
        .map(|row| parse_rds_milestone(row).map_err(ReplayError::Input))
        .collect::<Result<Vec<_>, _>>()?;
    let signals = milestones
        .iter()
        .map(LifecycleSignal::Rds)
        .collect::<Vec<_>>();
    super::project_calendar(&signals)
}

fn entry(
    year: i32,
    month: Month,
    day: u8,
    kind: MilestoneKind,
    source_id: &str,
    version: &str,
) -> Result<PublishedRdsEntry, time::error::ComponentRange> {
    Ok(PublishedRdsEntry {
        date: Date::from_calendar_date(year, month, day)?,
        kind: inventory_assessment::ops::maintenance_calendar::CalendarSignalKind::RdsLifecycle(
            kind,
        ),
        source_id: source_id.to_owned(),
        engine: "aurora-mysql".to_owned(),
        version: version.to_owned(),
    })
}

#[test]
fn custom_oracle_displaced_release_tags_rollback_and_recover_through_adapter()
-> Result<(), Box<dyn Error>> {
    let accepted = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-04.rur-2024-04.r1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r1:standard",
    );
    let expected_standard = expected_rds_entry(
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        accepted.source_id,
        "custom-oracle-ee",
        accepted.version,
    );
    let mut published = Vec::new();

    assert_eq!(
        super::super::rds_adapter::consume_rds_row(&accepted, &mut published),
        Ok(())
    );
    assert_eq!(published, [expected_standard.clone()]);

    for (version, source_id) in [
        (
            "19.0.0.0.rur-2024-04.ru-2024-04.r1",
            "rds:custom-oracle-ee:swapped-ru-rur:extended",
        ),
        (
            "19.0.0.0.spb-1.ru-2024-04.r1",
            "rds:custom-oracle-ee:spb-before-ru:extended",
        ),
        (
            "19.0.0.0.mrp-2024-05.ru-2024-04.r1",
            "rds:custom-oracle-ee:mrp-before-ru:extended",
        ),
    ] {
        let malformed = row_with_source(
            "custom-oracle-ee",
            version,
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
            source_id,
        );
        assert_eq!(
            super::super::rds_adapter::consume_rds_row(&malformed, &mut published),
            Err(super::super::rds_adapter::RdsAdapterError::Input(
                LifecycleInputError::InvalidEngineVersion
            )),
            "misordered Oracle release tags {version:?}"
        );
        assert_eq!(published, [expected_standard.clone()]);
    }

    let recovery = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-05.rur-2024-05.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-05.rur-2024-05.r1:extended",
    );
    let expected_extended = expected_rds_entry(
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        recovery.source_id,
        "custom-oracle-ee",
        recovery.version,
    );
    assert_eq!(
        super::super::rds_adapter::consume_rds_row(&recovery, &mut published),
        Ok(())
    );
    assert_eq!(published, [expected_standard, expected_extended]);
    Ok(())
}

#[test]
fn oracle_short_cev_rejects_adjacent_long_key_and_recovers_consumer() -> Result<(), Box<dyn Error>>
{
    let accepted = row_with_source(
        "custom-oracle-ee",
        "19.0.0.ru-2024-04",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:custom-oracle-ee:19.0.0.ru-2024-04:standard",
    );
    let expected_accepted = expected_rds_entry(
        Date::from_calendar_date(2031, Month::April, 5)?,
        MilestoneKind::StandardSupportEnd,
        accepted.source_id,
        "custom-oracle-ee",
        accepted.version,
    );
    let mut published = Vec::new();
    assert_eq!(
        super::super::rds_adapter::consume_rds_row(&accepted, &mut published),
        Ok(())
    );
    assert_eq!(published, [expected_accepted.clone()]);

    let adjacent_inverse = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-04",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-04:extended",
    );
    assert_eq!(
        super::super::rds_adapter::consume_rds_row(&adjacent_inverse, &mut published),
        Err(super::super::rds_adapter::RdsAdapterError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(published, [expected_accepted.clone()]);

    let recovery = row_with_source(
        "custom-oracle-ee",
        "19.0.0.0.ru-2024-05.rur-2024-05.r1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "rds:custom-oracle-ee:19.0.0.0.ru-2024-05.rur-2024-05.r1:extended",
    );
    let expected_recovery = expected_rds_entry(
        Date::from_calendar_date(2031, Month::October, 5)?,
        MilestoneKind::ExtendedSupportEnd,
        recovery.source_id,
        "custom-oracle-ee",
        recovery.version,
    );
    assert_eq!(
        super::super::rds_adapter::consume_rds_row(&recovery, &mut published),
        Ok(())
    );
    assert_eq!(published, [expected_accepted, expected_recovery]);
    Ok(())
}

#[test]
fn aws_aurora_mysql_series_pairs_and_30501_replay_through_batch_calendar()
-> Result<(), Box<dyn Error>> {
    let compatible = [
        row_with_source(
            "aurora-mysql",
            "5.7.mysql_aurora.2.12.4",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "aurora:5.7",
        ),
        row_with_source(
            "aurora-mysql",
            "8.0.mysql_aurora.3.05.0.1",
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
            "aurora:8.0",
        ),
        row_with_source(
            "aurora-mysql",
            "8.4.mysql_aurora.8.4.7",
            MilestoneKind::StandardSupportEnd,
            "2032-04-05",
            "aurora:8.4",
        ),
    ];
    assert_eq!(
        batch_calendar(&compatible)?,
        vec![
            entry(
                2031,
                Month::April,
                5,
                MilestoneKind::StandardSupportEnd,
                "aurora:5.7",
                "5.7.mysql_aurora.2.12.4",
            )?,
            entry(
                2031,
                Month::October,
                5,
                MilestoneKind::ExtendedSupportEnd,
                "aurora:8.0",
                "8.0.mysql_aurora.3.05.0.1",
            )?,
            entry(
                2032,
                Month::April,
                5,
                MilestoneKind::StandardSupportEnd,
                "aurora:8.4",
                "8.4.mysql_aurora.8.4.7",
            )?,
        ]
    );

    for (outer, crossed) in [
        ("5.7", "5.7.mysql_aurora.3.05.0.1"),
        ("5.7", "5.7.mysql_aurora.8.4.7"),
        ("8.0", "8.0.mysql_aurora.2.12.4"),
        ("8.0", "8.0.mysql_aurora.8.4.7"),
        ("8.4", "8.4.mysql_aurora.2.12.4"),
        ("8.4", "8.4.mysql_aurora.3.05.0.1"),
    ] {
        let row = row_with_source(
            "aurora-mysql",
            crossed,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            outer,
        );
        assert_eq!(
            batch_calendar(&[row]),
            Err(ReplayError::Input(
                LifecycleInputError::InvalidEngineVersion
            )),
            "crossed AWS Aurora series {crossed:?}"
        );
    }

    let prior = row_with_source(
        "aurora-mysql",
        "5.7.mysql_aurora.2.12.4",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aurora:replay:prior",
    );
    let expected_prior = entry(
        2031,
        Month::April,
        5,
        MilestoneKind::StandardSupportEnd,
        "aurora:replay:prior",
        "5.7.mysql_aurora.2.12.4",
    )?;
    assert_eq!(batch_calendar(&[prior])?, vec![expected_prior.clone()]);

    let ambiguous = row_with_source(
        "aurora-mysql",
        "8.0.mysql_aurora.3.05.x.1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "aurora:replay:ambiguous",
    );
    assert_eq!(
        batch_calendar(&[prior, ambiguous]),
        Err(ReplayError::Input(
            LifecycleInputError::AmbiguousEngineVersion
        ))
    );
    assert_eq!(batch_calendar(&[prior])?, vec![expected_prior.clone()]);

    for (version, source_id) in [
        ("9.4.mysql_aurora.8.4.7", "aurora:replay:wrong-outer-major"),
        ("2.05.0.1", "aurora:replay:invalid-bare-near-miss"),
    ] {
        let invalid = row_with_source(
            "aurora-mysql",
            version,
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
            source_id,
        );
        assert_eq!(
            batch_calendar(&[prior, invalid]),
            Err(ReplayError::Input(
                LifecycleInputError::InvalidEngineVersion
            ))
        );
        assert_eq!(batch_calendar(&[prior])?, vec![expected_prior.clone()]);
    }

    let recovery = row_with_source(
        "aurora-mysql",
        "8.0.mysql_aurora.3.05.0.1",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "aurora:replay:recovery",
    );
    assert_eq!(
        batch_calendar(&[prior, recovery])?,
        vec![
            expected_prior,
            entry(
                2031,
                Month::October,
                5,
                MilestoneKind::ExtendedSupportEnd,
                "aurora:replay:recovery",
                "8.0.mysql_aurora.3.05.0.1",
            )?,
        ]
    );
    Ok(())
}

#[test]
fn legacy_aurora_key_rejects_then_adjacent_release_recovers_consumer() -> Result<(), Box<dyn Error>>
{
    let legacy = row_with_source(
        "aurora",
        "5.6.10a",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "rds:aurora:5.6.10a:standard",
    );
    let malformed = row_with_source(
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
    let expected_legacy = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::April, 5)?,
        kind: inventory_assessment::ops::maintenance_calendar::CalendarSignalKind::RdsLifecycle(
            MilestoneKind::StandardSupportEnd,
        ),
        source_id: "rds:aurora:5.6.10a:standard".to_owned(),
        engine: "aurora".to_owned(),
        version: "5.6.10a".to_owned(),
    };
    let expected_recovery = PublishedRdsEntry {
        date: Date::from_calendar_date(2031, Month::October, 5)?,
        kind: inventory_assessment::ops::maintenance_calendar::CalendarSignalKind::RdsLifecycle(
            MilestoneKind::ExtendedSupportEnd,
        ),
        source_id: "rds:aurora:5.6.10:extended".to_owned(),
        engine: "aurora".to_owned(),
        version: "5.6.10".to_owned(),
    };

    assert_eq!(batch_calendar(&[legacy])?, vec![expected_legacy.clone()]);
    assert_eq!(
        batch_calendar(&[legacy, malformed]),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(batch_calendar(&[legacy])?, vec![expected_legacy.clone()]);
    assert_eq!(
        batch_calendar(&[legacy, recovery])?,
        vec![expected_legacy, expected_recovery]
    );
    Ok(())
}

#[test]
fn aurora_mysql_21201_pair_accepts_and_21202_neighbors_reject() -> Result<(), Box<dyn Error>> {
    let accepted = [
        row_with_source(
            "aurora-mysql",
            "2.12.0.1",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "aurora:2.12:bare",
        ),
        row_with_source(
            "aurora-mysql",
            "5.7.mysql_aurora.2.12.0.1",
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "aurora:2.12:prefixed",
        ),
    ];
    assert_eq!(
        batch_calendar(&accepted)?,
        vec![
            entry(
                2031,
                Month::April,
                5,
                MilestoneKind::StandardSupportEnd,
                "aurora:2.12:bare",
                "2.12.0.1",
            )?,
            entry(
                2031,
                Month::April,
                5,
                MilestoneKind::StandardSupportEnd,
                "aurora:2.12:prefixed",
                "5.7.mysql_aurora.2.12.0.1",
            )?,
        ]
    );

    for (version, source_id) in [
        ("2.12.0.2", "aurora:2.12:bare-neighbor"),
        ("5.7.mysql_aurora.2.12.0.2", "aurora:2.12:prefixed-neighbor"),
    ] {
        let rejected = row_with_source(
            "aurora-mysql",
            version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            source_id,
        );
        assert_eq!(
            batch_calendar(&[rejected]),
            Err(ReplayError::Input(
                LifecycleInputError::InvalidEngineVersion
            )),
            "undocumented Aurora revision {version:?}"
        );
    }
    Ok(())
}

#[test]
fn aurora_mysql_bare_30501_and_tied_84_patches_replay_in_both_orders() -> Result<(), Box<dyn Error>>
{
    let bare = row_with_source(
        "aurora-mysql",
        "3.05.0.1",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aurora:bare:30501",
    );
    let patch_7 = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.7",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aurora:8.4:tied",
    );
    let patch_8 = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.8",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aurora:8.4:tied",
    );
    let padded_patch = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.07",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aurora:8.4:padded-patch",
    );
    let expected_pair = vec![
        entry(
            2031,
            Month::April,
            5,
            MilestoneKind::StandardSupportEnd,
            "aurora:8.4:tied",
            "8.4.mysql_aurora.8.4.7",
        )?,
        entry(
            2031,
            Month::April,
            5,
            MilestoneKind::StandardSupportEnd,
            "aurora:8.4:tied",
            "8.4.mysql_aurora.8.4.8",
        )?,
    ];
    let expected = vec![
        expected_pair[0].clone(),
        expected_pair[1].clone(),
        entry(
            2031,
            Month::April,
            5,
            MilestoneKind::StandardSupportEnd,
            "aurora:bare:30501",
            "3.05.0.1",
        )?,
    ];

    for (first, second, recovery_first, recovery_second) in [
        (patch_7, patch_8, patch_8, patch_7),
        (patch_8, patch_7, patch_7, patch_8),
    ] {
        assert_eq!(batch_calendar(&[first, second])?, expected_pair);
        assert_eq!(
            batch_calendar(&[first, padded_patch, second]),
            Err(ReplayError::Input(
                LifecycleInputError::InvalidEngineVersion
            ))
        );
        assert_eq!(
            batch_calendar(&[recovery_first, recovery_second])?,
            expected_pair
        );
    }

    assert_eq!(batch_calendar(&[bare, patch_7, patch_8])?, expected);
    assert_eq!(
        batch_calendar(&[bare, patch_7, padded_patch, patch_8]),
        Err(ReplayError::Input(
            LifecycleInputError::InvalidEngineVersion
        ))
    );
    assert_eq!(batch_calendar(&[bare, patch_8, patch_7])?, expected);
    Ok(())
}

#[test]
fn aurora_mysql_calendar_orders_by_date_then_source_id() -> Result<(), Box<dyn Error>> {
    let early = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.7",
        MilestoneKind::StandardSupportEnd,
        "2031-04-05",
        "aurora:z:early",
    );
    let tie_b = row_with_source(
        "aurora-mysql",
        "8.4.mysql_aurora.8.4.8",
        MilestoneKind::ExtendedSupportEnd,
        "2031-10-05",
        "aurora:a:tie",
    );
    let tie_a = row_with_source(
        "aurora-mysql",
        "3.05.0.1",
        MilestoneKind::StandardSupportEnd,
        "2031-10-05",
        "aurora:z:tie",
    );
    let late = row_with_source(
        "aurora-mysql",
        "5.7.mysql_aurora.2.12.4",
        MilestoneKind::StandardSupportEnd,
        "2032-04-05",
        "aurora:a:late",
    );

    let expected = vec![
        entry(
            2031,
            Month::April,
            5,
            MilestoneKind::StandardSupportEnd,
            "aurora:z:early",
            "8.4.mysql_aurora.8.4.7",
        )?,
        entry(
            2031,
            Month::October,
            5,
            MilestoneKind::ExtendedSupportEnd,
            "aurora:a:tie",
            "8.4.mysql_aurora.8.4.8",
        )?,
        entry(
            2031,
            Month::October,
            5,
            MilestoneKind::StandardSupportEnd,
            "aurora:z:tie",
            "3.05.0.1",
        )?,
        entry(
            2032,
            Month::April,
            5,
            MilestoneKind::StandardSupportEnd,
            "aurora:a:late",
            "5.7.mysql_aurora.2.12.4",
        )?,
    ];
    assert_eq!(batch_calendar(&[late, tie_b, early, tie_a])?, expected);
    assert_eq!(batch_calendar(&[tie_a, early, tie_b, late])?, expected);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA0_05_84),
        ..ProptestConfig::default()
    })]

    #[test]
    fn aurora_mysql_rejects_generated_cross_series_near_misses(
        outer_index in 0_usize..3,
        offset in 1_usize..3,
        inner_patch in 0_u8..100,
    ) {
        let outer = ["5.7", "8.0", "8.4"][outer_index];
        let inner_index = (outer_index + offset) % 3;
        let inner = ["2.12", "3.05", "8.4"][inner_index];
        let version = format!("{outer}.mysql_aurora.{inner}.{inner_patch}");
        let row = row_with_source(
            "aurora-mysql",
            &version,
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            "aurora:generated:near-miss",
        );

        prop_assert_eq!(
            batch_calendar(&[row]),
            Err(ReplayError::Input(LifecycleInputError::InvalidEngineVersion)),
            "crossed AWS Aurora series {:?}",
            version
        );
    }
}

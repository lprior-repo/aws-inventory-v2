#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::ops::calendar::{
    LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind,
};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use inventory_assessment::ops::lambda_lifecycle::{LambdaCalendarRow, parse_lambda_milestone};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuildError, CalendarSignalKind, CalendarTarget, LifecycleSignal, build_calendar_entries,
};
use inventory_assessment::ops::rds_lifecycle::{RdsCalendarRow, parse_rds_milestone};
use inventory_assessment::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use libfuzzer_sys::fuzz_target;

static MAX_SOURCE_ID: [u8; MAX_SOURCE_ID_BYTES] = [b'a'; MAX_SOURCE_ID_BYTES];
static OVERSIZED_SOURCE_ID: [u8; MAX_SOURCE_ID_BYTES + 1] = [b'a'; MAX_SOURCE_ID_BYTES + 1];
const MAX_AURORA_FUZZ_VERSION_BYTES: usize = 256;

fn calendar_components(text: &str) -> Option<(i32, u8, u8)> {
    let bytes = text.as_bytes();
    if bytes.len() != 10
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes
            .iter()
            .enumerate()
            .any(|(index, byte)| index != 4 && index != 7 && !byte.is_ascii_digit())
    {
        return None;
    }
    let (year, month, day) = (
        text.get(0..4)?.parse::<u16>().ok()?,
        text.get(5..7)?.parse::<u8>().ok()?,
        text.get(8..10)?.parse::<u8>().ok()?,
    );
    let leap_year = year % 400 == 0 || (year % 4 == 0 && year % 100 != 0);
    let month_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return None,
    };
    (day != 0 && day <= month_days).then_some((i32::from(year), month, day))
}

fn assert_aurora_calendar(
    signals: &[LifecycleSignal<'_>],
    expected_versions: &[&str],
    expected_date: (i32, u8, u8),
    expected_kind: MilestoneKind,
    expected_source_id: &str,
) -> Result<(), CalendarBuildError> {
    assert!(expected_versions.len() <= 2);
    let calendar = build_calendar_entries(&[], signals, &[], &[])?;
    assert_eq!(calendar.dated().len(), expected_versions.len());
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let mut seen = [false; 2];
    for entry in calendar.dated().iter() {
        let (year, month, day) = entry.date.to_calendar_date();
        assert_eq!((year, u8::from(month), day), expected_date);
        assert_eq!(entry.kind, CalendarSignalKind::RdsLifecycle(expected_kind));
        assert_eq!(entry.source_id, expected_source_id);
        let CalendarTarget::RdsEngine { engine, version } = &entry.target else {
            panic!("Aurora lifecycle entry lost its engine target");
        };
        assert_eq!(engine.as_str(), "aurora-mysql");
        let Some(index) = expected_versions
            .iter()
            .position(|expected| *expected == version.as_str())
        else {
            panic!("Aurora lifecycle entry changed its engine version");
        };
        let Some(visited) = seen.get_mut(index) else {
            panic!("Aurora pipeline oracle has too many versions");
        };
        assert!(!*visited);
        *visited = true;
    }
    assert!(
        expected_versions
            .iter()
            .enumerate()
            .all(|(index, _)| seen.get(index) == Some(&true))
    );
    Ok(())
}

fn aurora_series_pipeline_oracle() {
    let older = match parse_rds_milestone(&RdsCalendarRow {
        engine: "aurora-mysql",
        version: "8.4.mysql_aurora.8.4.7",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2032-04-05",
        source_id: "aurora:fuzz:series",
    }) {
        Ok(milestone) => milestone,
        Err(LifecycleInputError::Allocation) => return,
        Err(error) => panic!("known Aurora 8.4.7 key was rejected: {error:?}"),
    };
    let newer = match parse_rds_milestone(&RdsCalendarRow {
        engine: "aurora-mysql",
        version: "8.4.mysql_aurora.8.4.8",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2032-04-05",
        source_id: "aurora:fuzz:series",
    }) {
        Ok(milestone) => milestone,
        Err(LifecycleInputError::Allocation) => return,
        Err(error) => panic!("known Aurora 8.4.8 key was rejected: {error:?}"),
    };
    for milestone in [&older, &newer] {
        assert_eq!(milestone.engine().as_str(), "aurora-mysql");
        assert_eq!(milestone.kind(), MilestoneKind::StandardSupportEnd);
        assert_eq!(
            (
                milestone.date().year(),
                u8::from(milestone.date().month()),
                milestone.date().day()
            ),
            (2032, 4, 5)
        );
        assert_eq!(milestone.source_id(), "aurora:fuzz:series");
        assert_eq!(milestone.standard_support_end(), Some(milestone.date()));
        assert!(milestone.extended_support_end().is_none());
    }
    let signals = [LifecycleSignal::Rds(&older), LifecycleSignal::Rds(&newer)];
    match assert_aurora_calendar(
        &signals,
        &["8.4.mysql_aurora.8.4.7", "8.4.mysql_aurora.8.4.8"],
        (2032, 4, 5),
        MilestoneKind::StandardSupportEnd,
        "aurora:fuzz:series",
    ) {
        Ok(()) | Err(CalendarBuildError::Allocation) => {}
        Err(error) => panic!("Aurora calendar projection failed: {error:?}"),
    }
}

fn aurora_input_pipeline_oracle(version: &str) {
    let milestone = match parse_rds_milestone(&RdsCalendarRow {
        engine: "aurora-mysql",
        version,
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2028-02-29",
        source_id: "aurora:fuzz:input",
    }) {
        Ok(milestone) => milestone,
        Err(LifecycleInputError::Allocation) => return,
        Err(error) => {
            assert!(matches!(
                error,
                LifecycleInputError::AmbiguousEngineVersion
                    | LifecycleInputError::InvalidEngineVersion
            ));
            return;
        }
    };
    assert_eq!(milestone.engine().as_str(), "aurora-mysql");
    assert_eq!(milestone.version().as_str(), version);
    assert_eq!(milestone.kind(), MilestoneKind::ExtendedSupportEnd);
    assert_eq!(
        (
            milestone.date().year(),
            u8::from(milestone.date().month()),
            milestone.date().day()
        ),
        (2028, 2, 29)
    );
    assert_eq!(milestone.source_id(), "aurora:fuzz:input");
    assert_eq!(milestone.extended_support_end(), Some(milestone.date()));
    assert!(milestone.standard_support_end().is_none());
    let signals = [LifecycleSignal::Rds(&milestone)];
    match assert_aurora_calendar(
        &signals,
        &[version],
        (2028, 2, 29),
        MilestoneKind::ExtendedSupportEnd,
        "aurora:fuzz:input",
    ) {
        Ok(()) | Err(CalendarBuildError::Allocation) => {}
        Err(error) => panic!("Aurora calendar projection failed: {error:?}"),
    }
}

fuzz_target!(|bytes: &[u8]| {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    aurora_series_pipeline_oracle();
    if text.len() <= MAX_AURORA_FUZZ_VERSION_BYTES {
        aurora_input_pipeline_oracle(text);
    }
    let lambda = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2028-02-29",
        source_id: "lambda-runtime-calendar",
    });
    match lambda {
        Ok(row) => {
            assert_eq!(row.runtime().as_str(), "python3.13");
            assert_eq!(row.kind(), MilestoneKind::Deprecation);
            let date = row.date();
            assert_eq!(
                (date.year(), u8::from(date.month()), date.day()),
                (2028, 2, 29)
            );
            assert_eq!(row.source_id(), "lambda-runtime-calendar");
            assert_eq!(row.deprecation(), Some(row.date()));
            assert!(row.block().is_none());
        }
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("known Lambda calendar row was rejected: {error:?}"),
    }

    let runtime = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: text,
        kind: MilestoneKind::Block,
        date: "2028-02-29",
        source_id: "lambda-runtime-calendar",
    });
    match runtime {
        Ok(row) => {
            assert_eq!(row.runtime().as_str(), text);
            assert_eq!(row.kind(), MilestoneKind::Block);
            let date = row.date();
            assert_eq!(
                (date.year(), u8::from(date.month()), date.day()),
                (2028, 2, 29)
            );
            assert_eq!(row.block(), Some(row.date()));
            assert!(row.deprecation().is_none());
        }
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => assert_eq!(error, LifecycleInputError::UnsupportedRuntime),
    }

    let lambda_date = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: text,
        source_id: "lambda-runtime-calendar",
    });
    match (calendar_components(text), lambda_date) {
        (Some((year, month, day)), Ok(row)) => {
            let (actual_year, actual_month, actual_day) = row.date().to_calendar_date();
            assert_eq!(
                (actual_year, u8::from(actual_month), actual_day),
                (year, month, day)
            );
        }
        (Some(_), Err(LifecycleInputError::Allocation)) => {}
        (Some(_), Err(error)) => panic!("valid Lambda date was rejected: {error:?}"),
        (None, Err(error)) => assert_eq!(error, LifecycleInputError::InvalidDate),
        (None, Ok(row)) => panic!("invalid Lambda date was accepted: {:?}", row.date()),
    }

    let max_source_id = match std::str::from_utf8(&MAX_SOURCE_ID) {
        Ok(value) => value,
        Err(_) => panic!("bounded source fixture must be valid UTF-8"),
    };
    let oversized_source_id = match std::str::from_utf8(&OVERSIZED_SOURCE_ID) {
        Ok(value) => value,
        Err(_) => panic!("oversized source fixture must be valid UTF-8"),
    };
    let max_lambda = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2028-02-29",
        source_id: max_source_id,
    });
    match max_lambda {
        Ok(row) => assert_eq!(row.source_id(), max_source_id),
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("maximum-length Lambda source id was rejected: {error:?}"),
    }
    assert_eq!(
        parse_lambda_milestone(&LambdaCalendarRow {
            runtime: "python3.13",
            kind: MilestoneKind::Deprecation,
            date: "2028-02-29",
            source_id: oversized_source_id,
        })
        .err(),
        Some(LifecycleInputError::SourceIdTooLong)
    );
    assert_eq!(
        parse_lambda_milestone(&LambdaCalendarRow {
            runtime: "python3.13",
            kind: MilestoneKind::Deprecation,
            date: "invalid",
            source_id: "",
        })
        .err(),
        Some(LifecycleInputError::InvalidDate)
    );
    assert_eq!(
        parse_lambda_milestone(&LambdaCalendarRow {
            runtime: "python3.13",
            kind: MilestoneKind::Deprecation,
            date: "2028-02-29",
            source_id: "",
        })
        .err(),
        Some(LifecycleInputError::MissingSourceId)
    );
    assert_eq!(
        parse_lambda_milestone(&LambdaCalendarRow {
            runtime: "unknown-runtime",
            kind: MilestoneKind::StandardSupportEnd,
            date: "invalid",
            source_id: "",
        })
        .err(),
        Some(LifecycleInputError::UnsupportedRuntime)
    );
    assert_eq!(
        parse_lambda_milestone(&LambdaCalendarRow {
            runtime: "python3.13",
            kind: MilestoneKind::StandardSupportEnd,
            date: "invalid",
            source_id: "",
        })
        .err(),
        Some(LifecycleInputError::UnsupportedMilestoneKind)
    );
    let lambda_source = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2028-02-29",
        source_id: text,
    });
    match lambda_source {
        Ok(row) => {
            assert!(!text.is_empty());
            assert!(text.len() <= MAX_SOURCE_ID_BYTES);
            assert_eq!(row.source_id(), text);
        }
        Err(error) if text.is_empty() => {
            assert_eq!(error, LifecycleInputError::MissingSourceId);
        }
        Err(error) if text.len() > MAX_SOURCE_ID_BYTES => {
            assert_eq!(error, LifecycleInputError::SourceIdTooLong);
        }
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("valid Lambda provenance was rejected: {error:?}"),
    }

    let rds_84 = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2028-02-29",
        source_id: "rds-engine-calendar",
    });
    match rds_84 {
        Ok(row) => {
            assert_eq!(row.engine().as_str(), "mysql");
            assert_eq!(row.version().as_str(), "8.4");
            assert_eq!(row.kind(), MilestoneKind::StandardSupportEnd);
            let date = row.date();
            assert_eq!(
                (date.year(), u8::from(date.month()), date.day()),
                (2028, 2, 29)
            );
            assert_eq!(row.source_id(), "rds-engine-calendar");
            assert_eq!(row.standard_support_end(), Some(row.date()));
            assert!(row.extended_support_end().is_none());
        }
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("known RDS MySQL 8.4 key was rejected: {error:?}"),
    }
    let rds_840 = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2028-02-29",
        source_id: "rds-engine-calendar",
    });
    match rds_840 {
        Ok(row) => {
            assert_eq!(row.engine().as_str(), "mysql");
            assert_eq!(row.version().as_str(), "8.4.0");
            assert_ne!(row.version().as_str(), "8.4");
            assert_eq!(row.kind(), MilestoneKind::StandardSupportEnd);
            let date = row.date();
            assert_eq!(
                (date.year(), u8::from(date.month()), date.day()),
                (2028, 2, 29)
            );
            assert_eq!(row.source_id(), "rds-engine-calendar");
            assert_eq!(row.standard_support_end(), Some(row.date()));
            assert!(row.extended_support_end().is_none());
        }
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("known RDS MySQL 8.4.0 key was rejected: {error:?}"),
    }

    let malformed_rds_version = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4.0.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2028-02-29",
        source_id: "rds-engine-calendar",
    });
    assert_eq!(
        malformed_rds_version.err(),
        Some(LifecycleInputError::InvalidEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&RdsCalendarRow {
            engine: "mysql",
            version: "8.4.0.0",
            kind: MilestoneKind::Deprecation,
            date: "invalid",
            source_id: "",
        })
        .err(),
        Some(LifecycleInputError::InvalidEngineVersion)
    );
    let ambiguous_rds_version = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.x",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2028-02-29",
        source_id: "rds-engine-calendar",
    });
    assert_eq!(
        ambiguous_rds_version.err(),
        Some(LifecycleInputError::AmbiguousEngineVersion)
    );
    assert_eq!(
        parse_rds_milestone(&RdsCalendarRow {
            engine: "mysql",
            version: "8.4",
            kind: MilestoneKind::Deprecation,
            date: "invalid",
            source_id: "",
        })
        .err(),
        Some(LifecycleInputError::UnsupportedMilestoneKind)
    );
    let rds_version = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: text,
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2028-02-29",
        source_id: "rds-engine-calendar",
    });
    match rds_version {
        Ok(row) => {
            assert_eq!(row.engine().as_str(), "mysql");
            assert_eq!(row.version().as_str(), text);
            assert_eq!(row.kind(), MilestoneKind::ExtendedSupportEnd);
            let date = row.date();
            assert_eq!(
                (date.year(), u8::from(date.month()), date.day()),
                (2028, 2, 29)
            );
            assert_eq!(row.extended_support_end(), Some(row.date()));
            assert!(row.standard_support_end().is_none());
        }
        Err(error) => assert!(matches!(
            error,
            LifecycleInputError::AmbiguousEngineVersion
                | LifecycleInputError::InvalidEngineVersion
                | LifecycleInputError::Allocation
        )),
    }

    let rds_date = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: text,
        source_id: "rds-engine-calendar",
    });
    match (calendar_components(text), rds_date) {
        (Some((year, month, day)), Ok(row)) => {
            let (actual_year, actual_month, actual_day) = row.date().to_calendar_date();
            assert_eq!(
                (actual_year, u8::from(actual_month), actual_day),
                (year, month, day)
            );
        }
        (Some(_), Err(LifecycleInputError::Allocation)) => {}
        (Some(_), Err(error)) => panic!("valid RDS date was rejected: {error:?}"),
        (None, Err(error)) => assert_eq!(error, LifecycleInputError::InvalidDate),
        (None, Ok(row)) => panic!("invalid RDS date was accepted: {:?}", row.date()),
    }

    let max_rds = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2028-02-29",
        source_id: max_source_id,
    });
    match max_rds {
        Ok(row) => assert_eq!(row.source_id(), max_source_id),
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("maximum-length RDS source id was rejected: {error:?}"),
    }
    assert_eq!(
        parse_rds_milestone(&RdsCalendarRow {
            engine: "mysql",
            version: "8.4",
            kind: MilestoneKind::StandardSupportEnd,
            date: "2028-02-29",
            source_id: oversized_source_id,
        })
        .err(),
        Some(LifecycleInputError::SourceIdTooLong)
    );
    let rds_source = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2028-02-29",
        source_id: text,
    });
    match rds_source {
        Ok(row) => {
            assert!(!text.is_empty());
            assert!(text.len() <= MAX_SOURCE_ID_BYTES);
            assert_eq!(row.source_id(), text);
        }
        Err(error) if text.is_empty() => {
            assert_eq!(error, LifecycleInputError::MissingSourceId);
        }
        Err(error) if text.len() > MAX_SOURCE_ID_BYTES => {
            assert_eq!(error, LifecycleInputError::SourceIdTooLong);
        }
        Err(LifecycleInputError::Allocation) => {}
        Err(error) => panic!("valid RDS provenance was rejected: {error:?}"),
    }
    let version = parse_eks_milestone(&EksCalendarRow {
        version: text,
        standard_support_end: "2028-02-29",
        extended_support_end: None,
    });
    let canonical = text
        .strip_prefix("1.")
        .and_then(|digits| digits.parse::<u16>().ok())
        .filter(|minor| format!("1.{minor}") == text);
    assert_eq!(
        version.as_ref().ok().map(|row| row.version().minor()),
        canonical
    );
    if let Ok(row) = version {
        assert!(row.extended_end().is_none());
        assert_eq!(row.standard_end().date().day(), 29);
    }
    let notice = RetirementNoticeRecord {
        notice_id: "event",
        service: "eks",
        feature_version: "feature",
        resource: Some(text),
        effective: Some("2028-02-29"),
    };
    match parse_retirement_notice(&notice) {
        Ok(value) => {
            assert!(!text.trim().is_empty());
            assert_eq!(value.resource().map(|r| r.as_str()), Some(text));
            assert_eq!(value.effective().day(), 29);
        }
        Err(error) => {
            assert_eq!(error, RetirementInputError::IncompleteNotice);
            assert!(text.trim().is_empty());
        }
    }
    let dated = parse_retirement_notice(&RetirementNoticeRecord {
        resource: None,
        effective: Some(text),
        ..notice
    });
    if let Ok(row) = dated {
        assert!(row.resource().is_none());
        let (year, month, day) = row.effective().to_calendar_date();
        assert_eq!(format!("{year:04}-{:02}-{day:02}", u8::from(month)), text);
    }
});

use inventory_assessment::ops::calendar::{
    LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date,
};
use inventory_assessment::ops::certificate_expiry::{
    CertificateEvidenceError, CertificateExpiry, CertificateExpirySource, CertificateExpiryValue,
};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use inventory_assessment::ops::health_change::{
    HealthEventCategory, HealthEventStatus, HealthEvidenceError, ScheduledChange,
};
use inventory_assessment::ops::lambda_lifecycle::{
    LambdaCalendarRow, RuntimeId, parse_lambda_milestone,
};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarSignalKind, CalendarTarget, EksLifecycleSignal, LifecycleSignal, RejectedCause,
    UndatedCause, UndatedRetirementSignal, build_calendar_entries,
};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, parse_rds_milestone,
};
use inventory_assessment::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use inventory_core::inventory::{EpochMillis, Region};

fn try_event(source_id: &str, millis: i64) -> Result<ScheduledChange, HealthEvidenceError> {
    ScheduledChange::new(
        "arn:test:health:event".to_owned(),
        source_id.to_owned(),
        HealthEventStatus::Unknown,
        Some(Vec::new()),
        Region::parse("us-east-1").expect("valid test region"),
        EpochMillis::new(millis).expect("valid epoch millis"),
        Some(EpochMillis::new(millis + 3_600_000).expect("valid event end")),
    )
}

fn event(source_id: &str, millis: i64) -> ScheduledChange {
    try_event(source_id, millis).expect("valid scheduled change")
}

fn expiry(source_id: &str, value: CertificateExpiryValue) -> CertificateExpiry {
    CertificateExpiry::new(
        "cert-1".to_owned(),
        value,
        CertificateExpirySource::new(source_id.to_owned()).expect("valid certificate source"),
    )
    .expect("valid certificate")
}

#[test]
fn dated_signals_retain_instant_kind_source_and_target() {
    let change = event("health:e1", 1_933_156_800_125);
    let lambda = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: "lambda:python3.13:deprecation",
    })
    .expect("valid Lambda milestone");
    let rds = parse_rds_milestone(&RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:postgres:17.2:standard",
    })
    .expect("valid RDS milestone");
    let cert_instant = EpochMillis::new(1_933_156_800_125).expect("valid expiry instant");
    let cert = expiry(
        "acm:certificate:cert-1",
        CertificateExpiryValue::Known(cert_instant),
    );
    let retirement = parse_retirement_notice(&RetirementNoticeRecord {
        service: "test-service",
        feature_version: "test-v1",
        notice_id: "notice-1",
        effective: Some("2031-04-05"),
        resource: Some("resource-1"),
    })
    .expect("valid retirement notice");
    let lifecycle = [LifecycleSignal::Lambda(&lambda), LifecycleSignal::Rds(&rds)];
    let changes = [change];
    let expiries = [cert];
    let retirements = [retirement];

    let result = build_calendar_entries(&changes, &lifecycle, &expiries, &retirements);

    assert_eq!(result.dated.len(), 5);
    let health = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "health:e1")
        .expect("health entry");
    assert_eq!(
        health.date,
        parse_date("2031-04-05").expect("valid expected date")
    );
    assert_eq!(
        health.instant,
        Some(EpochMillis::new(1_933_156_800_125).expect("valid expected instant"))
    );
    assert_eq!(
        health.end_instant,
        Some(EpochMillis::new(1_933_160_400_125).expect("valid expected end instant"))
    );
    assert_eq!(
        health.kind,
        CalendarSignalKind::HealthChange {
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Unknown,
        }
    );
    if let CalendarTarget::HealthChange {
        event_arn,
        region,
        resources,
    } = &health.target
    {
        assert_eq!(*event_arn, "arn:test:health:event");
        assert_eq!(region.as_str(), "us-east-1");
        assert!(matches!(resources, Some(resources) if resources.is_empty()));
    } else {
        panic!("health target variant");
    }
    let lambda_entry = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "lambda:python3.13:deprecation")
        .expect("lambda entry");
    assert_eq!(
        lambda_entry.kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(lambda_entry.date, lambda.date());
    assert_eq!(lambda_entry.source_id, lambda.source_id());
    if let CalendarTarget::LambdaRuntime(runtime) = &lambda_entry.target {
        assert_eq!(*runtime, lambda.runtime());
    } else {
        panic!("lambda target variant");
    }
    let rds_entry = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "rds:postgres:17.2:standard")
        .expect("RDS entry");
    assert_eq!(
        rds_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(rds_entry.date, rds.date());
    assert_eq!(rds_entry.source_id, rds.source_id());
    if let CalendarTarget::RdsEngine { engine, version } = &rds_entry.target {
        assert_eq!(*engine, rds.engine());
        assert_eq!(*version, rds.version());
    } else {
        panic!("RDS target variant");
    }
    let certificate_entry = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "acm:certificate:cert-1")
        .expect("certificate entry");
    assert_eq!(
        certificate_entry.date,
        parse_date("2031-04-05").expect("valid certificate date")
    );
    assert_eq!(certificate_entry.instant, Some(cert_instant));
    assert_eq!(
        certificate_entry.kind,
        CalendarSignalKind::CertificateExpiry
    );
    assert_eq!(
        certificate_entry.target,
        CalendarTarget::Certificate("cert-1")
    );
    let retirement_entry = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "notice-1")
        .expect("retirement entry");
    assert_eq!(
        retirement_entry.date,
        parse_date("2031-04-05").expect("valid expected retirement date")
    );
    assert_eq!(retirement_entry.kind, CalendarSignalKind::Retirement);
    if let CalendarTarget::Retirement {
        service,
        feature_version,
        resource,
    } = &retirement_entry.target
    {
        assert_eq!(service.as_str(), "test-service");
        assert_eq!(feature_version.as_str(), "test-v1");
        assert_eq!(resource.map(|value| value.as_str()), Some("resource-1"));
    } else {
        panic!("retirement target variant");
    }
    assert!(result.undated.is_empty());
    assert!(result.rejected.is_empty());
}

#[test]
fn checked_constructors_reject_invalid_newtypes() {
    assert_eq!(
        RuntimeId::parse("runtime.unknown"),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
    assert_eq!(
        EngineId::parse("bad engine"),
        Err(LifecycleInputError::InvalidEngineId)
    );
    assert_eq!(
        EngineVersion::parse("postgres", "17.x"),
        Err(LifecycleInputError::AmbiguousEngineVersion)
    );
    assert_eq!(
        EngineVersion::parse("postgres", "17.0")
            .expect("postgres permits major.minor")
            .as_str(),
        "17.0"
    );
    assert_eq!(
        EngineVersion::parse("postgres", "17")
            .expect("published PostgreSQL major version is valid")
            .as_str(),
        "17"
    );
}

#[test]
fn lifecycle_parsers_reject_empty_and_oversized_source_ids() {
    let empty_lambda = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: "",
    });
    let empty_rds = parse_rds_milestone(&RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "",
    });
    assert!(empty_lambda.is_err());
    assert!(empty_rds.is_err());

    let oversized_source_id = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    let oversized_lambda = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: &oversized_source_id,
    });
    let oversized_rds = parse_rds_milestone(&RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: &oversized_source_id,
    });
    assert_eq!(oversized_lambda, Err(LifecycleInputError::SourceIdTooLong));
    assert_eq!(oversized_rds, Err(LifecycleInputError::SourceIdTooLong));
}

#[test]
fn unknown_expiry_after_success_is_separate_and_not_published() {
    let valid = expiry(
        "acm:known",
        CertificateExpiryValue::Known(EpochMillis::new(1_933_156_800_125).expect("valid expiry")),
    );
    let known = [valid];
    let successful = build_calendar_entries(&[], &[], &known, &[]);
    assert_eq!(successful.dated.len(), 1);
    assert!(successful.undated.is_empty());
    assert!(successful.rejected.is_empty());
    assert_eq!(successful.dated[0].source_id, "acm:known");
    let unknown = expiry("acm:unknown", CertificateExpiryValue::Unknown);

    let unknown_expiries = [unknown];
    let adverse = build_calendar_entries(&[], &[], &unknown_expiries, &[]);

    assert!(adverse.dated.is_empty());
    assert_eq!(adverse.undated.len(), 1);
    assert_eq!(adverse.undated[0].source_id, "acm:unknown");
    assert_eq!(adverse.undated[0].cause, UndatedCause::UnknownExpiry);
    assert!(adverse.rejected.is_empty());
    assert_eq!(
        adverse.undated[0].kind,
        CalendarSignalKind::CertificateExpiry
    );
}

#[test]
fn same_date_sources_are_both_retained_in_identity_order() {
    let changes = [
        event("health:b", 1_933_156_800_000),
        event("health:a", 1_933_156_800_000),
    ];

    let result = build_calendar_entries(&changes, &[], &[], &[]);

    assert_eq!(result.dated.len(), 2);
    assert_eq!(result.dated[0].source_id, "health:a");
    assert_eq!(result.dated[1].source_id, "health:b");
    assert_eq!(result.dated[0].date, result.dated[1].date);
    assert_eq!(result.dated[0].instant, result.dated[1].instant);
}

#[test]
fn tied_dated_signals_have_permutation_invariant_total_order() {
    let date = Some(parse_date("2031-04-05").expect("valid calendar date"));
    let first_order = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date,
            target: Some("runtime.z"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Deprecation,
            date,
            target: Some("runtime.z"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date,
            target: Some("runtime.a"),
        },
    ];
    let permuted = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date,
            target: Some("runtime.a"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date,
            target: Some("runtime.z"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Deprecation,
            date,
            target: Some("runtime.z"),
        },
    ];

    let expected = build_calendar_entries(&[], &first_order, &[], &[]);
    let actual = build_calendar_entries(&[], &permuted, &[], &[]);

    assert_eq!(expected.dated, actual.dated);
    assert_eq!(expected.dated.len(), 3);
    assert_eq!(
        expected.dated[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        expected.dated[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.z"))
    );
    assert_eq!(
        expected.dated[1].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.a"))
    );
    assert_eq!(
        expected.dated[2].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.z"))
    );
}

#[test]
fn tied_undated_signals_have_permutation_invariant_total_order() {
    let first_order = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime.z"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Deprecation,
            date: None,
            target: Some("runtime.z"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime.a"),
        },
    ];
    let permuted = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime.a"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime.z"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:same",
            kind: MilestoneKind::Deprecation,
            date: None,
            target: Some("runtime.z"),
        },
    ];

    let expected = build_calendar_entries(&[], &first_order, &[], &[]);
    let actual = build_calendar_entries(&[], &permuted, &[], &[]);

    assert_eq!(expected.undated, actual.undated);
    assert_eq!(expected.undated.len(), 3);
    assert_eq!(
        expected.undated[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(expected.undated[0].cause, UndatedCause::UnknownDate);
    assert_eq!(
        expected.undated[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.z"))
    );
    assert_eq!(
        expected.undated[1].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.a"))
    );
    assert_eq!(
        expected.undated[2].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.z"))
    );
}

#[test]
fn undated_lifecycle_signal_remains_distinguishable() {
    let lifecycle = [LifecycleSignal::Unknown {
        source_id: "lambda:unknown-date",
        kind: MilestoneKind::Block,
        date: None,
        target: Some("runtime.unknown"),
    }];

    let result = build_calendar_entries(&[], &lifecycle, &[], &[]);

    assert!(result.dated.is_empty());
    assert_eq!(result.undated.len(), 1);
    assert_eq!(result.undated[0].source_id, "lambda:unknown-date");
    assert_eq!(
        result.undated[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(result.undated[0].cause, UndatedCause::UnknownDate);
    assert_eq!(
        result.undated[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.unknown"))
    );
}

#[test]
fn parsed_lifecycle_repeat_then_rejection_has_no_stale_calendar() {
    let lambda = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: "lambda:repeat:python3.13",
    })
    .expect("valid Lambda milestone");
    let rds_row = RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:repeat:postgres:17.2",
    };
    let rds = parse_rds_milestone(&rds_row).expect("valid RDS milestone");
    let lifecycle = [LifecycleSignal::Lambda(&lambda), LifecycleSignal::Rds(&rds)];

    let first = build_calendar_entries(&[], &lifecycle, &[], &[]);
    let replay = parse_rds_milestone(&rds_row).expect("same RDS milestone on replay");
    let repeated_lifecycle = [
        LifecycleSignal::Lambda(&lambda),
        LifecycleSignal::Rds(&replay),
    ];
    let repeated = build_calendar_entries(&[], &repeated_lifecycle, &[], &[]);

    assert_eq!(first, repeated);
    assert_eq!(first.dated.len(), 2);
    assert_eq!(first.dated[0].source_id, "lambda:repeat:python3.13");
    assert_eq!(first.dated[1].source_id, "rds:repeat:postgres:17.2");
    assert_eq!(first.dated[0].date, lambda.date());
    assert_eq!(first.dated[1].date, rds.date());
    assert_eq!(first.dated[0].date, first.dated[1].date);
    assert_eq!(
        first.dated[0].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        first.dated[1].kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        first.dated[0].target,
        CalendarTarget::LambdaRuntime(lambda.runtime())
    );
    assert_eq!(
        first.dated[1].target,
        CalendarTarget::RdsEngine {
            engine: rds.engine(),
            version: rds.version(),
        }
    );

    let unknown = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "runtime.unknown",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-05",
        source_id: "lambda:unknown",
    });
    assert_eq!(unknown, Err(LifecycleInputError::UnsupportedRuntime));
    let ambiguous = parse_rds_milestone(&RdsCalendarRow {
        engine: "postgres",
        version: "17.x",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:ambiguous",
    });
    assert_eq!(ambiguous, Err(LifecycleInputError::AmbiguousEngineVersion));
    let unaffected = [LifecycleSignal::Lambda(&lambda)];
    let after_rejection = build_calendar_entries(&[], &unaffected, &[], &[]);
    assert_eq!(after_rejection.dated.len(), 1);
    assert_eq!(after_rejection.dated.first(), first.dated.first());
    assert_eq!(
        after_rejection.dated[0].source_id,
        "lambda:repeat:python3.13"
    );
    assert_eq!(after_rejection.dated[0].date.to_string(), "2031-04-05");
    assert!(after_rejection.undated.is_empty());
    assert!(after_rejection.rejected.is_empty());
    assert_eq!(replay.extended_support_end(), None);
    assert_eq!(
        build_calendar_entries(&[], &repeated_lifecycle, &[], &[]),
        first
    );
}

#[test]
fn parsed_lambda_replay_rejects_without_publishing_after_two_consumed_successes()
-> Result<(), Box<dyn std::error::Error>> {
    let accepted = LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Block,
        date: "2031-06-05",
        source_id: "lambda:replay:block",
    };
    let rejected = LambdaCalendarRow {
        runtime: "runtime.unknown",
        ..accepted
    };
    let mut published = Vec::new();
    let consume =
        |row: &LambdaCalendarRow<'_>, outputs: &mut Vec<_>| -> Result<(), LifecycleInputError> {
            let milestone = parse_lambda_milestone(row)?;
            let lifecycle = [LifecycleSignal::Lambda(&milestone)];
            let calendar = build_calendar_entries(&[], &lifecycle, &[], &[]);
            assert!(calendar.undated.is_empty());
            assert!(calendar.rejected.is_empty());
            assert_eq!(calendar.dated.len(), 1);
            for entry in calendar.dated {
                let runtime = match entry.target {
                    CalendarTarget::LambdaRuntime(runtime) => Some(runtime.as_str().to_owned()),
                    _ => None,
                };
                outputs.push((
                    entry.date,
                    entry.instant,
                    entry.end_instant,
                    entry.kind,
                    entry.source_id.to_owned(),
                    runtime,
                ));
            }
            Ok(())
        };
    let expected = (
        time::Date::from_calendar_date(2031, time::Month::June, 5)?,
        None,
        None,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Block),
        String::from("lambda:replay:block"),
        Some(String::from("python3.13")),
    );
    consume(&accepted, &mut published)?;
    assert_eq!(published, std::slice::from_ref(&expected));
    consume(&accepted, &mut published)?;
    let expected_pair = [expected.clone(), expected];
    assert_eq!(published, expected_pair);
    assert_eq!(
        consume(&rejected, &mut published),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
    assert_eq!(published, expected_pair);
    Ok(())
}

#[test]
fn invalid_rds_date_is_rejected_without_publishing_a_milestone() {
    let valid = parse_rds_milestone(&RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:postgres:17.2:valid",
    })
    .expect("valid RDS milestone");
    let invalid = parse_rds_milestone(&RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-02-30",
        source_id: "rds:postgres:17.2:invalid-date",
    });
    assert_eq!(invalid, Err(LifecycleInputError::InvalidDate));
    assert_eq!(
        valid.date(),
        parse_date("2031-04-05").expect("valid expected date")
    );
    assert_eq!(valid.source_id(), "rds:postgres:17.2:valid");
    assert_eq!(valid.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(valid.engine().as_str(), "postgres");
    assert_eq!(valid.version().as_str(), "17.2.0");
    let lifecycle = [LifecycleSignal::Rds(&valid)];

    let result = build_calendar_entries(&[], &lifecycle, &[], &[]);

    assert_eq!(result.dated.len(), 1);
    assert_eq!(result.dated[0].source_id, "rds:postgres:17.2:valid");
    assert_eq!(
        result.dated[0].date,
        parse_date("2031-04-05").expect("valid expected date")
    );
    assert_eq!(result.undated.len(), 0);
}

#[test]
fn eks_calendar_retains_both_published_support_dates_and_identity() {
    let milestone = parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-04-05",
        extended_support_end: Some("2031-10-05"),
    })
    .expect("valid EKS milestone");
    let signal = EksLifecycleSignal::new(&milestone, "eks:1.99").expect("valid EKS source");
    let lifecycle = [LifecycleSignal::Eks(&signal)];

    let result = build_calendar_entries(&[], &lifecycle, &[], &[]);

    assert_eq!(result.dated.len(), 2);
    assert!(result.undated.is_empty());
    assert_eq!(
        result.dated[0].date,
        milestone.standard_end().date().to_owned()
    );
    assert_eq!(result.dated[0].source_id, "eks:1.99");
    assert_eq!(
        result.dated[0].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        result.dated[0].target,
        CalendarTarget::EksVersion(milestone.version())
    );
    assert_eq!(
        result.dated[1].date,
        *milestone
            .extended_end()
            .expect("published extended support")
            .date()
    );
    assert_eq!(result.dated[1].source_id, "eks:1.99");
    assert_eq!(
        result.dated[1].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        result.dated[1].target,
        CalendarTarget::EksVersion(milestone.version())
    );

    let standard_only = parse_eks_milestone(&EksCalendarRow {
        version: "1.98",
        standard_support_end: "2031-04-05",
        extended_support_end: None,
    })
    .expect("valid standard-only EKS milestone");
    let standard_signal =
        EksLifecycleSignal::new(&standard_only, "eks:1.98").expect("valid EKS source");
    let standard_lifecycle = [LifecycleSignal::Eks(&standard_signal)];
    let result = build_calendar_entries(&[], &standard_lifecycle, &[], &[]);
    assert_eq!(result.dated.len(), 1);
    assert_eq!(result.dated[0].source_id, "eks:1.98");
    let [missing] = result.undated.as_ref() else {
        panic!("expected one unknown extended-support date");
    };
    assert_eq!(missing.source_id, "eks:1.98");
    assert_eq!(
        missing.kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        missing.target,
        CalendarTarget::EksVersion(standard_only.version())
    );
    assert_eq!(missing.cause, UndatedCause::UnknownDate);
    assert!(result.rejected.is_empty());
    assert_eq!(
        result.dated[0].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        result.dated[0].date,
        parse_date("2031-04-05").expect("standard support date")
    );
    assert!(matches!(
        EksLifecycleSignal::new(&milestone, ""),
        Err(LifecycleInputError::MissingSourceId)
    ));
    let oversized_source_id = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    assert!(matches!(
        EksLifecycleSignal::new(&milestone, &oversized_source_id),
        Err(LifecycleInputError::SourceIdTooLong)
    ));
}

#[test]
fn scheduled_change_utc_rollover_and_instant_bounds_are_preserved() {
    let rollover = [
        event("health:after-midnight", 86_400_000),
        event("health:before-midnight", 86_399_999),
    ];
    let result = build_calendar_entries(&rollover, &[], &[], &[]);

    assert_eq!(result.dated.len(), 2);
    assert_eq!(
        result.dated[0].date,
        parse_date("1970-01-01").expect("valid boundary date")
    );
    assert_eq!(result.dated[0].source_id, "health:before-midnight");
    assert_eq!(
        result.dated[0].instant,
        Some(EpochMillis::new(86_399_999).expect("valid before-midnight instant"))
    );
    assert_eq!(
        result.dated[1].date,
        parse_date("1970-01-02").expect("valid rollover date")
    );
    assert_eq!(result.dated[1].source_id, "health:after-midnight");
    assert_eq!(
        result.dated[1].instant,
        Some(EpochMillis::new(86_400_000).expect("valid after-midnight instant"))
    );

    let year_rollover = [
        event("health:after-year", 1_956_528_000_000),
        event("health:before-year", 1_956_527_999_999),
    ];
    let year_result = build_calendar_entries(&year_rollover, &[], &[], &[]);
    assert_eq!(year_result.dated.len(), 2);
    assert_eq!(year_result.dated[0].source_id, "health:before-year");
    assert_eq!(
        year_result.dated[0].date,
        parse_date("2031-12-31").expect("valid last date of year")
    );
    assert_eq!(year_result.dated[1].source_id, "health:after-year");
    assert_eq!(
        year_result.dated[1].date,
        parse_date("2032-01-01").expect("valid first date of year")
    );

    let last_representable = event("health:last-representable", 253_402_300_799_999);
    let successor = event("health:successor", 253_402_300_800_000);
    let bounded_changes = [last_representable, successor];
    let bounded = build_calendar_entries(&bounded_changes, &[], &[], &[]);
    assert_eq!(bounded.dated.len(), 1);
    assert_eq!(bounded.dated[0].source_id, "health:last-representable");
    assert_eq!(
        bounded.dated[0].date,
        parse_date("9999-12-31").expect("last supported date")
    );
    assert_eq!(bounded.undated.len(), 1);
    assert_eq!(bounded.undated[0].source_id, "health:successor");
    assert_eq!(
        bounded.undated[0].cause,
        UndatedCause::UnrepresentableInstant
    );
}

#[test]
fn calendar_retains_every_admitted_retirement_id() -> Result<(), Box<dyn std::error::Error>> {
    for size in [MAX_SOURCE_ID_BYTES, MAX_SOURCE_ID_BYTES + 1] {
        let id = "x".repeat(size);
        let record = RetirementNoticeRecord {
            service: "test-service",
            feature_version: "test-v1",
            notice_id: &id,
            effective: Some("2031-04-05"),
            resource: None,
        };
        let notices = [parse_retirement_notice(&record)?];
        let missing = RetirementNoticeRecord {
            effective: None,
            ..record
        };
        let signal = UndatedRetirementSignal::parse(&missing)?.ok_or("lost undated notice")?;
        let lifecycle = [LifecycleSignal::UndatedRetirement(&signal)];
        let result = build_calendar_entries(&[], &lifecycle, &[], &notices);
        let ([dated], [undated]) = (result.dated.as_ref(), result.undated.as_ref()) else {
            return Err("retirement evidence was dropped or duplicated".into());
        };
        assert_eq!(dated.source_id, id);
        assert_eq!(dated.date, parse_date("2031-04-05")?);
        assert_eq!(undated.source_id, id);
        assert_eq!(undated.cause, UndatedCause::UnknownDate);
        assert!(result.rejected.is_empty());
    }
    Ok(())
}

#[test]
fn undated_retirement_remains_distinguishable_and_malformed_is_rejected() {
    let dated_record = RetirementNoticeRecord {
        service: "test-service",
        feature_version: "test-v1",
        notice_id: "notice-dated",
        effective: Some("2031-04-05"),
        resource: Some("resource-1"),
    };
    let dated = parse_retirement_notice(&dated_record).expect("valid dated retirement");
    let dated_retirements = [dated];
    let successful = build_calendar_entries(&[], &[], &[], &dated_retirements);
    assert_eq!(successful.dated.len(), 1);
    assert!(successful.undated.is_empty());
    assert!(successful.rejected.is_empty());
    assert_eq!(successful.dated[0].source_id, "notice-dated");

    let record = RetirementNoticeRecord {
        service: "test-service",
        feature_version: "test-v1",
        notice_id: "notice-undated",
        effective: None,
        resource: Some("resource-1"),
    };
    let signal = UndatedRetirementSignal::parse(&record)
        .expect("well-formed undated retirement")
        .expect("missing effective date is retained as undated");
    let lifecycle = [LifecycleSignal::UndatedRetirement(&signal)];

    let result = build_calendar_entries(&[], &lifecycle, &[], &[]);

    assert!(result.dated.is_empty());
    assert_eq!(result.undated.len(), 1);
    assert!(result.rejected.is_empty());
    assert_eq!(result.undated[0].source_id, "notice-undated");
    assert_eq!(result.undated[0].cause, UndatedCause::UnknownDate);
    assert_eq!(result.undated[0].kind, CalendarSignalKind::Retirement);
    assert_eq!(
        result.undated[0].target,
        CalendarTarget::UndatedRetirement {
            service: "test-service",
            feature_version: "test-v1",
            resource: Some("resource-1"),
        }
    );

    let malformed = RetirementNoticeRecord {
        effective: Some("2031-02-30"),
        ..record
    };
    assert_eq!(
        UndatedRetirementSignal::parse(&malformed).unwrap_err(),
        RetirementInputError::Date(LifecycleInputError::InvalidDate)
    );
}

#[test]
fn lambda_block_rows_retain_both_runtime_targets_in_a_stable_order() {
    let first = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Block,
        date: "2031-06-05",
        source_id: "lambda:block:published",
    })
    .expect("valid Lambda block");
    let second = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "nodejs22.x",
        kind: MilestoneKind::Block,
        date: "2031-06-05",
        source_id: "lambda:block:published",
    })
    .expect("valid Lambda block");
    let forward = [
        LifecycleSignal::Lambda(&first),
        LifecycleSignal::Lambda(&second),
    ];
    let reverse = [
        LifecycleSignal::Lambda(&second),
        LifecycleSignal::Lambda(&first),
    ];

    let expected = build_calendar_entries(&[], &forward, &[], &[]);
    let actual = build_calendar_entries(&[], &reverse, &[], &[]);

    assert_eq!(expected, actual);
    assert_eq!(expected.dated.len(), 2);
    assert_eq!(expected.undated.len(), 0);
    assert_eq!(expected.dated[0].source_id, "lambda:block:published");
    assert_eq!(expected.dated[1].source_id, "lambda:block:published");
    assert_eq!(expected.dated[0].date, first.date());
    assert_eq!(expected.dated[1].date, second.date());
    assert_eq!(
        expected.dated[0].date,
        parse_date("2031-06-05").expect("published Lambda block date")
    );
    assert_eq!(
        expected.dated[1].date,
        parse_date("2031-06-05").expect("published Lambda block date")
    );
    assert_eq!(
        expected.dated[0].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        expected.dated[1].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        expected.dated[0].target,
        CalendarTarget::LambdaRuntime(second.runtime())
    );
    assert_eq!(
        expected.dated[1].target,
        CalendarTarget::LambdaRuntime(first.runtime())
    );
}

#[test]
fn rds_tied_versions_are_both_retained_without_key_merging() {
    let major = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:mysql:8.4-family",
    })
    .expect("valid MySQL major version");
    let patch = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:mysql:8.4-family",
    })
    .expect("valid MySQL patch version");
    let forward = [LifecycleSignal::Rds(&patch), LifecycleSignal::Rds(&major)];
    let reverse = [LifecycleSignal::Rds(&major), LifecycleSignal::Rds(&patch)];

    let expected = build_calendar_entries(&[], &forward, &[], &[]);
    let actual = build_calendar_entries(&[], &reverse, &[], &[]);

    assert_eq!(expected, actual);
    assert_eq!(expected.dated.len(), 2);
    assert_eq!(expected.undated.len(), 0);
    assert_eq!(expected.dated[0].date, major.date());
    assert_eq!(expected.dated[1].date, patch.date());
    assert_eq!(
        expected.dated[0].date,
        parse_date("2031-04-05").expect("tied RDS milestone date")
    );
    assert_eq!(
        expected.dated[1].date,
        parse_date("2031-04-05").expect("tied RDS milestone date")
    );
    assert_eq!(
        expected.dated[0].kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        expected.dated[1].kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        expected.dated[0].target,
        CalendarTarget::RdsEngine {
            engine: major.engine(),
            version: major.version(),
        }
    );
    assert_eq!(
        expected.dated[1].target,
        CalendarTarget::RdsEngine {
            engine: patch.engine(),
            version: patch.version(),
        }
    );
}

#[test]
fn invalid_source_identity_is_rejected_after_a_successful_consuming_build() {
    let valid = event("health:valid", 1_933_156_800_125);
    let valid_changes = [valid];
    let successful = build_calendar_entries(&valid_changes, &[], &[], &[]);
    assert_eq!(successful.dated.len(), 1);
    assert!(successful.undated.is_empty());
    assert!(successful.rejected.is_empty());
    assert_eq!(successful.dated[0].source_id, "health:valid");

    let oversized_source_id = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    assert_eq!(
        try_event("", 1_933_156_800_125),
        Err(HealthEvidenceError::InvalidSource)
    );
    assert_eq!(
        try_event(&oversized_source_id, 1_933_156_800_125),
        Err(HealthEvidenceError::InvalidSource)
    );
    assert_eq!(
        CertificateExpirySource::new(String::new()),
        Err(CertificateEvidenceError::EmptySource)
    );
    let invalid_lifecycle =
        ["", oversized_source_id.as_str()].map(|source_id| LifecycleSignal::Unknown {
            source_id,
            kind: MilestoneKind::Block,
            date: Some(parse_date("2031-04-05").expect("valid unknown date")),
            target: Some("runtime.unknown"),
        });
    let adverse = build_calendar_entries(&[], &invalid_lifecycle, &[], &[]);
    assert!(adverse.dated.is_empty());
    assert!(adverse.undated.is_empty());
    assert_eq!(adverse.rejected.len(), 2);
    for (source, cause) in [
        ("", RejectedCause::MissingSourceId),
        (oversized_source_id.as_str(), RejectedCause::SourceIdTooLong),
    ] {
        assert!(adverse.rejected.iter().any(|signal| {
            signal.source_id == source
                && signal.cause == cause
                && signal.kind == CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
        }));
    }
}

#[test]
fn missing_expiry_is_distinct_from_an_unrepresentable_instant() {
    let missing = expiry("acm:missing", CertificateExpiryValue::Unknown);
    let outside_calendar_range = expiry(
        "acm:outside-range",
        CertificateExpiryValue::Known(EpochMillis::new(i64::MAX).expect("nonnegative epoch")),
    );
    let expiries = [missing, outside_calendar_range];

    let result = build_calendar_entries(&[], &[], &expiries, &[]);

    assert_eq!(result.dated.len(), 0);
    assert_eq!(result.undated.len(), 2);
    let missing = result
        .undated
        .iter()
        .find(|entry| entry.source_id == "acm:missing")
        .expect("missing instant signal");
    assert_eq!(missing.cause, UndatedCause::UnknownExpiry);
    assert_eq!(missing.target, CalendarTarget::Certificate("cert-1"));
    let outside_range = result
        .undated
        .iter()
        .find(|entry| entry.source_id == "acm:outside-range")
        .expect("unrepresentable instant signal");
    assert_eq!(outside_range.cause, UndatedCause::UnrepresentableInstant);
    assert_eq!(
        outside_range.instant,
        Some(EpochMillis::new(i64::MAX).expect("outside calendar range"))
    );
}

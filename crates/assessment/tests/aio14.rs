use inventory_assessment::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
use inventory_assessment::ops::certificate_expiry::{
    CertificateExpiry, CertificateExpirySource, CertificateExpiryStatus,
};
use inventory_assessment::ops::health_change::{
    HealthEventCategory, HealthEventStatus, ScheduledChange,
};
use inventory_assessment::ops::lambda_lifecycle::{LambdaMilestone, RuntimeId};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarSignalKind, CalendarTarget, LifecycleSignal, UndatedCause, build_calendar_entries,
};
use inventory_assessment::ops::rds_lifecycle::{EngineId, EngineVersion, RdsMilestone};
use inventory_assessment::ops::service_retirement::{
    RetirementNoticeRecord, parse_retirement_notice,
};
use inventory_core::inventory::{EpochMillis, Region};

fn event(source_id: &str, millis: i64) -> ScheduledChange {
    ScheduledChange {
        event_arn: source_id.to_owned(),
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        affected_resources: Vec::new(),
        region: Region::parse("us-east-1").expect("valid test region"),
        start: EpochMillis::new(millis).expect("valid epoch millis"),
        end: EpochMillis::new(millis + 3_600_000).expect("valid event end"),
    }
}

fn expiry(
    source_id: &str,
    not_after: Option<EpochMillis>,
    status: CertificateExpiryStatus,
) -> CertificateExpiry {
    CertificateExpiry {
        certificate_id: "cert-1".to_owned(),
        not_after,
        status,
        source: CertificateExpirySource {
            source_id: source_id.to_owned(),
        },
    }
}

#[test]
fn dated_signals_retain_instant_kind_source_and_target() {
    let change = event("health:e1", 1_933_156_800_125);
    let lambda = LambdaMilestone {
        runtime: RuntimeId("python3.test".to_owned()),
        kind: MilestoneKind::Deprecation,
        date: parse_date("2031-04-05").expect("valid test date"),
        source_id: "lambda:python3.test:deprecation".to_owned(),
    };
    let rds = RdsMilestone {
        engine: EngineId("postgres".to_owned()),
        version: EngineVersion {
            major: 17,
            minor: 2,
            patch: 0,
        },
        kind: MilestoneKind::StandardSupportEnd,
        date: parse_date("2031-04-05").expect("valid test date"),
        source_id: "rds:postgres:17.2:standard".to_owned(),
    };
    let cert_instant = EpochMillis::new(1_933_156_800_125).expect("valid expiry instant");
    let cert = expiry(
        "acm:certificate:cert-1",
        Some(cert_instant),
        CertificateExpiryStatus::Known,
    );
    let retirement = parse_retirement_notice(&RetirementNoticeRecord {
        service: "test-service",
        feature_version: "test-v1",
        notice_id: "notice-1",
        effective_date: Some("2031-04-05"),
        resource: Some("resource-1"),
    })
    .expect("valid retirement notice");
    let lifecycle = [LifecycleSignal::Lambda(&lambda), LifecycleSignal::Rds(&rds)];
    let changes = [change];
    let expiries = [cert];
    let retirements = [retirement];

    let result = build_calendar_entries(&changes, &lifecycle, &expiries, &retirements);

    assert_eq!(result.dated.len(), 4);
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
        health.kind,
        CalendarSignalKind::HealthChange {
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
        }
    );
    if let CalendarTarget::HealthChange { region, resources } = &health.target {
        assert_eq!(region.as_str(), "us-east-1");
        assert!(resources.is_empty());
    } else {
        panic!("health target variant");
    }
    let lambda_entry = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "lambda:python3.test:deprecation")
        .expect("lambda entry");
    assert_eq!(
        lambda_entry.kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Deprecation)
    );
    if let CalendarTarget::LambdaRuntime(runtime) = &lambda_entry.target {
        assert_eq!(runtime.as_str(), "python3.test");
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
    if let CalendarTarget::RdsEngine { engine, version } = &rds_entry.target {
        assert_eq!(engine.as_str(), "postgres");
        assert_eq!(
            *version,
            EngineVersion {
                major: 17,
                minor: 2,
                patch: 0
            }
        );
    } else {
        panic!("RDS target variant");
    }
    let retirement_entry = result
        .dated
        .iter()
        .find(|entry| entry.source_id == "notice-1")
        .expect("retirement entry");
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
}

#[test]
fn unknown_expiry_after_success_is_separate_and_not_published() {
    let valid = expiry(
        "acm:known",
        Some(EpochMillis::new(1_933_156_800_125).expect("valid expiry")),
        CertificateExpiryStatus::Known,
    );
    let known = [valid];
    let successful = build_calendar_entries(&[], &[], &known, &[]);
    assert_eq!(successful.dated.len(), 1);
    let unknown = expiry("acm:unknown", None, CertificateExpiryStatus::UnknownExpiry);

    let unknown_expiries = [unknown];
    let adverse = build_calendar_entries(&[], &[], &unknown_expiries, &[]);

    assert!(adverse.dated.is_empty());
    assert_eq!(adverse.undated.len(), 1);
    assert_eq!(adverse.undated[0].source_id, "acm:unknown");
    assert_eq!(adverse.undated[0].cause, UndatedCause::UnknownExpiry);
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
fn malformed_lifecycle_date_is_rejected_before_calendar_construction() {
    assert_eq!(
        parse_date("2031-02-30"),
        Err(LifecycleInputError::InvalidDate)
    );
}

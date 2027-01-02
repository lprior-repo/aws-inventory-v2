#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "aio14/conservation.rs"]
mod conservation;

#[path = "aio14/boundary.rs"]
mod boundary;
#[path = "aio14/rds_adapter.rs"]
mod rds_adapter;

#[path = "aio14/aggregate.rs"]
mod aggregate;
#[path = "aio14/retirement.rs"]
mod retirement;

use rds_adapter::{RdsAdapterError, RdsCalendarEntry, RdsCalendarTarget, consume_rds_row};

#[path = "aio14/limit.rs"]
mod limit;

use inventory_assessment::ops::calendar::{
    LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date,
};
use inventory_assessment::ops::certificate_expiry::{
    CertificateEvidence, CertificateExpiry, CertificateExpirySource, parse_certificate_expiry,
};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use inventory_assessment::ops::health_change::{
    HealthEventCategory, HealthEventDelivery, HealthEventPage, HealthEventStatus,
    HealthEvidenceError, HealthStatusCode, ScheduledChange, ScheduledChangeInput,
};
use inventory_assessment::ops::lambda_lifecycle::{
    LambdaCalendarRow, RuntimeId, parse_lambda_milestone,
};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuildError, CalendarSignalKind, CalendarTarget, EksLifecycleSignal, LifecycleSignal,
    MAX_CALENDAR_ENTRIES, MAX_HEALTH_KEY_BYTES, UndatedCause, build_calendar_entries,
};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, parse_rds_milestone,
};
use inventory_assessment::ops::service_retirement::{
    RetirementNotice, RetirementNoticeRecord, parse_retirement_notice,
};
use inventory_core::inventory::{EpochMillis, Region};

const HEALTH_ARN: &str = "arn:aws:health:us-east-1::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/AWS_EC2_SYSTEM_MAINTENANCE_EVENT_123";

fn try_event(source_id: &str, millis: i64) -> Result<ScheduledChange, HealthEvidenceError> {
    ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: source_id.to_owned(),
        status: HealthEventStatus::Unknown,
        affected_resources: Some(Vec::new()),
        region: Region::parse("us-east-1").expect("valid test region"),
        start: EpochMillis::new(millis).expect("valid epoch millis"),
        end: Some(EpochMillis::new(millis + 3_600_000).expect("valid event end")),
    })
}

fn event(source_id: &str, millis: i64) -> ScheduledChange {
    try_event(source_id, millis).expect("valid scheduled change")
}

fn expiry(source_id: &str, not_after: Option<&str>) -> CertificateExpiry {
    parse_certificate_expiry(CertificateEvidence {
        certificate_id: "cert-1".to_owned(),
        not_after: not_after.map(str::to_owned),
        source: CertificateExpirySource::new(source_id.to_owned())
            .expect("valid certificate source"),
    })
    .expect("valid certificate")
}

fn calendar<'a>(
    changes: &'a [ScheduledChange],
    lifecycle: &'a [LifecycleSignal<'a>],
    expiries: &'a [CertificateExpiry],
    retirements: &'a [RetirementNotice],
) -> inventory_assessment::ops::maintenance_calendar::CalendarBuild<'a> {
    build_calendar_entries(changes, lifecycle, expiries, retirements)
        .expect("valid calendar inputs are within the configured bound")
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
    let cert_instant = EpochMillis::new(1_933_156_800_125).expect("valid expiry");
    let cert = expiry("acm:certificate:cert-1", Some("2031-04-05T12:00:00.125Z"));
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
    let result = calendar(&changes, &lifecycle, &expiries, &retirements);
    let date = parse_date("2031-04-05").expect("valid expected date");

    assert_eq!(result.dated().len(), 5);
    assert!(result.undated().is_empty());
    assert!(result.rejected().is_empty());
    let health = result
        .dated()
        .iter()
        .find(|entry| entry.source_id == "health:e1")
        .expect("health entry");
    assert_eq!(health.date, date);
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
            delivery: Default::default(),
        }
    );
    if let CalendarTarget::HealthChange {
        event_arn,
        region,
        resources,
    } = &health.target
    {
        assert_eq!(*event_arn, HEALTH_ARN);
        assert_eq!(region.as_str(), "us-east-1");
        assert!(matches!(resources, Some(present_resources) if present_resources.is_empty()));
    } else {
        panic!("health target variant");
    }

    let lambda_entry = result
        .dated()
        .iter()
        .find(|entry| entry.source_id == lambda.source_id())
        .expect("Lambda entry");
    assert_eq!(lambda_entry.date, lambda.date());
    assert_eq!(
        lambda_entry.kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        lambda_entry.target,
        CalendarTarget::LambdaRuntime(lambda.runtime())
    );

    let rds_entry = result
        .dated()
        .iter()
        .find(|entry| entry.source_id == rds.source_id())
        .expect("RDS entry");
    assert_eq!(rds_entry.date, rds.date());
    assert_eq!(rds_entry.source_id, rds.source_id());
    assert_eq!(
        rds_entry.kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    if let CalendarTarget::RdsEngine { engine, version } = &rds_entry.target {
        assert_eq!(*engine, rds.engine());
        assert_eq!(*version, rds.version());
    } else {
        panic!("RDS target variant");
    }

    let certificate_entry = result
        .dated()
        .iter()
        .find(|entry| entry.source_id == "acm:certificate:cert-1")
        .expect("certificate entry");
    assert_eq!(certificate_entry.date, date);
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
        .dated()
        .iter()
        .find(|entry| entry.source_id == "notice-1")
        .expect("retirement entry");
    assert_eq!(retirement_entry.date, date);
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
    use inventory_assessment::ops::maintenance_calendar::{CalendarBuild, RejectedCause};

    use inventory_assessment::ops::maintenance_calendar::{
        CalendarBuildError, MAX_UNKNOWN_KEY_BYTES,
    };

    let known = [expiry("acm:known", Some("2031-04-05T12:00:00.125Z"))];
    let unknown = [expiry("acm:unknown", None)];
    let mixed_expiries = [
        expiry("acm:mixed", Some("2031-04-07T12:00:00.125Z")),
        expiry("acm:mixed-unknown", None),
    ];
    let rejected = [LifecycleSignal::Unknown {
        source_id: "",
        kind: MilestoneKind::Block,
        date: None,
        target: Some("runtime:rejected"),
    }];
    let recovered = [expiry("acm:recovered", Some("2031-04-06T00:00:00Z"))];
    let over_limit = "x".repeat(MAX_UNKNOWN_KEY_BYTES);
    let refused = [
        LifecycleSignal::Unknown {
            source_id: "lambda:uncommitted",
            kind: MilestoneKind::Block,
            date: Some(parse_date("2031-04-09").expect("valid prefix day")),
            target: Some("runtime:uncommitted"),
        },
        LifecycleSignal::Unknown {
            source_id: "lambda:budget",
            kind: MilestoneKind::Deprecation,
            date: None,
            target: Some(&over_limit),
        },
    ];
    let prefix = calendar(&[], &refused[..1], &[], &[]);
    let [candidate] = prefix.dated() else {
        panic!("expected the valid prefix to be independently publishable");
    };
    assert_eq!(candidate.source_id, "lambda:uncommitted");
    assert!(prefix.undated().is_empty());
    assert!(prefix.rejected().is_empty());
    let mut current = CalendarBuild::default();
    for _ in 0..2 {
        current
            .replace(&[], &[], &known, &[])
            .expect("known certificate");
        assert_eq!(current.dated().len(), 1);
        assert!(current.undated().is_empty());
        assert!(current.rejected().is_empty());
        assert_eq!(current.dated()[0].source_id, "acm:known");
        assert_eq!(
            current.dated()[0].date,
            parse_date("2031-04-05").expect("known day")
        );
    }
    current
        .replace(&[], &rejected, &mixed_expiries, &[])
        .expect("mixed calendar replacement");
    assert_eq!(current.dated().len(), 1);
    assert_eq!(current.dated()[0].source_id, "acm:mixed");
    assert_eq!(
        current.dated()[0].date,
        parse_date("2031-04-07").expect("mixed day")
    );
    assert_eq!(
        current.dated()[0].kind,
        CalendarSignalKind::CertificateExpiry
    );
    assert_eq!(
        current.dated()[0].target,
        CalendarTarget::Certificate("cert-1")
    );
    assert_eq!(current.undated().len(), 1);
    assert_eq!(current.undated()[0].source_id, "acm:mixed-unknown");
    assert_eq!(current.undated()[0].cause, UndatedCause::UnknownExpiry);
    assert_eq!(
        current.undated()[0].kind,
        CalendarSignalKind::CertificateExpiry
    );
    assert_eq!(
        current.undated()[0].target,
        CalendarTarget::Certificate("cert-1")
    );
    assert_eq!(current.undated()[0].instant, None);
    assert_eq!(current.undated()[0].end_instant, None);
    assert_eq!(current.rejected().len(), 1);
    assert_eq!(current.rejected()[0].cause, RejectedCause::MissingSourceId);
    assert_eq!(current.rejected()[0].source_id, "");
    assert_eq!(
        current.rejected()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        current.rejected()[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime:rejected"))
    );
    let previous = current.clone();

    assert_eq!(
        current.replace(&[], &refused, &known, &[]),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_UNKNOWN_KEY_BYTES
        })
    );
    assert_eq!(current.dated(), previous.dated());
    assert_eq!(current.undated(), previous.undated());
    assert_eq!(current.rejected(), previous.rejected());

    current
        .replace(&[], &[], &unknown, &[])
        .expect("unknown-only replacement");
    assert!(current.dated().is_empty());
    assert!(current.rejected().is_empty());
    assert_eq!(
        current.undated(),
        &[
            inventory_assessment::ops::maintenance_calendar::UndatedSignal {
                source_id: "acm:unknown",
                cause: UndatedCause::UnknownExpiry,
                kind: CalendarSignalKind::CertificateExpiry,
                target: CalendarTarget::Certificate("cert-1"),
                instant: None,
                end_instant: None,
            }
        ]
    );

    current
        .replace(&[], &[], &recovered, &[])
        .expect("certificate recovery");
    assert!(current.undated().is_empty());
    assert!(current.rejected().is_empty());
    assert_eq!(current.dated().len(), 1);
    assert_eq!(current.dated()[0].source_id, "acm:recovered");
    assert_eq!(
        current.dated()[0].date,
        parse_date("2031-04-06").expect("recovery day")
    );
    assert_eq!(
        current.dated()[0].kind,
        CalendarSignalKind::CertificateExpiry
    );
    assert_eq!(
        current.dated()[0].target,
        CalendarTarget::Certificate("cert-1")
    );
}

#[test]
fn missing_source_rejections_keep_both_targets_in_stable_order() {
    use inventory_assessment::ops::maintenance_calendar::RejectedCause;
    let unknown = |target| LifecycleSignal::Unknown {
        source_id: "",
        kind: MilestoneKind::Block,
        date: None,
        target: Some(target),
    };
    for targets in [["runtime.z", "runtime.a"], ["runtime.a", "runtime.z"]] {
        let rows = targets.map(unknown);
        let result = calendar(&[], &rows, &[], &[]);
        assert!(result.dated().is_empty() && result.undated().is_empty());
        assert_eq!(result.rejected().len(), 2);
        for (row, target) in result.rejected().iter().zip(["runtime.a", "runtime.z"]) {
            assert_eq!(row.cause, RejectedCause::MissingSourceId);
            assert_eq!(row.source_id, "");
            assert_eq!(
                row.kind,
                CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
            );
            assert_eq!(row.target, CalendarTarget::UnknownLifecycle(Some(target)));
        }
    }
}

#[test]
fn same_date_sources_are_both_retained_in_identity_order() {
    let changes = [
        event("health:b", 1_933_156_800_000),
        event("health:a", 1_933_156_800_000),
    ];

    let result = calendar(&changes, &[], &[], &[]);

    assert_eq!(result.dated().len(), 2);
    assert_eq!(result.dated()[0].source_id, "health:a");
    assert_eq!(result.dated()[1].source_id, "health:b");
    assert_eq!(result.dated()[0].date, result.dated()[1].date);
    assert_eq!(result.dated()[0].instant, result.dated()[1].instant);
}

#[test]
fn same_origin_and_start_order_by_their_distinct_deadlines() {
    let first = ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: "health:same".to_owned(),
        status: HealthEventStatus::Unknown,
        affected_resources: Some(Vec::new()),
        region: Region::parse("us-east-1").expect("valid test region"),
        start: EpochMillis::new(1_933_156_800_000).expect("valid start"),
        end: Some(EpochMillis::new(1_933_160_400_000).expect("valid first deadline")),
    })
    .expect("valid scheduled change");
    let second = ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: "health:same".to_owned(),
        status: HealthEventStatus::Unknown,
        affected_resources: Some(Vec::new()),
        region: Region::parse("us-east-1").expect("valid test region"),
        start: EpochMillis::new(1_933_156_800_000).expect("valid start"),
        end: Some(EpochMillis::new(1_933_167_600_000).expect("valid second deadline")),
    })
    .expect("valid scheduled change");

    let forward = [first.clone(), second.clone()];
    let reverse = [second, first];
    let expected = calendar(&forward, &[], &[], &[]);
    let actual = calendar(&reverse, &[], &[], &[]);

    assert_eq!(expected, actual);
    assert_eq!(expected.dated().len(), 2);
    assert_eq!(expected.dated()[0].source_id, "health:same");
    assert_eq!(expected.dated()[1].source_id, "health:same");
    assert_eq!(expected.dated()[0].end_instant, forward[0].end());
    assert_eq!(expected.dated()[1].end_instant, forward[1].end());
}

#[test]
fn tied_health_pages_have_permutation_invariant_calendar_order() {
    let change = |page_number| {
        ScheduledChange::new(ScheduledChangeInput {
            event_arn: HEALTH_ARN.to_owned(),
            source_id: "health:page-tie".to_owned(),
            status: HealthEventStatus::Unknown,
            affected_resources: Some(Vec::new()),
            region: Region::parse("us-east-1").expect("valid test region"),
            start: EpochMillis::new(1_933_156_800_000).expect("valid start"),
            end: Some(EpochMillis::new(1_933_160_400_000).expect("valid end")),
        })
        .expect("valid scheduled change")
        .with_delivery(HealthEventDelivery {
            status_code: Some(HealthStatusCode::Open),
            page: Some(HealthEventPage::new(page_number, 2).expect("valid page")),
        })
    };
    let forward = [change(2), change(1)];
    let reverse = [forward[1].clone(), forward[0].clone()];

    for (current_change, page_number) in forward.iter().zip([2, 1]) {
        assert_eq!(
            current_change.delivery(),
            HealthEventDelivery {
                status_code: Some(HealthStatusCode::Open),
                page: Some(HealthEventPage::new(page_number, 2).expect("valid page")),
            }
        );
    }

    let expected = calendar(&forward, &[], &[], &[]);
    let actual = calendar(&reverse, &[], &[], &[]);

    assert_eq!(expected, actual);
    assert_eq!(expected.dated().len(), 2);
    for (entry, (number, total)) in expected.dated().iter().zip([(1, 2), (2, 2)]) {
        assert_eq!(entry.source_id, "health:page-tie");
        let CalendarSignalKind::HealthChange {
            category,
            status,
            delivery,
        } = &entry.kind
        else {
            panic!("entry is not a health change");
        };
        assert_eq!(*category, HealthEventCategory::ScheduledChange);
        assert_eq!(*status, HealthEventStatus::Unknown);
        assert_eq!(delivery.status_code, Some(HealthStatusCode::Open));
        let page = delivery.page.as_ref().expect("page retained in calendar");
        assert_eq!(page.number(), number);
        assert_eq!(page.total(), total);
        assert!(page.is_partial());
    }
}

#[test]
fn tied_health_delivery_keys_order_by_resource_account_kind_and_page_total() {
    use inventory_core::inventory::{AccountId, Kind, ResourceId, ResourceKey};

    let change = |account: &str, kind: &str, total| {
        let target = ResourceKey {
            account: AccountId::parse(account).expect("valid test account"),
            region: Region::parse("us-east-1").expect("valid test region"),
            kind: Kind::parse(kind).expect("valid test kind"),
            id: ResourceId::parse("node-1").expect("valid test resource"),
        };
        ScheduledChange::new(ScheduledChangeInput {
            event_arn: HEALTH_ARN.to_owned(),
            source_id: "health:delivery-tie".to_owned(),
            status: HealthEventStatus::Unknown,
            affected_resources: Some(vec![target]),
            region: Region::parse("us-east-1").expect("valid test region"),
            start: EpochMillis::new(1_933_156_800_000).expect("valid start"),
            end: Some(EpochMillis::new(1_933_160_400_000).expect("valid end")),
        })
        .expect("valid scheduled change")
        .with_delivery(HealthEventDelivery {
            status_code: Some(HealthStatusCode::Open),
            page: Some(HealthEventPage::new(1, total).expect("valid page")),
        })
    };
    let forward = [
        change("222222222222", "AWS::Test::A", 2),
        change("000000000000", "AWS::Test::A", 3),
        change("111111111111", "AWS::Test::Z", 2),
        change("111111111111", "AWS::Test::A", 2),
    ];
    let reverse = [
        forward[3].clone(),
        forward[2].clone(),
        forward[1].clone(),
        forward[0].clone(),
    ];

    let expected = calendar(&forward, &[], &[], &[]);
    let actual = calendar(&reverse, &[], &[], &[]);

    assert_eq!(expected, actual);
    let expected_order = [
        ("111111111111", "AWS::Test::A", 2),
        ("111111111111", "AWS::Test::Z", 2),
        ("222222222222", "AWS::Test::A", 2),
        ("000000000000", "AWS::Test::A", 3),
    ];
    assert_eq!(expected.dated().len(), expected_order.len());
    for (entry, (account, kind, total)) in expected.dated().iter().zip(expected_order) {
        assert_eq!(entry.source_id, "health:delivery-tie");
        let CalendarSignalKind::HealthChange { delivery, .. } = &entry.kind else {
            panic!("entry is not a health change");
        };
        assert_eq!(delivery.status_code, Some(HealthStatusCode::Open));
        let page = delivery.page.expect("page retained in calendar");
        assert_eq!(page.number(), 1);
        assert_eq!(page.total(), total);

        let CalendarTarget::HealthChange {
            event_arn,
            resources,
            ..
        } = &entry.target
        else {
            panic!("target is not a health change");
        };
        assert_eq!(*event_arn, HEALTH_ARN);
        let Some(present_resources) = *resources else {
            panic!("health resources retained in calendar");
        };
        let Some(target) = present_resources.first() else {
            panic!("health resource retained in calendar");
        };
        assert_eq!(target.account.as_str(), account);
        assert_eq!(target.kind.as_str(), kind);
    }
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

    let expected = calendar(&[], &first_order, &[], &[]);
    let actual = calendar(&[], &permuted, &[], &[]);

    assert_eq!(expected.dated(), actual.dated());
    assert_eq!(expected.dated().len(), 3);
    assert_eq!(
        expected.dated()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        expected.dated()[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.z"))
    );
    assert_eq!(
        expected.dated()[1].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.a"))
    );
    assert_eq!(
        expected.dated()[2].target,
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

    let expected = calendar(&[], &first_order, &[], &[]);
    let actual = calendar(&[], &permuted, &[], &[]);

    assert_eq!(expected.undated(), actual.undated());
    assert_eq!(expected.undated().len(), 3);
    assert_eq!(
        expected.undated()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(expected.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(
        expected.undated()[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.z"))
    );
    assert_eq!(
        expected.undated()[1].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.a"))
    );
    assert_eq!(
        expected.undated()[2].target,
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

    let result = calendar(&[], &lifecycle, &[], &[]);

    assert!(result.dated().is_empty());
    assert_eq!(result.undated().len(), 1);
    assert_eq!(result.undated()[0].source_id, "lambda:unknown-date");
    assert_eq!(
        result.undated()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(result.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(
        result.undated()[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime.unknown"))
    );
}

#[test]
fn parsed_rds_calendar_replay_malformed_date_and_recovery_are_isolated() {
    let accepted = RdsCalendarRow {
        engine: "postgres",
        version: "17.2.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:repeat:postgres:17.2",
    };
    let rejected = RdsCalendarRow {
        date: "2031-02-30",
        source_id: "rds:malformed-date:postgres:17.2",
        ..accepted
    };
    let recovery = RdsCalendarRow {
        version: "17.2.1",
        source_id: "rds:recovery:postgres:17.2.1",
        ..accepted
    };
    let expected = RdsCalendarEntry {
        date: parse_date("2031-04-05").expect("valid expected date"),
        kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
        source_id: "rds:repeat:postgres:17.2".to_owned(),
        target: RdsCalendarTarget {
            engine: "postgres".to_owned(),
            version: "17.2.0".to_owned(),
        },
    };
    let recovered = RdsCalendarEntry {
        source_id: "rds:recovery:postgres:17.2.1".to_owned(),
        target: RdsCalendarTarget {
            version: "17.2.1".to_owned(),
            ..expected.target.clone()
        },
        ..expected.clone()
    };
    let mut published = Vec::new();

    consume_rds_row(&accepted, &mut published).expect("valid RDS row publishes");
    assert_eq!(published, [expected.clone()]);
    consume_rds_row(&accepted, &mut published).expect("valid RDS replay publishes");
    assert_eq!(published, [expected.clone(), expected.clone()]);
    assert_eq!(
        consume_rds_row(&rejected, &mut published),
        Err(RdsAdapterError::Input(LifecycleInputError::InvalidDate))
    );
    assert_eq!(published, [expected.clone(), expected]);

    consume_rds_row(&recovery, &mut published).expect("valid row recovers after rejection");
    assert_eq!(
        published,
        [
            RdsCalendarEntry {
                source_id: "rds:repeat:postgres:17.2".to_owned(),
                target: RdsCalendarTarget {
                    engine: "postgres".to_owned(),
                    version: "17.2.0".to_owned(),
                },
                date: parse_date("2031-04-05").expect("valid expected date"),
                kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            },
            RdsCalendarEntry {
                source_id: "rds:repeat:postgres:17.2".to_owned(),
                target: RdsCalendarTarget {
                    engine: "postgres".to_owned(),
                    version: "17.2.0".to_owned(),
                },
                date: parse_date("2031-04-05").expect("valid expected date"),
                kind: CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd),
            },
            recovered,
        ]
    );
}

#[test]
fn oracle_major_and_four_part_versions_remain_distinct_calendar_targets() {
    let major = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:oracle-ee:19",
    };
    let four_part = RdsCalendarRow {
        version: "19.0.0.0",
        source_id: "rds:oracle-ee:19.0.0.0",
        ..major
    };
    let mut published = Vec::new();

    consume_rds_row(&major, &mut published).expect("Oracle major version is accepted");
    consume_rds_row(&four_part, &mut published).expect("Oracle four-part version is accepted");

    assert_eq!(published.len(), 2);
    let date = parse_date("2031-04-05").expect("valid expected date");
    let kind = CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd);
    assert_eq!(published[0].date, date);
    assert_eq!(published[0].kind, kind);
    assert_eq!(published[0].source_id, "rds:oracle-ee:19");
    assert_eq!(
        published[0].target,
        RdsCalendarTarget {
            engine: "oracle-ee".to_owned(),
            version: "19".to_owned(),
        }
    );
    assert_eq!(published[1].date, date);
    assert_eq!(published[1].kind, kind);
    assert_eq!(published[1].source_id, "rds:oracle-ee:19.0.0.0");
    assert_eq!(
        published[1].target,
        RdsCalendarTarget {
            engine: "oracle-ee".to_owned(),
            version: "19.0.0.0".to_owned(),
        }
    );
    assert_ne!(published[0].target, published[1].target);
}

#[test]
fn parsed_lambda_replay_returns_production_results_and_rejects_invalid_input() {
    let accepted = LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Block,
        date: "2031-06-05",
        source_id: "lambda:replay:block",
    };
    let first_milestone = parse_lambda_milestone(&accepted).expect("valid Lambda milestone");
    let first_signal = [LifecycleSignal::Lambda(&first_milestone)];
    let first = calendar(&[], &first_signal, &[], &[]);

    let replay_milestone = parse_lambda_milestone(&accepted).expect("valid Lambda replay");
    let replay_signal = [LifecycleSignal::Lambda(&replay_milestone)];
    let replay = calendar(&[], &replay_signal, &[], &[]);

    assert_eq!(first, replay);
    assert_eq!(first.dated().len(), 1);
    assert_eq!(
        first.dated()[0].date,
        parse_date("2031-06-05").expect("valid expected date")
    );
    assert_eq!(
        first.dated()[0].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Block)
    );
    assert_eq!(first.dated()[0].source_id, "lambda:replay:block");
    assert_eq!(
        first.dated()[0].target,
        CalendarTarget::LambdaRuntime(first_milestone.runtime())
    );
    assert_eq!(first.dated()[0].instant, None);
    assert_eq!(first.dated()[0].end_instant, None);
    assert!(first.undated().is_empty());
    assert!(first.rejected().is_empty());

    let rejected = LambdaCalendarRow {
        runtime: "runtime.unknown",
        ..accepted
    };
    assert_eq!(
        parse_lambda_milestone(&rejected),
        Err(LifecycleInputError::UnsupportedRuntime)
    );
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

    let result = calendar(&[], &lifecycle, &[], &[]);

    assert_eq!(result.dated().len(), 1);
    assert_eq!(result.dated()[0].source_id, "rds:postgres:17.2:valid");
    assert_eq!(
        result.dated()[0].date,
        parse_date("2031-04-05").expect("valid expected date")
    );
    assert_eq!(result.undated().len(), 0);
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

    let result = calendar(&[], &lifecycle, &[], &[]);

    assert_eq!(result.dated().len(), 2);
    assert!(result.undated().is_empty());
    assert_eq!(
        result.dated()[0].date,
        milestone.standard_end().date().to_owned()
    );
    assert_eq!(result.dated()[0].source_id, "eks:1.99");
    assert_eq!(
        result.dated()[0].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        result.dated()[0].target,
        CalendarTarget::EksVersion(milestone.version())
    );
    assert_eq!(
        result.dated()[1].date,
        *milestone
            .extended_end()
            .expect("published extended support")
            .date()
    );
    assert_eq!(result.dated()[1].source_id, "eks:1.99");
    assert_eq!(
        result.dated()[1].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(
        result.dated()[1].target,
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
    let next_result = calendar(&[], &standard_lifecycle, &[], &[]);
    assert_eq!(next_result.dated().len(), 1);
    assert_eq!(next_result.dated()[0].source_id, "eks:1.98");
    let [missing] = next_result.undated() else {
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
    assert!(next_result.rejected().is_empty());
    assert_eq!(
        next_result.dated()[0].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        next_result.dated()[0].date,
        parse_date("2031-04-05").expect("standard support date")
    );
    assert!(matches!(
        EksLifecycleSignal::new(&milestone, ""),
        Err(LifecycleInputError::MissingSourceId)
    ));
    let oversized_source_id = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    let exact = EksLifecycleSignal::new(&milestone, &oversized_source_id[..MAX_SOURCE_ID_BYTES])
        .expect("EKS admits the last supported source byte");
    let next_lifecycle = [LifecycleSignal::Eks(&exact)];
    let projected = calendar(&[], &next_lifecycle, &[], &[]);
    let [standard, extended] = projected.dated() else {
        panic!("both EKS milestones must retain the source");
    };
    assert_eq!(standard.source_id.len(), MAX_SOURCE_ID_BYTES);
    assert_eq!(extended.source_id, standard.source_id);
    assert!(matches!(
        EksLifecycleSignal::new(&milestone, &oversized_source_id),
        Err(LifecycleInputError::SourceIdTooLong)
    ));
}

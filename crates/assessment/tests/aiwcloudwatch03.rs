//! aiwcloudwatch03 — per-ID integration test through the consuming boundary.
//!
//! Each ID gets one deployed CloudWatch example satisfying its signal; only
//! that ID's finding, evidence and priced component come back. Adverse cases —
//! a removed required field, a missing observation interval or dependency
//! scope, an active counterexample — produce affected-ID-unknown (the pack is
//! refused, no savings) or no match, never a stale successful result.

use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::waste::wcloudwatch03::CloudWatchRateQuote;
use inventory_assessment::waste::wcloudwatch03::pack::{
    Finding, MAX_PACK_ITEMS, PackInput, PackOutcome, PackRejection, SubjectKey, evaluate_pack,
};
use inventory_assessment::waste::wcloudwatch03::{
    AlarmKind, CheckId, Classification, CloudWatchEvidence, CloudWatchPolicy, ExclusionReason,
    NamespaceClass, NotAssessedReason, ResourceKind, classify, threshold_classification,
};
use inventory_fleet_core::Partition;

fn subject(id: &str) -> SubjectKey {
    SubjectKey::new("111122223333", "us-east-1", id).expect("valid subject")
}

fn catalog_quote(check: CheckId) -> CloudWatchRateQuote {
    let (sku, unit, amount) = match check {
        CheckId::UnusedCustomMetrics => ("CW-METRIC-SKU", "Metrics", "2"),
        CheckId::OrphanedPaidAlarms => ("CW-ALARM-SKU", "Alarms", "10"),
    };
    let dimension = format!("{sku}.CW-OD.SharedRate");
    let source = serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2025-01-01T00:00:00Z",
        "products": {
            (sku): {"sku": sku, "attributes": {
                "regionCode": "us-east-1", "servicecode": "AmazonCloudWatch"
            }}
        },
        "terms": {"OnDemand": {(sku): {
            (format!("{sku}.CW-OD")): {
                "sku": sku,
                "offerTermCode": "CW-OD",
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                "priceDimensions": {(dimension.clone()): {
                    "rateCode": dimension,
                    "description": "CloudWatch monthly unit",
                    "unit": unit,
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }
        }}}
    }))
    .expect("CloudWatch price fixture serializes");
    let region =
        inventory_core::inventory::Region::parse("us-east-1").expect("fixture region is valid");
    let index = ingest_offer_file(Partition::Aws, region.clone(), &source)
        .expect("CloudWatch price fixture indexes");
    let candidates = [RateCandidate {
        sku,
        dimension_code: &dimension,
    }];
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonCloudWatch"),
    ];
    let term_attributes = [("operation", ""), ("purchaseOption", "Standard")];
    let applicable_to: [&str; 0] = [];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: "AmazonCloudWatch",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &term_attributes,
        applicable_to: &applicable_to,
        term_type: "OnDemand",
        currency: Currency::parse("USD").expect("USD is supported"),
        at: PriceInstant::parse("2025-01-01T00:00:00Z").expect("fixture date is valid"),
        tier: 0,
    };
    CloudWatchRateQuote::resolve(check, &index, query)
        .expect("CloudWatch monthly quote resolves from the fixture index")
}

fn metric_evidence(count: i128) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::CustomMetric,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: count,
        datapoints: Some(0),
        dependency_references: Some(0),
        alarm_kind: None,
        alarm_metric_present: None,
        orphaned_alarm_count: None,
        lookback_days: Some(30),
        rate_quote: Some(catalog_quote(CheckId::UnusedCustomMetrics)),
        rate_failure: None,
        protection: Some(false),
        retention_days: Some(1),
    }
}

fn alarm_evidence(count: i128) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::Alarm,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: 0,
        datapoints: None,
        dependency_references: Some(0),
        alarm_kind: Some(AlarmKind::StandardResolution),
        alarm_metric_present: Some(false),
        orphaned_alarm_count: Some(count),
        lookback_days: Some(14),
        rate_quote: Some(catalog_quote(CheckId::OrphanedPaidAlarms)),
        rate_failure: None,
        protection: Some(false),
        retention_days: None,
    }
}

fn policy() -> CloudWatchPolicy {
    CloudWatchPolicy::default_policy()
}
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn finding(id: &str, check: &'static str, savings: i128) -> bool {
    id == check && savings > 0
}

// ---- happy paths: one deployed example per ID, through the boundary ----

#[test]
fn unused_custom_metric_id_isolated_through_consumer() {
    let inputs = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/app/latency"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    }];
    let out = evaluate_pack(&inputs, policy());
    let PackOutcome::Published(findings) = out else {
        panic!("expected published findings");
    };
    assert_eq!(findings.len(), 1);
    let f = &findings[0];
    assert!(finding(
        f.check_id,
        "wcloudwatch03.unused_custom_metrics",
        f.monthly_savings
    ));
    assert_eq!(f.monthly_savings, 80);
    assert_eq!(f.subject, subject("metric/app/latency"));
    assert_eq!(
        f.remediation,
        "stop emitting the unused custom metric or add the missing dimension"
    );
}

#[test]
fn orphaned_paid_alarm_id_isolated_through_consumer() {
    let inputs = [PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/orphaned-high"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(3),
    }];
    let out = evaluate_pack(&inputs, policy());
    let PackOutcome::Published(findings) = out else {
        panic!("expected published findings");
    };
    assert_eq!(findings.len(), 1);
    let f = &findings[0];
    assert_eq!(f.check_id, "wcloudwatch03.orphaned_paid_alarms");
    assert_eq!(f.monthly_savings, 30);
    assert_eq!(
        f.remediation,
        "delete the orphaned alarm after confirming its backing metric is retired"
    );
}

#[test]
fn both_ids_in_one_pack_stay_isolated_and_sorted() {
    let inputs = [
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/a"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: alarm_evidence(2),
        },
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/z"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(10),
        },
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/a"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(1),
        },
    ];
    let out = evaluate_pack(&inputs, policy());
    let PackOutcome::Published(findings) = out else {
        panic!("expected published findings");
    };
    let ids: Vec<(&str, &str, i128)> = findings
        .iter()
        .map(|f| {
            (
                f.check_id,
                f.subject.resource_id.as_str(),
                f.monthly_savings,
            )
        })
        .collect();
    assert_eq!(
        ids,
        vec![
            ("wcloudwatch03.orphaned_paid_alarms", "alarm/a", 20),
            ("wcloudwatch03.unused_custom_metrics", "metric/a", 2),
            ("wcloudwatch03.unused_custom_metrics", "metric/z", 20),
        ]
    );
}

// ---- adverse: removed required field => affected ID unknown, no savings ----

#[test]
fn dated_quote_must_match_pack_observation_date() {
    let current_observation = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/current"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    }];
    let PackOutcome::Published(current) = evaluate_pack(&current_observation, policy()) else {
        panic!("matching observation and catalog date should publish");
    };
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].monthly_savings, 80);

    let stale_quote_next_to_valid_item = [
        current_observation[0].clone(),
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/stale"),
            observed_at_ms: 1_735_776_000_000,
            evidence: metric_evidence(40),
        },
    ];
    assert_eq!(
        evaluate_pack(&stale_quote_next_to_valid_item, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(NotAssessedReason::MissingRate))
    );
    let undatable = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/undatable"),
        observed_at_ms: u64::MAX,
        evidence: metric_evidence(40),
    }];
    assert_eq!(
        evaluate_pack(&undatable, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(NotAssessedReason::MissingRate))
    );
}

#[test]
fn removed_rate_field_fails_whole_pack_after_valid_case() {
    // A valid case first, then a rejected case immediately after: no stale
    // successful result, no partial publication.
    let good = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/good"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    }];
    let PackOutcome::Published(initial) = evaluate_pack(&good, policy()) else {
        panic!("expected current quote to establish an initial published amount");
    };
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].monthly_savings, 80);

    let mut no_rate = metric_evidence(40);
    no_rate.rate_quote = None;
    let mixed = [
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/good"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(40),
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/bad"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: alarm_evidence(3),
        },
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/no-rate"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: no_rate,
        },
    ];
    assert_eq!(
        evaluate_pack(&mixed, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(NotAssessedReason::MissingRate))
    );
    let recovered = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/good"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(50),
    }];
    let PackOutcome::Published(recovered) = evaluate_pack(&recovered, policy()) else {
        panic!("a fresh quote must recover the same subject after the missing-rate result");
    };
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].monthly_savings, 100);
}

#[test]
fn removed_observation_interval_is_affected_id_unknown() {
    let valid_baseline = [
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/baseline"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(40),
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/baseline"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: alarm_evidence(3),
        },
    ];
    let PackOutcome::Published(baseline) = evaluate_pack(&valid_baseline, policy()) else {
        panic!("both observed check IDs should publish before regression inputs");
    };
    assert_eq!(baseline.len(), 2);
    assert_eq!(baseline[0].monthly_savings, 30);
    assert_eq!(baseline[1].monthly_savings, 80);
    let mut m = metric_evidence(40);
    m.datapoints = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m.clone(), policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let valid_sibling = PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/valid-sibling"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(3),
    };
    assert!(matches!(
        evaluate_pack(std::slice::from_ref(&valid_sibling), policy()),
        PackOutcome::Published(_)
    ));
    let metric_without_observation = [
        valid_sibling.clone(),
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/no-observation"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: m,
        },
    ];
    assert_eq!(
        evaluate_pack(&metric_without_observation, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(
            NotAssessedReason::MissingObservation
        ))
    );

    let mut a = alarm_evidence(3);
    a.lookback_days = None;
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a.clone(), policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let valid_metric_sibling = PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/valid-sibling"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    };
    assert!(matches!(
        evaluate_pack(std::slice::from_ref(&valid_metric_sibling), policy()),
        PackOutcome::Published(_)
    ));
    let alarm_without_observation = [
        valid_metric_sibling.clone(),
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/no-observation"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: a,
        },
    ];
    assert_eq!(
        evaluate_pack(&alarm_without_observation, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(
            NotAssessedReason::MissingObservation
        ))
    );
}

#[test]
fn removed_dependency_scope_is_affected_id_unknown() {
    let valid_baseline = [
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/baseline"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(40),
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/baseline"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: alarm_evidence(3),
        },
    ];
    let PackOutcome::Published(baseline) = evaluate_pack(&valid_baseline, policy()) else {
        panic!("both observed check IDs should publish before regression inputs");
    };
    assert_eq!(baseline.len(), 2);
    assert_eq!(baseline[0].monthly_savings, 30);
    assert_eq!(baseline[1].monthly_savings, 80);
    let mut m = metric_evidence(40);
    m.dependency_references = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m.clone(), policy()),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    let valid_alarm_sibling = PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/valid-sibling"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(3),
    };
    assert!(matches!(
        evaluate_pack(std::slice::from_ref(&valid_alarm_sibling), policy()),
        PackOutcome::Published(_)
    ));
    let metric_without_dependencies = [
        valid_alarm_sibling.clone(),
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/no-dependencies"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: m,
        },
    ];
    assert_eq!(
        evaluate_pack(&metric_without_dependencies, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(
            NotAssessedReason::MissingDependencyScope
        ))
    );

    let mut a = alarm_evidence(3);
    a.dependency_references = None;
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a.clone(), policy()),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    let valid_metric_sibling = PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/valid-sibling"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    };
    assert!(matches!(
        evaluate_pack(std::slice::from_ref(&valid_metric_sibling), policy()),
        PackOutcome::Published(_)
    ));
    let alarm_without_dependencies = [
        valid_metric_sibling.clone(),
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/no-dependencies"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: a,
        },
    ];
    assert_eq!(
        evaluate_pack(&alarm_without_dependencies, policy()),
        PackOutcome::Rejected(PackRejection::NotAssessed(
            NotAssessedReason::MissingDependencyScope
        ))
    );
}

#[test]
fn unpriced_reason_is_explicit_not_zero() {
    let mut m = metric_evidence(40);
    m.rate_quote = None;
    match classify(CheckId::UnusedCustomMetrics, m, policy()) {
        Classification::NotAssessed(reason) => {
            assert_eq!(reason, NotAssessedReason::MissingRate);
        }
        other => panic!("expected explicit unpriced reason, got {other:?}"),
    }
}

// ---- adverse: active counterexample => no match ----

#[test]
fn active_metric_is_no_match() {
    let mut m = metric_evidence(40);
    m.datapoints = Some(3);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotEligible
    );
}

#[test]
fn referenced_metric_is_no_match() {
    let mut m = metric_evidence(40);
    m.dependency_references = Some(2);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotEligible
    );
}

#[test]
fn live_alarm_is_no_match() {
    let mut a = alarm_evidence(3);
    a.alarm_metric_present = Some(true);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a, policy()),
        Classification::NotEligible
    );
}

#[test]
fn composite_alarm_is_free_never_paid_orphan() {
    let mut a = alarm_evidence(3);
    a.alarm_kind = Some(AlarmKind::Composite);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a, policy()),
        Classification::NotEligible
    );
}

#[test]
fn active_counterexample_after_valid_case_leaves_no_stale_result() {
    let good = [PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/good"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(3),
    }];
    let PackOutcome::Published(first) = evaluate_pack(&good, policy()) else {
        panic!("expected the valid case to publish");
    };
    assert_eq!(first.len(), 1);

    // The rejected case immediately after: a live alarm is not assessed as a
    // saving and the pack publishes nothing for it.
    let mut live = alarm_evidence(3);
    live.alarm_metric_present = Some(true);
    let bad = [PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/live"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: live,
    }];
    let PackOutcome::Published(second) = evaluate_pack(&bad, policy()) else {
        panic!("expected an empty publication for the counterexample");
    };
    assert!(second.is_empty());
    // The first result object is unchanged; no cross-call state exists.
    assert_eq!(first[0].monthly_savings, 30);
}

// ---- threshold either side through the boundary ----

#[test]
fn threshold_exact_equality_flags_both_ids() {
    let mut p = policy();
    p.metrics_flag_threshold = 100;
    p.alarms_flag_threshold = 30;
    let inputs = [
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/exact"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(50),
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/exact"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: alarm_evidence(3),
        },
    ];
    let PackOutcome::Published(findings) = evaluate_pack(&inputs, p) else {
        panic!("expected published findings");
    };
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|f: &Finding| f.monthly_savings >= 1));
    assert_eq!(findings[0].monthly_savings, 30);
    assert_eq!(findings[1].monthly_savings, 100);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC10D_0003),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn pack_preserves_independent_threshold_results_for_both_ids(
        metric_count in 0i128..=128,
        alarm_count in 0i128..=128,
        metric_threshold in 1i128..=1_000_000_000,
        alarm_threshold in 1i128..=1_000_000_000,
    ) {
        let policy = CloudWatchPolicy {
            metrics_flag_threshold: metric_threshold,
            alarms_flag_threshold: alarm_threshold,
            ..policy()
        };
        let inputs = [
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/property"),
                observed_at_ms: OBSERVED_AT_MS,
                evidence: metric_evidence(metric_count),
            },
            PackInput {
                check: CheckId::OrphanedPaidAlarms,
                subject: subject("alarm/property"),
                observed_at_ms: OBSERVED_AT_MS,
                evidence: alarm_evidence(alarm_count),
            },
        ];
        let mut expected = Vec::new();
        let metric_cost = metric_count * 2_000_000;
        let alarm_cost = alarm_count * 10_000_000;
        if alarm_cost > 0 && alarm_cost >= alarm_threshold {
            expected.push((
                "wcloudwatch03.orphaned_paid_alarms",
                "alarm/property",
                alarm_cost,
            ));
        }
        if metric_cost > 0 && metric_cost >= metric_threshold {
            expected.push((
                "wcloudwatch03.unused_custom_metrics",
                "metric/property",
                metric_cost,
            ));
        }

        let PackOutcome::Published(findings) = evaluate_pack(&inputs, policy) else {
            proptest::prop_assert!(false, "bounded complete evidence must not reject");
            return Ok(());
        };
        let actual: Vec<_> = findings
            .iter()
            .map(|finding| (
                finding.check_id,
                finding.subject.resource_id.as_str(),
                finding.monthly_savings,
            ))
            .collect();
        proptest::prop_assert_eq!(actual, expected);
    }
}

#[test]
fn threshold_one_below_publishes_no_finding_not_an_error() {
    let mut p = policy();
    p.metrics_flag_threshold = 100;
    p.alarms_flag_threshold = 30;
    let inputs = [
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/below"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(49),
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/below"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: alarm_evidence(2),
        },
    ];
    let out = evaluate_pack(&inputs, p);
    assert_eq!(out, PackOutcome::Published(Vec::new()));
}

#[test]
fn threshold_helpers_match_core_classification() {
    // Exactly at the gate flags; one below does not; zero never does.
    assert_eq!(
        threshold_classification(100, 100),
        Classification::Priced {
            monthly_savings: 100
        }
    );
    assert_eq!(
        threshold_classification(99, 100),
        Classification::BelowThreshold { monthly_cost: 99 }
    );
    assert_eq!(
        threshold_classification(0, 1),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

// ---- duplicate evidence => one item per subject and ID ----

#[test]
fn duplicate_evidence_is_deduped_per_subject_and_id() {
    let entry = PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/dup"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(3),
    };
    let inputs = [entry.clone(), entry.clone(), entry];
    let PackOutcome::Published(findings) = evaluate_pack(&inputs, policy()) else {
        panic!("expected published findings");
    };
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].monthly_savings, 30);

    let entry = PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/dup"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    };
    let inputs = [entry.clone(), entry.clone(), entry];
    let PackOutcome::Published(findings) = evaluate_pack(&inputs, policy()) else {
        panic!("expected the duplicated metric observation to be published");
    };
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].check_id, CheckId::UnusedCustomMetrics.as_str());
    assert_eq!(findings[0].monthly_savings, 80);
}

// ---- protection/retention block cleanup guidance ----

#[test]
fn protection_blocks_cleanup_guidance_for_both_ids() {
    let mut m = metric_evidence(40);
    m.protection = Some(true);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::Excluded(ExclusionReason::Protection)
    );
    let mut a = alarm_evidence(3);
    a.protection = Some(true);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a, policy()),
        Classification::Excluded(ExclusionReason::Protection)
    );
}

#[test]
fn retention_blocks_metric_cleanup_at_and_above_floor() {
    for days in [15i128, 90, 365] {
        let mut m = metric_evidence(40);
        m.retention_days = Some(days);
        assert_eq!(
            classify(CheckId::UnusedCustomMetrics, m, policy()),
            Classification::Excluded(ExclusionReason::Retention),
            "retention {days} should block cleanup"
        );
    }
}

#[test]
fn exclusions_drop_work_while_irrelevant_alarm_retention_stays_priced() {
    let mut protected = metric_evidence(40);
    protected.protection = Some(true);
    let mut protected_alarm = alarm_evidence(4);
    protected_alarm.protection = Some(true);
    let mut retained = alarm_evidence(3);
    retained.protection = Some(false);
    retained.retention_days = Some(365); // ignored for alarms anyway
    let retained_metric = {
        let mut m = metric_evidence(40);
        m.retention_days = Some(30);
        m
    };
    let inputs = [
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/protected"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: protected,
        },
        PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/retained"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: retained_metric,
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/protected"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: protected_alarm,
        },
        PackInput {
            check: CheckId::OrphanedPaidAlarms,
            subject: subject("alarm/kept"),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: retained,
        },
    ];
    // Excluded results are drops, not failures: the pack still publishes the
    // remaining priced work, including an alarm with irrelevant retention.
    let mut kept = Vec::from(inputs);
    kept.push(PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/priced"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(2),
    });
    let PackOutcome::Published(findings) = evaluate_pack(&kept, policy()) else {
        panic!("expected published findings");
    };
    let published: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding.check_id,
                finding.subject.resource_id.as_str(),
                finding.monthly_savings,
            )
        })
        .collect();
    assert_eq!(
        published,
        vec![
            (CheckId::OrphanedPaidAlarms.as_str(), "alarm/kept", 30),
            (CheckId::OrphanedPaidAlarms.as_str(), "alarm/priced", 20),
        ]
    );
}

// ---- missing exclusion evidence fails closed ----

#[test]
fn unobserved_protection_is_missing_exclusion_not_priced() {
    let mut m = metric_evidence(40);
    m.protection = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingExclusion)
    );
    let mut a = alarm_evidence(3);
    a.protection = None;
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingExclusion)
    );
}

// ---- oversized pack fails closed ----

#[test]
fn oversized_pack_is_rejected_not_truncated() {
    let inputs: Vec<PackInput> = (0..=MAX_PACK_ITEMS)
        .map(|i| PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject(&format!("metric/{i}")),
            observed_at_ms: OBSERVED_AT_MS,
            evidence: metric_evidence(1),
        })
        .collect();
    assert_eq!(
        evaluate_pack(&inputs, policy()),
        PackOutcome::Rejected(PackRejection::TooManyItems)
    );
}

// ---- stability of the registration keys ----

#[test]
fn check_id_strings_are_stable() {
    use inventory_assessment::waste::wcloudwatch03::CheckId as Id;
    assert_eq!(
        Id::UnusedCustomMetrics.as_str(),
        "wcloudwatch03.unused_custom_metrics"
    );
    assert_eq!(
        Id::OrphanedPaidAlarms.as_str(),
        "wcloudwatch03.orphaned_paid_alarms"
    );
}

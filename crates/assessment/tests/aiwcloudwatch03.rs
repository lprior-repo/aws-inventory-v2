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
    SubjectKey {
        account: "111122223333".to_owned(),
        region: "us-east-1".to_owned(),
        resource_id: id.to_owned(),
    }
}

fn test_ok<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    let is_ok = result.is_ok();
    assert!(
        is_ok,
        "test fixture operation failed: {:?}",
        result.as_ref().err()
    );
    match result {
        Ok(value) => value,
        Err(_) => std::process::abort(),
    }
}

fn test_published(outcome: PackOutcome) -> Vec<Finding> {
    let published = matches!(outcome, PackOutcome::Published(_));
    assert!(published, "pack rejected: {outcome:?}");
    match outcome {
        PackOutcome::Published(findings) => findings,
        PackOutcome::Rejected(_) => std::process::abort(),
    }
}

fn test_first<T>(values: &[T]) -> &T {
    let first = values.first();
    assert!(first.is_some(), "expected at least one value");
    match first {
        Some(value) => value,
        None => std::process::abort(),
    }
}

fn catalog_quote(check: CheckId) -> CloudWatchRateQuote {
    quote_at(
        check,
        match check {
            CheckId::UnusedCustomMetrics => "2",
            CheckId::OrphanedPaidAlarms => "10",
        },
    )
}

fn quote_at(check: CheckId, amount: &str) -> CloudWatchRateQuote {
    let (sku, unit) = match check {
        CheckId::UnusedCustomMetrics => ("CW-METRIC-SKU", "Metrics"),
        CheckId::OrphanedPaidAlarms => ("CW-ALARM-SKU", "Alarms"),
    };
    let dimension = format!("{sku}.CW-OD.SharedRate");
    let source = test_ok(serde_json::to_vec(&serde_json::json!({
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
    })));
    let region = test_ok(inventory_core::inventory::Region::parse("us-east-1"));
    let index = test_ok(ingest_offer_file(Partition::Aws, region.clone(), &source));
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
        currency: test_ok(Currency::parse("USD")),
        at: test_ok(PriceInstant::parse("2025-01-01T00:00:00Z")),
        tier: 0,
    };
    test_ok(CloudWatchRateQuote::resolve(check, &index, query))
}

fn metric_evidence(count: i128) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::CustomMetric,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: count,
        datapoints: Some(0),
        metric_reads: Some(0),
        dashboard_references: Some(0),
        metric_queries: Some(0),
        dependency_references: Some(0),
        alarm_kind: None,
        alarm_metric_present: None,
        alarm_target_exists: None,
        required_notification: None,
        orphaned_alarm_count: None,
        lookback_days: Some(90),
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
        metric_reads: None,
        dashboard_references: None,
        metric_queries: None,
        dependency_references: Some(0),
        alarm_kind: Some(AlarmKind::StandardResolution),
        alarm_metric_present: Some(false),
        alarm_target_exists: Some(false),
        required_notification: Some(false),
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

#[test]
fn a_rate_below_one_micro_dollar_is_rounded_after_the_quantity() {
    let mut metrics = metric_evidence(40);
    metrics.rate_quote = Some(quote_at(CheckId::UnusedCustomMetrics, "0.0002505"));
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, metrics, policy()),
        Classification::Priced {
            monthly_savings: 10_020
        }
    );
    let mut alarms = alarm_evidence(3);
    alarms.rate_quote = Some(quote_at(CheckId::OrphanedPaidAlarms, "0.0033333333"));
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, alarms, policy()),
        Classification::BelowThreshold {
            monthly_cost: 9_999
        }
    );
}

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn finding(id: &str, check: &'static str, savings: i128) -> bool {
    id == check && savings > 0
}

#[test]
fn unused_custom_metric_id_isolated_through_consumer() {
    let inputs = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/app/latency"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    }];
    let out = evaluate_pack(&inputs, policy());
    let findings = test_published(out);
    assert_eq!(findings.len(), 1);
    let f = test_first(&findings);
    assert!(finding(
        f.check_id,
        "wcloudwatch03.unused_custom_metrics",
        f.monthly_savings
    ));
    assert_eq!(f.monthly_savings, 80_000_000);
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
    let findings = test_published(out);
    assert_eq!(findings.len(), 1);
    let f = test_first(&findings);
    assert_eq!(f.check_id, "wcloudwatch03.orphaned_paid_alarms");
    assert_eq!(f.monthly_savings, 30_000_000);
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
    let findings = test_published(out);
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
            ("wcloudwatch03.orphaned_paid_alarms", "alarm/a", 20_000_000),
            ("wcloudwatch03.unused_custom_metrics", "metric/a", 2_000_000),
            (
                "wcloudwatch03.unused_custom_metrics",
                "metric/z",
                20_000_000
            ),
        ]
    );
}

#[test]
fn dated_quote_must_match_pack_observation_date() {
    let current_observation = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/current"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    }];
    let current = test_published(evaluate_pack(&current_observation, policy()));
    assert_eq!(current.len(), 1);
    assert_eq!(test_first(&current).monthly_savings, 80_000_000);

    let stale_quote_next_to_valid_item = [
        test_first(&current_observation).clone(),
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
    let good = [PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/good"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    }];
    let initial = test_published(evaluate_pack(&good, policy()));
    assert_eq!(initial.len(), 1);
    assert_eq!(test_first(&initial).monthly_savings, 80_000_000);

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
    let recovered = test_published(evaluate_pack(&recovered, policy()));
    assert_eq!(recovered.len(), 1);
    assert_eq!(test_first(&recovered).monthly_savings, 100_000_000);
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
    let baseline = test_published(evaluate_pack(&valid_baseline, policy()));
    assert_eq!(baseline.len(), 2);
    let mut amounts = baseline.iter().map(|finding| finding.monthly_savings);
    assert_eq!(amounts.next(), Some(30_000_000));
    assert_eq!(amounts.next(), Some(80_000_000));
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
    let baseline = test_published(evaluate_pack(&valid_baseline, policy()));
    assert_eq!(baseline.len(), 2);
    let mut amounts = baseline.iter().map(|finding| finding.monthly_savings);
    assert_eq!(amounts.next(), Some(30_000_000));
    assert_eq!(amounts.next(), Some(80_000_000));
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
        other => assert_eq!(
            other,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        ),
    }
}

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
    let first = test_published(evaluate_pack(&good, policy()));
    assert_eq!(first.len(), 1);

    let mut live = alarm_evidence(3);
    live.alarm_metric_present = Some(true);
    let bad = [PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/live"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: live,
    }];
    let second = test_published(evaluate_pack(&bad, policy()));
    assert!(second.is_empty());
    assert_eq!(test_first(&first).monthly_savings, 30_000_000);
}

#[test]
fn threshold_exact_equality_flags_both_ids() {
    let mut p = policy();
    p.metrics_flag_threshold = 100_000_000;
    p.alarms_flag_threshold = 30_000_000;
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
    let findings = test_published(evaluate_pack(&inputs, p));
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|f: &Finding| f.monthly_savings >= 1));
    let mut savings = findings.iter().map(|finding| finding.monthly_savings);
    assert_eq!(savings.next(), Some(30_000_000));
    assert_eq!(savings.next(), Some(100_000_000));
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

        let outcome = evaluate_pack(&inputs, policy);
        proptest::prop_assert!(
            matches!(outcome, PackOutcome::Published(_)),
            "bounded complete evidence rejected: {outcome:?}"
        );
        let findings = match outcome {
            PackOutcome::Published(findings) => findings,
            PackOutcome::Rejected(_) => return Ok(()),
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
    p.metrics_flag_threshold = 100_000_000;
    p.alarms_flag_threshold = 30_000_000;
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
    assert_eq!(
        threshold_classification(100_000_000, 100_000_000),
        Classification::Priced {
            monthly_savings: 100_000_000
        }
    );
    assert_eq!(
        threshold_classification(99_000_000, 100_000_000),
        Classification::BelowThreshold {
            monthly_cost: 99_000_000
        }
    );
    assert_eq!(
        threshold_classification(0, 1),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn duplicate_evidence_is_deduped_per_subject_and_id() {
    let entry = PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/dup"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(3),
    };
    let inputs = [entry.clone(), entry.clone(), entry];
    let findings = test_published(evaluate_pack(&inputs, policy()));
    assert_eq!(findings.len(), 1);
    assert_eq!(test_first(&findings).monthly_savings, 30_000_000);

    let entry = PackInput {
        check: CheckId::UnusedCustomMetrics,
        subject: subject("metric/dup"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: metric_evidence(40),
    };
    let inputs = [entry.clone(), entry.clone(), entry];
    let findings = test_published(evaluate_pack(&inputs, policy()));
    assert_eq!(findings.len(), 1);
    let finding = test_first(&findings);
    assert_eq!(finding.check_id, CheckId::UnusedCustomMetrics.as_str());
    assert_eq!(finding.monthly_savings, 80_000_000);
}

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
    retained.retention_days = Some(365);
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
    let mut kept = Vec::from(inputs);
    kept.push(PackInput {
        check: CheckId::OrphanedPaidAlarms,
        subject: subject("alarm/priced"),
        observed_at_ms: OBSERVED_AT_MS,
        evidence: alarm_evidence(2),
    });
    let findings = test_published(evaluate_pack(&kept, policy()));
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
            (
                CheckId::OrphanedPaidAlarms.as_str(),
                "alarm/kept",
                30_000_000
            ),
            (
                CheckId::OrphanedPaidAlarms.as_str(),
                "alarm/priced",
                20_000_000
            ),
        ]
    );
}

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

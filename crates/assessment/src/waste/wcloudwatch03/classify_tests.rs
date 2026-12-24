//! wcloudwatch03 classify test suite, extracted verbatim from the core module
//! to keep that file within the 1000-line policy bound. Same coverage:
//! happy paths, threshold exactness both sides, eligibility isolation,
//! protection/retention exclusion, fail-closed missing/invalid evidence,
//! hygiene-flags-never-bill, overflow, and stable identity strings.
//!
//! `use super::*` is replaced by explicit imports from the core module so the
//! extraction stays self-contained.

use super::{
    AlarmKind, CheckId, Classification, CloudWatchEvidence, CloudWatchPolicy,
    CloudWatchPriceFailure, CloudWatchRateQuote, ExclusionReason, NamespaceClass,
    NotAssessedReason, ResourceKind, classify, threshold_classification,
};

fn quote(check: CheckId, rate: i128) -> CloudWatchRateQuote {
    CloudWatchRateQuote::test_fixture(check, "us-east-1", rate)
}

fn policy() -> CloudWatchPolicy {
    CloudWatchPolicy::default_policy()
}

fn metric(count: i128, datapoints: Option<i128>, refs: Option<i128>) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::CustomMetric,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: count,
        datapoints,
        metric_reads: Some(0),
        dashboard_references: Some(0),
        metric_queries: Some(0),
        dependency_references: refs,
        alarm_kind: None,
        alarm_metric_present: None,
        alarm_target_exists: None,
        required_notification: None,
        orphaned_alarm_count: None,
        lookback_days: Some(90),
        rate_quote: Some(quote(CheckId::UnusedCustomMetrics, 2_000_000)),
        rate_failure: None,
        protection: Some(false),
        retention_days: Some(1),
    }
}

fn alarm(
    kind: Option<AlarmKind>,
    metric_present: Option<bool>,
    count: Option<i128>,
    refs: Option<i128>,
) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::Alarm,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: 0,
        datapoints: None,
        metric_reads: None,
        dashboard_references: None,
        metric_queries: None,
        dependency_references: refs,
        alarm_kind: kind,
        alarm_metric_present: metric_present,
        alarm_target_exists: Some(false),
        required_notification: Some(false),
        orphaned_alarm_count: count,
        lookback_days: Some(14),
        rate_quote: Some(quote(CheckId::OrphanedPaidAlarms, 10_000_000)),
        rate_failure: None,
        protection: Some(false),
        retention_days: None,
    }
}

// ---- happy paths: one priced ID per satisfied signal ----

#[test]
fn unused_metric_priced_when_inactive_and_unreferenced() {
    // 40 unused metrics @2 = 80 >= 1 gate.
    let c = classify(
        CheckId::UnusedCustomMetrics,
        metric(40, Some(0), Some(0)),
        policy(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 80_000_000
        }
    );
}

#[test]
fn orphaned_alarm_priced_when_no_metric_and_no_references() {
    // 3 standard alarms @10 = 30 >= 1 gate.
    let c = classify(
        CheckId::OrphanedPaidAlarms,
        alarm(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            Some(0),
        ),
        policy(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 30_000_000
        }
    );
}

// ---- threshold exactness, both sides ----

#[test]
fn metric_threshold_exact_equality_flags() {
    let mut p = policy();
    p.metrics_flag_threshold = 100_000_000;
    // 50 metrics @2 USD = $100 == threshold.
    let c = classify(
        CheckId::UnusedCustomMetrics,
        metric(50, Some(0), Some(0)),
        p,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 100_000_000
        }
    );
}

#[test]
fn metric_threshold_one_below_does_not_flag() {
    let mut p = policy();
    p.metrics_flag_threshold = 100_000_000;
    let c = classify(
        CheckId::UnusedCustomMetrics,
        metric(49, Some(0), Some(0)),
        p,
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            monthly_cost: 98_000_000
        }
    );
}

#[test]
fn alarm_threshold_one_above_flags() {
    let mut p = policy();
    p.alarms_flag_threshold = 29_000_000;
    let c = classify(
        CheckId::OrphanedPaidAlarms,
        alarm(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            Some(0),
        ),
        p,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 30_000_000
        }
    );
}

#[test]
fn alarm_threshold_exactly_equal_flags() {
    let mut p = policy();
    p.alarms_flag_threshold = 30_000_000;
    let c = classify(
        CheckId::OrphanedPaidAlarms,
        alarm(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            Some(0),
        ),
        p,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 30_000_000
        }
    );
}

// ---- eligibility isolation ----

#[test]
fn aws_namespace_metric_is_not_eligible() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.namespace_class = NamespaceClass::AwsNamespace;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::NotEligible
    );
}

#[test]
fn alarm_is_not_eligible_for_metric_check_and_metric_not_for_alarm_check() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0)
            ),
            policy()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            metric(40, Some(0), Some(0)),
            policy()
        ),
        Classification::NotEligible
    );
}

#[test]
fn composite_alarm_is_free_tier_not_eligible() {
    let c = classify(
        CheckId::OrphanedPaidAlarms,
        alarm(Some(AlarmKind::Composite), Some(false), Some(3), Some(0)),
        policy(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn metric_with_datapoints_is_alive_not_eligible() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, Some(3), Some(0)),
            policy()
        ),
        Classification::NotEligible
    );
}

#[test]
fn alarm_with_live_backing_metric_is_not_eligible() {
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(true),
                Some(3),
                Some(0)
            ),
            policy(),
        ),
        Classification::NotEligible
    );
}

#[test]
fn referenced_metric_is_not_eligible() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, Some(0), Some(2)),
            policy()
        ),
        Classification::NotEligible
    );
}

#[test]
fn zero_unused_metrics_is_not_eligible() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(0, Some(0), Some(0)),
            policy()
        ),
        Classification::NotEligible
    );
}

#[test]
fn zero_orphaned_alarms_is_not_eligible() {
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(0),
                Some(0),
            ),
            policy(),
        ),
        Classification::NotEligible
    );
}

// ---- protection and retention block cleanup guidance ----

#[test]
fn protected_metric_is_excluded_not_priced() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.protection = Some(true);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::Excluded(ExclusionReason::Protection)
    );
}

#[test]
fn protected_alarm_is_excluded_not_priced() {
    let mut ev = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    ev.protection = Some(true);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, ev, policy()),
        Classification::Excluded(ExclusionReason::Protection)
    );
}

#[test]
fn metric_at_retention_floor_is_excluded() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.retention_days = Some(15);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::Excluded(ExclusionReason::Retention)
    );
}

#[test]
fn metric_one_below_retention_floor_is_priced() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.retention_days = Some(14);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::Priced {
            monthly_savings: 80_000_000
        }
    );
}

#[test]
fn alarm_ignores_retention_field() {
    // Alarms carry no retention; any value present must not block them.
    let mut ev = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    ev.retention_days = Some(365);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, ev, policy()),
        Classification::Priced {
            monthly_savings: 30_000_000
        }
    );
}

// ---- missing or invalid evidence fails closed (adverse cases) ----

#[test]
fn missing_protection_is_missing_exclusion_not_priced() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.protection = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingExclusion)
    );
}

#[test]
fn missing_retention_for_metric_is_missing_exclusion() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.retention_days = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingExclusion)
    );
}

#[test]
fn negative_retention_is_invalid_exclusion() {
    let mut ev = metric(40, Some(0), Some(0));
    ev.retention_days = Some(-1);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::InvalidExclusion)
    );
}

#[test]
fn missing_datapoints_is_missing_observation() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, None, Some(0)),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn metric_requires_independent_read_and_dashboard_observations() {
    let mut missing_reads = metric(40, Some(0), Some(0));
    missing_reads.metric_reads = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, missing_reads, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let mut active_reads = metric(40, Some(0), Some(0));
    active_reads.metric_reads = Some(1);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, active_reads, policy()),
        Classification::NotEligible
    );

    let mut missing_dashboard_scope = metric(40, Some(0), Some(0));
    missing_dashboard_scope.dashboard_references = None;
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            missing_dashboard_scope,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );

    let mut referenced_dashboard = metric(40, Some(0), Some(0));
    referenced_dashboard.dashboard_references = Some(1);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, referenced_dashboard, policy()),
        Classification::NotEligible
    );

    let mut negative_dashboard_count = metric(40, Some(0), Some(0));
    negative_dashboard_count.dashboard_references = Some(-1);
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            negative_dashboard_count,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn missing_dependency_scope_is_not_assessed_for_both_checks() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, Some(0), None),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                None
            ),
            policy(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}

#[test]
fn missing_alarm_kind_is_not_assessed() {
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(None, Some(false), Some(3), Some(0)),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingAlarmKind)
    );
}

#[test]
fn missing_orphaned_count_is_missing_quantity() {
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(false),
                None,
                Some(0)
            ),
            policy(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    );
}

#[test]
fn missing_rate_is_not_assessed_for_both_checks() {
    let mut m = metric(40, Some(0), Some(0));
    m.rate_quote = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let mut a = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    a.rate_quote = None;
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn missing_lookback_is_missing_observation_for_both_checks() {
    let mut m = metric(40, Some(0), Some(0));
    m.lookback_days = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let mut a = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    a.lookback_days = None;
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, a, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn short_lookback_is_missing_observation_not_a_match() {
    let mut m = metric(40, Some(0), Some(0));
    m.lookback_days = Some(29);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn negative_quantities_are_invalid_not_priced() {
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(-1, Some(0), Some(0)),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, Some(-1), Some(0)),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, Some(0), Some(-1)),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(-1),
                Some(0)
            ),
            policy(),
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn count_over_cap_is_invalid_quantity() {
    let mut p = policy();
    p.max_billable_units = 100;
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(101, Some(0), Some(0)),
            p
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_rate_is_invalid_rate_not_savings() {
    let mut m = metric(40, Some(0), Some(0));
    m.rate_quote = Some(quote(CheckId::UnusedCustomMetrics, -2));
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn zero_lookback_policy_is_invalid_policy() {
    let mut p = policy();
    p.metrics_lookback_days = 0;
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            metric(40, Some(0), Some(0)),
            p
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    let mut p = policy();
    p.alarms_lookback_days = 0;
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0)
            ),
            p,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let mut m = metric(40, Some(0), Some(0));
    m.unused_metric_count = i128::MAX;
    m.rate_quote = Some(quote(CheckId::UnusedCustomMetrics, i128::MAX));
    let mut p = policy();
    p.max_billable_units = i128::MAX;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, p),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- hygiene flag alone never claims billing ----

#[test]
fn quote_resolution_failure_is_not_collapsed_to_missing_rate() {
    let mut m = metric(40, Some(0), Some(0));
    m.rate_quote = None;
    m.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable(
            CloudWatchPriceFailure::CurrencyAbsent,
        )),
    );
}

#[test]
fn quote_identity_and_recovery_are_isolated_per_check() {
    let mut m = metric(40, Some(0), Some(0));
    m.rate_quote = Some(quote(CheckId::OrphanedPaidAlarms, 2_000_000));
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );

    m.rate_quote = Some(quote(CheckId::UnusedCustomMetrics, 2_000_000));
    m.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::Priced {
            monthly_savings: 80_000_000
        },
    );
}

#[test]
fn invalid_price_failure_beats_missing_rate_and_recovers_without_cross_check_bleed() {
    let mut evidence = metric(40, Some(0), Some(0));
    evidence.rate_quote = None;
    evidence.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, evidence, policy()),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable(
            CloudWatchPriceFailure::CurrencyAbsent
        )),
    );

    evidence.rate_failure = None;
    evidence.rate_quote = Some(quote(CheckId::UnusedCustomMetrics, 2_000_000));
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, evidence, policy()),
        Classification::Priced {
            monthly_savings: 80_000_000
        },
    );

    let alarm = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, alarm, policy()),
        Classification::Priced {
            monthly_savings: 30_000_000
        },
    );
}

#[test]
fn quote_authority_mismatch_fails_closed_and_recovers() {
    let mut m = metric(40, Some(0), Some(0));
    let mut wrong_currency = quote(CheckId::UnusedCustomMetrics, 2_000_000);
    wrong_currency.currency = *b"EUR";
    m.rate_quote = Some(wrong_currency);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );

    let mut wrong_unit = quote(CheckId::UnusedCustomMetrics, 2_000_000);
    wrong_unit.unit = [
        b'A', b'l', b'a', b'r', b'm', b's', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0,
    ];
    wrong_unit.unit_len = 6;
    m.rate_quote = Some(wrong_unit);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );

    let mut future_effective = quote(CheckId::UnusedCustomMetrics, 2_000_000);
    future_effective.effective_date = (2026, 1, 1);
    future_effective.resolved_on = (2025, 1, 1);
    m.rate_quote = Some(future_effective);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );

    m.rate_quote = Some(quote(CheckId::UnusedCustomMetrics, 2_000_000));
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::Priced {
            monthly_savings: 80_000_000
        },
    );
}

#[test]
fn quote_authority_fields_must_match_the_check_and_catalog_interval() {
    let cases: [fn(&mut CloudWatchRateQuote); 11] = [
        |quote| quote.currency = *b"EUR",
        |quote| {
            let byte = quote.service_code.first_mut();
            assert!(byte.is_some(), "service code fixture has a first byte");
            if let Some(byte) = byte {
                *byte = b'X';
            }
        },
        |quote| {
            let byte = quote.unit.first_mut();
            assert!(byte.is_some(), "unit fixture has a first byte");
            if let Some(byte) = byte {
                *byte = b'A';
            }
        },
        |quote| quote.effective_date = (2026, 1, 1),
        |quote| quote.catalog_date = (2026, 1, 1),
        |quote| quote.sku_len = 0,
        |quote| quote.dimension_len = 0,
        |quote| quote.source_sha256 = [0; 32],
        |quote| quote.region_len = 0,
        |quote| quote.region_len = 33,
        |quote| quote.effective_date = (2025, 2, 29),
    ];
    for mutate in cases {
        let mut evidence = metric(40, Some(0), Some(0));
        let mut resolved = quote(CheckId::UnusedCustomMetrics, 2_000_000);
        mutate(&mut resolved);
        evidence.rate_quote = Some(resolved);
        assert_eq!(
            classify(CheckId::UnusedCustomMetrics, evidence, policy()),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );
    }
    let mut invalid_date = quote(CheckId::UnusedCustomMetrics, 2_000_000);
    invalid_date.resolved_on = (2025, 2, 29);
    assert_eq!(
        classify(
            CheckId::UnusedCustomMetrics,
            CloudWatchEvidence {
                rate_quote: Some(invalid_date),
                ..metric(40, Some(0), Some(0))
            },
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
    let mut recovered = metric(40, Some(0), Some(0));
    recovered.rate_quote = Some(quote(CheckId::UnusedCustomMetrics, 2_000_000));
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, recovered, policy()),
        Classification::Priced {
            monthly_savings: 80_000_000
        },
    );
}

#[test]
fn hygiene_flag_alone_makes_no_billing_claim() {
    // Signal satisfied (no datapoints, no references) but no rate resolved:
    // not assessed, never a zero-priced savings.
    let mut m = metric(40, Some(0), Some(0));
    m.rate_quote = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, m, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn zero_cost_below_positive_threshold_is_not_priced() {
    assert_eq!(
        threshold_classification(0, 1),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    assert_eq!(
        threshold_classification(-5, -10),
        Classification::BelowThreshold { monthly_cost: -5 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}

// ---- contract P/N/I cases: query history and alarm target resolution ----

#[test]
fn metric_query_history_incomplete_is_not_assessed() {
    // Contract I case: the 90-day query history is incomplete, so the zero-
    // usage claim cannot be assessed even though the metric looks unused.
    let mut evidence = metric(40, Some(0), Some(0));
    evidence.metric_queries = None;
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, evidence, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn metric_with_a_query_in_the_window_is_not_eligible() {
    // Contract N case: one query within the 90-day window proves the metric
    // is read, so it is not waste.
    let mut evidence = metric(40, Some(0), Some(0));
    evidence.metric_queries = Some(1);
    assert_eq!(
        classify(CheckId::UnusedCustomMetrics, evidence, policy()),
        Classification::NotEligible
    );
}

#[test]
fn alarm_with_existing_target_is_not_eligible() {
    // Contract N case: the alarm's target resource still exists, so it is
    // not orphaned.
    let mut evidence = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    evidence.alarm_target_exists = Some(true);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, evidence, policy()),
        Classification::NotEligible
    );
}

#[test]
fn unresolved_alarm_target_or_action_is_not_assessed() {
    // Contract I cases: an unresolved target, action metric, or notification
    // scope cannot support an orphaned-alarm claim.
    let mut unresolved_target = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    unresolved_target.alarm_target_exists = None;
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, unresolved_target, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let mut unresolved_action = alarm(Some(AlarmKind::StandardResolution), None, Some(3), Some(0));
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, unresolved_action, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let mut unresolved_notification = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    unresolved_notification.required_notification = None;
    assert_eq!(
        classify(
            CheckId::OrphanedPaidAlarms,
            unresolved_notification,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}

#[test]
fn alarm_with_required_notification_or_indirect_dependency_is_not_eligible() {
    // Contract line 146: alarms with a required notification or an indirect
    // dependency are excluded from the orphaned-paid-alarm claim.
    let mut required = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
    );
    required.required_notification = Some(true);
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, required, policy()),
        Classification::NotEligible
    );

    let mut indirect = alarm(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(2),
    );
    assert_eq!(
        classify(CheckId::OrphanedPaidAlarms, indirect, policy()),
        Classification::NotEligible
    );
}
// ---- stable identity ----

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::UnusedCustomMetrics.as_str(),
        "wcloudwatch03.unused_custom_metrics"
    );
    assert_eq!(
        CheckId::OrphanedPaidAlarms.as_str(),
        "wcloudwatch03.orphaned_paid_alarms"
    );
}

#[test]
fn remediation_is_per_check() {
    assert!(!CheckId::UnusedCustomMetrics.remediation().is_empty());
    assert!(!CheckId::OrphanedPaidAlarms.remediation().is_empty());
    assert_ne!(
        CheckId::UnusedCustomMetrics.remediation(),
        CheckId::OrphanedPaidAlarms.remediation()
    );
}

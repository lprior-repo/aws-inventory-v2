#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch03.rs"]
mod wcloudwatch03;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wcloudwatch03::*;

fn metric_ev(
    count: i128,
    datapoints: Option<i128>,
    refs: Option<i128>,
    lookback: Option<i128>,
    _raw_rate_not_authoritative: Option<i128>,
    protection: Option<bool>,
    retention: Option<i128>,
) -> (result: CloudWatchEvidence)
    ensures
        result == (CloudWatchEvidence {
            resource_kind: ResourceKind::CustomMetric,
            namespace_class: NamespaceClass::CustomNamespace,
            unused_metric_count: count,
            datapoints,
            dependency_references: refs,
            alarm_kind: None,
            alarm_metric_present: None,
            orphaned_alarm_count: None,
            lookback_days: lookback,
            rate_quote: None,
            rate_failure: None,
            protection,
            retention_days: retention,
        }),
{
    CloudWatchEvidence {
        resource_kind: ResourceKind::CustomMetric,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: count,
        datapoints,
        dependency_references: refs,
        alarm_kind: None,
        alarm_metric_present: None,
        orphaned_alarm_count: None,
        lookback_days: lookback,
        rate_quote: None,
        rate_failure: None,
        protection,
        retention_days: retention,
    }
}

fn alarm_ev(
    kind: Option<AlarmKind>,
    metric_present: Option<bool>,
    count: Option<i128>,
    refs: Option<i128>,
    lookback: Option<i128>,
    _raw_rate_not_authoritative: Option<i128>,
    protection: Option<bool>,
) -> (result: CloudWatchEvidence)
    ensures
        result == (CloudWatchEvidence {
            resource_kind: ResourceKind::Alarm,
            namespace_class: NamespaceClass::CustomNamespace,
            unused_metric_count: 0i128,
            datapoints: None,
            dependency_references: refs,
            alarm_kind: kind,
            alarm_metric_present: metric_present,
            orphaned_alarm_count: count,
            lookback_days: lookback,
            rate_quote: None,
            rate_failure: None,
            protection,
            retention_days: None,
        }),
{
    CloudWatchEvidence {
        resource_kind: ResourceKind::Alarm,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: 0i128,
        datapoints: None,
        dependency_references: refs,
        alarm_kind: kind,
        alarm_metric_present: metric_present,
        orphaned_alarm_count: count,
        lookback_days: lookback,
        rate_quote: None,
        rate_failure: None,
        protection,
        retention_days: None,
    }
}

fn policy() -> (result: CloudWatchPolicy)
    ensures
        result == policy_default(),
{
    CloudWatchPolicy {
        metrics_lookback_days: 30,
        alarms_lookback_days: 14,
        min_retention_days: 15,
        max_billable_units: 100000,
        metrics_flag_threshold: 10_000,
        alarms_flag_threshold: 10_000,
    }
}

fn quote_fixture(check: CheckId, rate: i128) -> (result: CloudWatchRateQuote)
    ensures
        quote_valid_for(check, result),
{
    CloudWatchRateQuote {
        check,
        region: [b'u', b's', b'-', b'e', b'a', b's', b't', b'-', b'1', 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        region_len: 9,
        usd_micros_per_unit_month: rate,
        effective_date: (2025, 1, 1),
        catalog_date: (2025, 1, 1),
        resolved_on: (2025, 1, 1),
        source_sha256: [b's'; 32],
        sku: [b's'; 256],
        sku_len: 1,
        dimension_code: [b'd'; 256],
        dimension_len: 1,
        service_code: [b'A', b'm', b'a', b'z', b'o', b'n', b'C', b'l', b'o', b'u', b'd', b'W', b'a', b't', b'c', b'h',
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        service_len: 16,
        unit: if check == CheckId::UnusedCustomMetrics {
            [b'M', b'e', b't', b'r', b'i', b'c', b's', 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        } else {
            [b'A', b'l', b'a', b'r', b'm', b's', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        },
        unit_len: if check == CheckId::UnusedCustomMetrics { 7 } else { 6 },
        currency: *b"USD",
    }
}

/// A catalog-bound USD quote satisfies the same classifier used by intake.
fn witness_unused_metric_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 80_000_000 }),
{
    let mut evidence = metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1));
    evidence.rate_quote = Some(quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000));
    classify(CheckId::UnusedCustomMetrics, evidence, policy())
}

/// An alarm quote's billable alarm unit produces only its own amount.
fn witness_orphaned_alarm_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 30_000_000 }),
{
    let mut evidence = alarm_ev(
        Some(AlarmKind::StandardResolution),
        Some(false),
        Some(3),
        Some(0),
        Some(14),
        Some(10),
        Some(false),
    );
    evidence.rate_quote = Some(quote_fixture(CheckId::OrphanedPaidAlarms, 10_000_000));
    classify(CheckId::OrphanedPaidAlarms, evidence, policy())
}

fn witness_quote_authority_rejects_wrong_region_and_recovers() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.1 == Classification::Priced { monthly_savings: 80_000_000 },
{
    let mut invalid = metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1));
    let mut quote = quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000);
    quote.region[3] = b'w';
    invalid.rate_quote = Some(quote);
    let failed = classify(CheckId::UnusedCustomMetrics, invalid, policy());

    let mut recovered = metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1));
    recovered.rate_quote = Some(quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000));
    (failed, classify(CheckId::UnusedCustomMetrics, recovered, policy()))
}

fn witness_unpriced_and_recovered_quote() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.1 == Classification::Priced { monthly_savings: 80_000_000 },
{
    let mut invalid = metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1));
    let mut quote = quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000);
    quote.currency = *b"EUR";
    invalid.rate_quote = Some(quote);
    let failed = classify(CheckId::UnusedCustomMetrics, invalid, policy());

    let mut recovered = metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1));
    recovered.rate_quote = Some(quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000));
    let priced = classify(CheckId::UnusedCustomMetrics, recovered, policy());
    (failed, priced)
}

/// A newer no-rate observation invalidates the former metric and alarm claim;
/// subsequent catalog quotes recover each check using its current quantity.
fn witness_missing_rate_recovery_and_exclusions() -> (result: (
    Classification,
    Classification,
    Classification,
    Classification,
    Classification,
    Classification,
    Classification,
    Classification,
))
    ensures
        result.0 == Classification::Priced { monthly_savings: 80_000_000 },
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.2 == Classification::Priced { monthly_savings: 100_000_000 },
        result.3 == Classification::Excluded(ExclusionReason::Protection),
        result.4 == Classification::Priced { monthly_savings: 30_000_000 },
        result.5 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.6 == Classification::Priced { monthly_savings: 10_000_000 },
        result.7 == Classification::Excluded(ExclusionReason::Protection),
{
    let mut metric_priced = metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(1));
    metric_priced.rate_quote = Some(quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000));
    let mut metric_recovered = metric_ev(50, Some(0), Some(0), Some(30), None, Some(false), Some(1));
    metric_recovered.rate_quote = Some(quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000));
    let mut metric_excluded = metric_ev(40, Some(0), Some(0), Some(30), None, Some(true), Some(1));
    metric_excluded.rate_quote = Some(quote_fixture(CheckId::UnusedCustomMetrics, 2_000_000));

    let mut alarm_priced = alarm_ev(Some(AlarmKind::StandardResolution), Some(false), Some(3),
        Some(0), Some(14), None, Some(false));
    alarm_priced.rate_quote = Some(quote_fixture(CheckId::OrphanedPaidAlarms, 10_000_000));
    let mut alarm_recovered = alarm_ev(Some(AlarmKind::StandardResolution), Some(false), Some(1),
        Some(0), Some(14), None, Some(false));
    alarm_recovered.rate_quote = Some(quote_fixture(CheckId::OrphanedPaidAlarms, 10_000_000));
    let mut alarm_excluded = alarm_ev(Some(AlarmKind::StandardResolution), Some(false), Some(3),
        Some(0), Some(14), None, Some(true));
    alarm_excluded.rate_quote = Some(quote_fixture(CheckId::OrphanedPaidAlarms, 10_000_000));

    (
        classify(CheckId::UnusedCustomMetrics, metric_priced, policy()),
        classify(CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(1)), policy()),
        classify(CheckId::UnusedCustomMetrics, metric_recovered, policy()),
        classify(CheckId::UnusedCustomMetrics, metric_excluded, policy()),
        classify(CheckId::OrphanedPaidAlarms, alarm_priced, policy()),
        classify(CheckId::OrphanedPaidAlarms,
            alarm_ev(Some(AlarmKind::StandardResolution), Some(false), Some(3),
                Some(0), Some(14), None, Some(false)), policy()),
        classify(CheckId::OrphanedPaidAlarms, alarm_recovered, policy()),
        classify(CheckId::OrphanedPaidAlarms, alarm_excluded, policy()),
    )
}

fn witness_missing_rate_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0),
                Some(14),
                None,
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_missing_observation_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingObservation),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, None, Some(0), Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0),
                None,
                Some(10),
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_missing_dependency_scope_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), None, Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                None,
                Some(14),
                Some(10),
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_missing_alarm_fields_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingAlarmKind),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingQuantity),
{
    (
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(None, Some(false), Some(3), Some(0), Some(14), Some(10), Some(false)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                None,
                Some(0),
                Some(14),
                Some(10),
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_missing_protection_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingExclusion),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingExclusion),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), Some(2), None, Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0),
                Some(14),
                Some(10),
                None,
            ),
            policy(),
        ),
    )
}

fn witness_active_counterexamples_not_eligible() -> (result: (
    Classification,
    Classification,
    Classification,
))
    ensures
        result.0 == Classification::NotEligible,
        result.1 == Classification::NotEligible,
        result.2 == Classification::NotEligible,
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(3), Some(0), Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(2), Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(true),
                Some(3),
                Some(0),
                Some(14),
                Some(10),
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_zero_counts_not_eligible() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotEligible,
        result.1 == Classification::NotEligible,
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(0, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(0),
                Some(0),
                Some(14),
                Some(10),
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_composite_alarm_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::Composite),
            Some(false),
            Some(3),
            Some(0),
            Some(14),
            Some(10),
            Some(false),
        ),
        policy(),
    )
}

fn witness_kind_isolation_not_eligible() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotEligible,
        result.1 == Classification::NotEligible,
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0),
                Some(14),
                Some(10),
                Some(false),
            ),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
    )
}

fn witness_protection_excluded() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::Excluded(ExclusionReason::Protection),
        result.1 == Classification::Excluded(ExclusionReason::Protection),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(true), Some(1)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0),
                Some(14),
                Some(10),
                Some(true),
            ),
            policy(),
        ),
    )
}

fn witness_retention_boundary() -> (result: (Classification, Classification, Classification))
    ensures
        result.0 == Classification::Excluded(ExclusionReason::Retention),
        result.1 == (Classification::Priced { monthly_savings: 80_000_000i128 }),
        result.2 == (Classification::Priced { monthly_savings: 30_000_000i128 }),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(15)),
            policy(),
        ),
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(14)),
            policy(),
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(3),
                Some(0),
                Some(14),
                Some(10),
                Some(false),
            ),
            policy(),
        ),
    )
}

fn witness_threshold_either_side_symbolic() {
    assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
}

fn witness_threshold_boundary() -> (result: (Classification, Classification, Classification))
    ensures
        result.0 == (Classification::Priced { monthly_savings: 100i128 }),
        result.1 == (Classification::BelowThreshold { monthly_cost: 99i128 }),
        result.2 == (Classification::Priced { monthly_savings: 101i128 }),
{
    (
        threshold_classification(100, 100),
        threshold_classification(99, 100),
        threshold_classification(101, 100),
    )
}

fn witness_zero_cost_not_priced() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { monthly_cost: 0i128 }),
        result.1 == (Classification::BelowThreshold { monthly_cost: -5i128 }),
{
    (threshold_classification(0, 100), threshold_classification(-5, -10))
}

fn witness_negative_evidence_invalid() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        result.1 == Classification::NotAssessed(NotAssessedReason::InvalidRate),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(-1, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), Some(-2), Some(false), Some(1)),
            policy(),
        ),
    )
}

/// Valid quantities can still overflow the priced multiplication; neither ID
/// may turn that arithmetic failure into a savings claim.
fn witness_overflow_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        result.1 == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    let mut metric_policy = policy();
    metric_policy.max_billable_units = i128::MAX;
    let mut alarm_policy = policy();
    alarm_policy.max_billable_units = i128::MAX;
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(i128::MAX, Some(0), Some(0), Some(30), Some(2), Some(false), Some(1)),
            metric_policy,
        ),
        classify(
            CheckId::OrphanedPaidAlarms,
            alarm_ev(
                Some(AlarmKind::StandardResolution),
                Some(false),
                Some(i128::MAX),
                Some(0),
                Some(14),
                Some(2),
                Some(false),
            ),
            alarm_policy,
        ),
    )
}

/// The arbitrary-input invariant is checked against the actual exec call; the
/// spec assertion is made only after the exec result is bound.
fn witness_priced_requires_proof(check: CheckId, ev: CloudWatchEvidence, policy: CloudWatchPolicy) {
    let cl = classify(check, ev, policy);
    proof {
        assert(cl == classify_spec(check, ev, policy));
        assert(match cl {
            Classification::Priced { .. } => {
                    ev.protection == Some(false)
                        && opt_nonneg(ev.lookback_days)
                        && opt_nonneg(ev.dependency_references)
                        && match ev.rate_quote {
                            Some(quote) => quote_valid_for(check, quote),
                            None => false,
                        }
            },
            _ => true,
        });
    }
    assert(priced_requires_proof(check, ev, policy));
}

fn main() {
}

} // verus!

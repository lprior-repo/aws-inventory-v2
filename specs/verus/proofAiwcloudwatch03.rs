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
    _ignored_legacy_rate: Option<i128>,
    protection: Option<bool>,
    retention: Option<i128>,
) -> (result: CloudWatchEvidence)
    ensures
        result == (CloudWatchEvidence {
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
        metric_reads: Some(0),
        dashboard_references: Some(0),
        metric_queries: Some(0),
        dependency_references: refs,
        alarm_kind: None,
        alarm_metric_present: None,
        alarm_target_exists: None,
        required_notification: None,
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
    _ignored_legacy_rate: Option<i128>,
    protection: Option<bool>,
) -> (result: CloudWatchEvidence)
    ensures
        result == (CloudWatchEvidence {
            resource_kind: ResourceKind::Alarm,
            namespace_class: NamespaceClass::CustomNamespace,
            unused_metric_count: 0i128,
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
        metric_reads: None,
        dashboard_references: None,
        metric_queries: None,
        dependency_references: refs,
        alarm_kind: kind,
        alarm_target_exists: Some(false),
        required_notification: Some(false),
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
        metrics_lookback_days: 90,
        alarms_lookback_days: 14,
        min_retention_days: 15,
        max_billable_units: 100000,
        metrics_flag_threshold: 10_000,
        alarms_flag_threshold: 10_000,
    }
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
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.2 == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(30), Some(2), Some(false), Some(15)),
            policy(),
        ),
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(90), Some(2), Some(false), Some(14)),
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

/// Once classification needs an external catalog quote, this proof target
/// deliberately avoids manufacturing a priced outcome and covers only the
/// no-quote fail-closed boundary; CSV threshold arithmetic remains proved above.
fn witness_quote_must_be_resolved_outside_verus() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(90), None, Some(false), Some(1)),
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

fn witness_invalid_quantity_precedes_absent_rate() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(-1, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
            policy(),
        ),
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(40, Some(0), Some(0), Some(90), None, Some(false), Some(1)),
            policy(),
        ),
    )
}

/// Missing authoritative quotes fail closed before any cost can be published.
fn witness_large_quantities_without_quotes_fail_closed() -> (result: (
    Classification,
    Classification,
))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    let mut metric_policy = policy();
    metric_policy.max_billable_units = i128::MAX;
    let mut alarm_policy = policy();
    alarm_policy.max_billable_units = i128::MAX;
    (
        classify(
            CheckId::UnusedCustomMetrics,
            metric_ev(i128::MAX, Some(0), Some(0), Some(90), Some(2), Some(false), Some(1)),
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

/// A conditional core invariant only: catalog provenance is established by
/// the runtime resolver, not by this standalone pure-classifier proof.
fn witness_priced_requires_resolver_shaped_quote(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
) {
    let cl = classify(check, ev, policy);
    proof {
        assert(cl == classify_spec(check, ev, policy));
        assert(match cl {
            Classification::Priced { .. } => {
                ev.protection == Some(false) && opt_nonneg(ev.lookback_days) && opt_nonneg(
                    ev.dependency_references,
                ) && match ev.rate_quote {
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

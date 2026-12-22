#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch03.rs"]
mod wcloudwatch03;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wcloudwatch03::{classify as classify_with_context, *};

fn classify(check: CheckId, ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> (result:
    Classification)
    ensures
        result == classify_spec(check, ev, policy, "us-east-1", Some((2025, 1, 1))),
{
    classify_with_context(check, ev, policy, "us-east-1", Some((2025, 1, 1)))
}

fn classify_in_region(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
    region: &str,
    observed_on: Option<(u16, u8, u8)>,
) -> (result: Classification)
    ensures
        result == classify_spec(check, ev, policy, region, observed_on),
{
    classify_with_context(check, ev, policy, region, observed_on)
}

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
    _ignored_legacy_rate: Option<i128>,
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

fn witness_missing_observation_not_assessed() {
    proof {
        reveal(classify_spec);
    }
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, None, Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(metric == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            Some(0),
            None,
            None,
            Some(false),
        ),
        policy(),
    );
    assert(alarm == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

fn witness_missing_dependency_scope_not_assessed() {
    proof {
        reveal(classify_spec);
    }
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), None, Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(metric == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
    let alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            None,
            Some(14),
            None,
            Some(false),
        ),
        policy(),
    );
    assert(alarm == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
}

fn witness_missing_alarm_fields_not_assessed() {
    proof {
        reveal(classify_spec);
    }
    let missing_kind = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(None, Some(false), Some(3), Some(0), Some(14), None, Some(false)),
        policy(),
    );
    assert(missing_kind == Classification::NotAssessed(NotAssessedReason::MissingAlarmKind));
    let missing_quantity = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            None,
            Some(0),
            Some(14),
            None,
            Some(false),
        ),
        policy(),
    );
    assert(missing_quantity == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
}

fn witness_missing_protection_not_assessed() {
    proof {
        reveal(classify_spec);
    }
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(0), Some(30), None, None, Some(1)),
        policy(),
    );
    assert(metric == Classification::NotAssessed(NotAssessedReason::MissingExclusion));
    let alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            Some(0),
            Some(14),
            None,
            None,
        ),
        policy(),
    );
    assert(alarm == Classification::NotAssessed(NotAssessedReason::MissingExclusion));
}

fn witness_active_counterexamples_not_eligible() {
    proof {
        reveal(classify_spec);
    }
    let datapoints = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(3), Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(datapoints == Classification::NotEligible);
    let dependent_metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(2), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(dependent_metric == Classification::NotEligible);
    let active_alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(true),
            Some(3),
            Some(0),
            Some(14),
            None,
            Some(false),
        ),
        policy(),
    );
    assert(active_alarm == Classification::NotEligible);
}

fn witness_zero_counts_not_eligible() {
    proof {
        reveal(classify_spec);
    }
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(0, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(metric == Classification::NotEligible);
    let alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(0),
            Some(0),
            Some(14),
            None,
            Some(false),
        ),
        policy(),
    );
    assert(alarm == Classification::NotEligible);
}

fn witness_composite_alarm_not_eligible() {
    proof {
        reveal(classify_spec);
    }
    let result = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::Composite),
            Some(false),
            Some(3),
            Some(0),
            Some(14),
            None,
            Some(false),
        ),
        policy(),
    );
    assert(result == Classification::NotEligible);
}

fn witness_kind_isolation_not_eligible() {
    proof {
        reveal(classify_spec);
    }
    let metric_check_on_alarm = classify(
        CheckId::UnusedCustomMetrics,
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
    );
    assert(metric_check_on_alarm == Classification::NotEligible);
    let alarm_check_on_metric = classify(
        CheckId::OrphanedPaidAlarms,
        metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(alarm_check_on_metric == Classification::NotEligible);
}

fn witness_protection_excluded() {
    proof {
        reveal(classify_spec);
    }
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(0), Some(30), None, Some(true), Some(1)),
        policy(),
    );
    assert(metric == Classification::Excluded(ExclusionReason::Protection));
    let alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(3),
            Some(0),
            Some(14),
            None,
            Some(true),
        ),
        policy(),
    );
    assert(alarm == Classification::Excluded(ExclusionReason::Protection));
}

fn witness_retention_boundary() {
    proof {
        reveal(classify_spec);
    }
    let retained = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(15)),
        policy(),
    );
    assert(retained == Classification::Excluded(ExclusionReason::Retention));
    let below_boundary_without_rate = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(14)),
        policy(),
    );
    assert(below_boundary_without_rate == Classification::NotAssessed(
        NotAssessedReason::MissingRate,
    ));
    let alarm_without_rate = classify(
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
    );
    assert(alarm_without_rate == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_threshold_either_side_symbolic() {
    proof {
        reveal(threshold_classification_spec);
        assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
    }
}

fn witness_quote_must_be_resolved_outside_verus() {
    proof {
        reveal(classify_spec);
    }
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(metric == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let alarm = classify(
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
    );
    assert(alarm == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_wrong_quote_region_and_date_fail_closed(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
)
    requires
        match ev.rate_quote {
            Some(quote) => quote_matches_context_spec(check, quote, "us-east-1", Some((2025, 1, 1)))
                && quote_valid_for(check, quote),
            None => false,
        },
        match classify_spec(check, ev, policy, "us-east-1", Some((2025, 1, 1))) {
            Classification::Priced { .. } | Classification::BelowThreshold { .. } => true,
            _ => false,
        },
{
    proof {
        reveal(classify_spec);
        reveal(classify_core_spec);
    }
    let quote = match ev.rate_quote {
        Some(quote) => quote,
        None => return,
    };
    let correct_result = classify_with_context(check, ev, policy, "us-east-1", Some((2025, 1, 1)));
    proof {
        assert(match classify_core_spec(check, ev, policy) {
            Classification::Priced { .. } | Classification::BelowThreshold { .. } => true,
            _ => false,
        });
    }
    assert(correct_result == classify_spec(check, ev, policy, "us-east-1", Some((2025, 1, 1))));
    assert(match correct_result {
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => true,
        _ => false,
    });
    proof {
        quote_region_mismatch(check, quote);
    }
    let wrong_region_matches = quote.matches_context(check, "x", (2025, 1, 1));
    assert(!wrong_region_matches);
    let wrong_region_result = classify_with_context(check, ev, policy, "x", Some((2025, 1, 1)));
    assert(wrong_region_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    proof {
        quote_date_mismatch(check, quote);
    }
    let wrong_date_matches = quote.matches_context(check, "us-east-1", (2025, 1, 2));
    assert(!wrong_date_matches);
    let wrong_date_result = classify_with_context(
        check,
        ev,
        policy,
        "us-east-1",
        Some((2025, 1, 2)),
    );
    assert(wrong_date_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    proof {
        quote_missing_date(check, quote);
    }
    let missing_date_result = classify_with_context(check, ev, policy, "us-east-1", None);
    assert(missing_date_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_threshold_boundary() {
    proof {
        reveal(threshold_classification_spec);
    }
    let at = threshold_classification(10_000i128, 10_000i128);
    assert(at == Classification::Priced { monthly_savings: 10_000i128 });
    let below = threshold_classification(9_999i128, 10_000i128);
    assert(below == Classification::BelowThreshold { monthly_cost: 9_999i128 });
    let above = threshold_classification(10_001i128, 10_000i128);
    assert(above == Classification::Priced { monthly_savings: 10_001i128 });
}

fn witness_zero_cost_not_priced() {
    proof {
        reveal(threshold_classification_spec);
    }
    let zero = threshold_classification(0, 100);
    assert(zero == Classification::BelowThreshold { monthly_cost: 0 });
    let negative = threshold_classification(-5, -10);
    assert(negative == Classification::BelowThreshold { monthly_cost: -5i128 });
}

fn witness_invalid_quantity_precedes_absent_rate() {
    proof {
        reveal(classify_spec);
    }
    let invalid = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(-1, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(invalid == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let absent_rate = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(40, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
        policy(),
    );
    assert(absent_rate == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_large_quantities_without_quotes_fail_closed() {
    proof {
        reveal(classify_spec);
    }
    let mut metric_policy = policy();
    metric_policy.max_billable_units = i128::MAX;
    let metric = classify(
        CheckId::UnusedCustomMetrics,
        metric_ev(i128::MAX, Some(0), Some(0), Some(30), None, Some(false), Some(1)),
        metric_policy,
    );
    assert(metric == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let mut alarm_policy = policy();
    alarm_policy.max_billable_units = i128::MAX;
    let alarm = classify(
        CheckId::OrphanedPaidAlarms,
        alarm_ev(
            Some(AlarmKind::StandardResolution),
            Some(false),
            Some(i128::MAX),
            Some(0),
            Some(14),
            None,
            Some(false),
        ),
        alarm_policy,
    );
    assert(alarm == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_priced_requires_resolver_shaped_quote(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
    region: &str,
    observed_on: Option<(u16, u8, u8)>,
) {
    proof {
        reveal(classify_spec);
        reveal(classify_core_spec);
        reveal(classify_metric_spec);
        reveal(classify_alarm_spec);
        reveal(metric_signal_spec);
        reveal(alarm_signal_spec);
        reveal(priced_requires_proof);
    }
    let cl = classify_in_region(check, ev, policy, region, observed_on);
    proof {
        assert(priced_requires_proof(check, ev, policy, region, observed_on));
        assert(match cl {
            Classification::Priced { .. } => {
                ev.protection == Some(false) && opt_nonneg(ev.lookback_days) && opt_nonneg(
                    ev.dependency_references,
                ) && match ev.rate_quote {
                    Some(quote) => quote_matches_context_spec(check, quote, region, observed_on),
                    None => false,
                }
            },
            _ => true,
        });
    }
}

fn main() {
}

}

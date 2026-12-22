#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch04.rs"]
mod wcloudwatch04;

use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wcloudwatch04::*;

pub fn witness_classifier_and_pricing_arithmetic() {
    let dashboard = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::Dashboard,
        last_update_days_ago: Some(91),
        last_delivery_days_ago: Some(0),
        monthly_metric_records: Some(0),
        cleanup_protected_or_retained: Some(false),
    };
    let dashboard_result = classify(
        CheckId::DormantDashboard,
        dashboard,
        CloudWatchPolicy::default_policy(),
        StreamRates::unresolved(),
    );
    assert(dashboard_result == Classification::UnpricedHygiene);
    let monthly_cost = stream_monthly_cost(1_000_000i128, Some(3_000_000i128));
    assert(monthly_cost == Ok(3_000_000_000i128));
    let priced_at_threshold = threshold_classification(3_000_000_000i128, 100_000_000i128);
    assert(priced_at_threshold == (Classification::Priced { monthly_savings: 3_000_000_000i128 }));
}

pub fn witness_publication_time_helper_only() {
    let rejected_future = publication_time_available(true, 86_399u32, 43_200u32);
    assert(!rejected_future);
    let accepted_equal = publication_time_available(true, 43_200u32, 43_200u32);
    assert(accepted_equal);
    let accepted_before = publication_time_available(true, 43_199u32, 43_200u32);
    assert(accepted_before);
    let rejected_date = publication_time_available(false, 0u32, 86_399u32);
    assert(!rejected_date);
}

pub fn witness_classifier_unresolved_synthetic_rate_is_not_priced() {
    let stream = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(8),
        monthly_metric_records: Some(1_000_000),
        cleanup_protected_or_retained: Some(false),
    };
    let result = classify(
        CheckId::UnusedMetricStream,
        stream,
        CloudWatchPolicy::default_policy(),
        StreamRates::unresolved(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

pub fn witness_classifier_missing_dependencies() {
    let missing_protection = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(8),
        monthly_metric_records: Some(1_000_000),
        cleanup_protected_or_retained: None,
    };
    let missing_records = CloudWatchResourceEvidence {
        cleanup_protected_or_retained: Some(false),
        monthly_metric_records: None,
        ..missing_protection
    };
    let missing_protection_result = classify(
        CheckId::UnusedMetricStream,
        missing_protection,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000i128),
    );
    assert(missing_protection_result == Classification::NotAssessed(
        NotAssessedReason::MissingProtectionStatus,
    ));
    let missing_records_result = classify(
        CheckId::UnusedMetricStream,
        missing_records,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000i128),
    );
    assert(missing_records_result == Classification::NotAssessed(
        NotAssessedReason::MissingRecordQuantity,
    ));
}

pub fn witness_classifier_active_and_protected() {
    let active = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(7),
        monthly_metric_records: Some(1_000_000),
        cleanup_protected_or_retained: Some(false),
    };
    let protected = CloudWatchResourceEvidence {
        cleanup_protected_or_retained: Some(true),
        ..active
    };
    let active_result = classify(
        CheckId::UnusedMetricStream,
        active,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000i128),
    );
    assert(active_result == Classification::NotEligible);
    let protected_result = classify(
        CheckId::UnusedMetricStream,
        protected,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000i128),
    );
    assert(protected_result == Classification::NotEligible);
}

pub fn witness_production_cost_boundaries() {
    let exact_thousand = stream_monthly_cost(1000i128, Some(3_000_000i128));
    assert(exact_thousand == Ok(3_000_000i128));
    let partial_thousand = stream_monthly_cost(1001i128, Some(3_000_000i128));
    assert(partial_thousand == Ok(6_000_000i128));
    let missing_rate = stream_monthly_cost(1i128, None);
    assert(missing_rate == Err(NotAssessedReason::MissingRate));
    let invalid_rate = stream_monthly_cost(1i128, Some(-1i128));
    assert(invalid_rate == Err(NotAssessedReason::InvalidRate));
    let overflow = stream_monthly_cost(i128::MAX, Some(i128::MAX));
    assert(overflow == Err(NotAssessedReason::ArithmeticOverflow));
}

pub fn witness_classifier_threshold_equality_with_synthetic_rate() {
    let stream = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(8),
        monthly_metric_records: Some(34_000),
        cleanup_protected_or_retained: Some(false),
    };
    let policy = CloudWatchPolicy {
        stream_flag_threshold: 102_000_000,
        ..CloudWatchPolicy::default_policy()
    };
    let result = classify(
        CheckId::UnusedMetricStream,
        stream,
        policy,
        StreamRates::resolved_for_test(3_000_000),
    );
    assert(result == (Classification::Priced { monthly_savings: 102_000_000 }));
}

pub fn witness_production_threshold_boundaries() {
    let at_threshold = threshold_classification(102_000_000i128, 102_000_000i128);
    assert(at_threshold == (Classification::Priced { monthly_savings: 102_000_000i128 }));
    let below_threshold = threshold_classification(99_000_000i128, 102_000_000i128);
    assert(below_threshold == Classification::BelowThreshold { monthly_cost: 99_000_000i128 });
}

fn main() {
}

}

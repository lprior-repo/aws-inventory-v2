#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch04.rs"]
mod wcloudwatch04;

use vstd::prelude::*;
use wcloudwatch04::*;

verus! {

/// This proof constrains the production classifier only. `resolved_for_test`
/// is deliberately synthetic and establishes no claim about offer resolution,
/// resource/time binding, or the public observation-to-result path. The latter
/// is covered by consumer tests, not this Verus target.
pub fn witness_classifier_only_with_test_rates() {
    let dashboard = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::Dashboard,
        last_update_days_ago: Some(91),
        last_delivery_days_ago: Some(0),
        monthly_metric_records: Some(0),
        cleanup_protected_or_retained: Some(false),
    };
    let stream = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(8),
        monthly_metric_records: Some(1_000_000),
        cleanup_protected_or_retained: Some(false),
    };
    assert(classify(
        CheckId::DormantDashboard,
        dashboard,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000),
    ) == Classification::UnpricedHygiene);
    assert(classify(
        CheckId::UnusedMetricStream,
        stream,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000),
    ) == (Classification::Priced { monthly_savings: 3_000_000_000 }));
}

/// Proves the extracted production comparison helper, not the cfg-excluded
/// price-index resolver that calls it.
pub fn witness_publication_time_helper_only() {
    assert(!wcloudwatch04::publication_time_available(true, 86_399, 43_200));
    assert(wcloudwatch04::publication_time_available(true, 43_200, 43_200));
    assert(wcloudwatch04::publication_time_available(true, 43_199, 43_200));
    assert(!wcloudwatch04::publication_time_available(false, 0, 86_399));
}

pub fn witness_production_unresolved_rate_is_not_priced() {
    let stream = CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(8),
        monthly_metric_records: Some(1_000_000),
        cleanup_protected_or_retained: Some(false),
    };
    assert(classify(
        CheckId::UnusedMetricStream,
        stream,
        CloudWatchPolicy::default_policy(),
        StreamRates::unresolved(),
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

pub fn witness_production_missing_dependencies() {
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
    assert(classify(
        CheckId::UnusedMetricStream,
        missing_protection,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus));
    assert(classify(
        CheckId::UnusedMetricStream,
        missing_records,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity));
}

pub fn witness_production_active_and_protected() {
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
    assert(classify(
        CheckId::UnusedMetricStream,
        active,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000),
    ) == Classification::NotEligible);
    assert(classify(
        CheckId::UnusedMetricStream,
        protected,
        CloudWatchPolicy::default_policy(),
        StreamRates::resolved_for_test(3_000_000),
    ) == Classification::NotEligible);
}

pub fn witness_production_cost_boundaries() {
    assert(stream_monthly_cost(1000, Some(3_000_000i128)) == Ok(3_000_000i128));
    assert(stream_monthly_cost(1001, Some(3_000_000i128)) == Ok(6_000_000i128));
    assert(stream_monthly_cost(1, None) == Err(NotAssessedReason::MissingRate));
    assert(stream_monthly_cost(1, Some(-1i128)) == Err(NotAssessedReason::InvalidRate));
    assert(stream_monthly_cost(i128::MAX, Some(3_000_000i128)) == Err(
        NotAssessedReason::ArithmeticOverflow,
    ));
}

pub fn witness_production_threshold_boundaries() {
    // The indexed test offer is $0.003 per update, or 3,000,000 USD micros
    // per thousand. 34,000 records derive the exact 102,000,000 threshold.
    assert(stream_monthly_cost(34_000, Some(3_000_000i128)) == Ok(102_000_000i128));
    assert(stream_monthly_cost(33_000, Some(3_000_000i128)) == Ok(99_000_000i128));
    assert(threshold_classification(102_000_000, 102_000_000) == (Classification::Priced {
        monthly_savings: 102_000_000,
    }));
    assert(threshold_classification(99_000_000, 102_000_000) == Classification::BelowThreshold {
        monthly_cost: 99_000_000,
    });
}

fn main() {
}

} // verus!

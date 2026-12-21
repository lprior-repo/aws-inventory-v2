#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother06.rs"]
mod wother06;

use vstd::prelude::*;
use wother06::*;

verus! {

/// Deployed MQ example: zero concurrent connections on every day of the
/// complete 30-day lookback => FindingUnpriced for the MQ ID only.
fn witness_mq_unpriced() {
    let ev = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(0i64),
        protected: false,
    };
    let result = classify(CheckId::UnusedMqBroker, ev);
    assert(result == Classification::FindingUnpriced);
}

/// Deployed DocumentDB example: CPU utilization at most 1 percent every day
/// of the complete lookback => FindingUnpriced for the DocDB ID only.
fn witness_docdb_unpriced() {
    let ev = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(DOCDB_IDLE_THRESHOLD_MILLI),
        protected: false,
    };
    let result = classify(CheckId::IdleDocumentDbCluster, ev);
    assert(result == Classification::FindingUnpriced);
}

/// Missing evidence stays unknown: an unproven dependency scope is
/// NotAssessed(MissingScope) — never a zero, never a savings claim.
fn witness_missing_scope_not_assessed() {
    let ev = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: false,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(0i64),
        protected: false,
    };
    let result = classify(CheckId::UnusedMqBroker, ev);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingScope));
}

/// The deployed DocDB policy also fails closed when dependency scope is unknown.
fn witness_docdb_missing_scope_not_assessed() {
    let ev = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: false,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(DOCDB_IDLE_THRESHOLD_MILLI),
        protected: false,
    };
    let result = classify(CheckId::IdleDocumentDbCluster, ev);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingScope));
}

/// A partial lookback window is NotAssessed(MissingInterval): the finding
/// requires the full interval, not a sample of it.
fn witness_missing_interval_not_assessed() {
    let partial = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: 29u16,
        window_complete: false,
        max_value: Some(0i64),
        protected: false,
    };
    let partial_result = classify(CheckId::UnusedMqBroker, partial);
    assert(partial_result == Classification::NotAssessed(NotAssessedReason::MissingInterval));
    let absent = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: 0u16,
        window_complete: false,
        max_value: None,
        protected: false,
    };
    let absent_result = classify(CheckId::IdleDocumentDbCluster, absent);
    assert(absent_result == Classification::NotAssessed(NotAssessedReason::MissingInterval));
}

/// Active counterexample: a positive maximum on the full window never
/// matches. MQ needs exactly zero, so one connection is NotEligible.
fn witness_active_counterexample_not_eligible() {
    let active = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(1000i64),
        protected: false,
    };
    let result = classify(CheckId::UnusedMqBroker, active);
    assert(result == Classification::NotEligible);
}

/// A non-matching deployed resource kind is NotEligible for both check IDs.
fn witness_kind_isolation() {
    let ev = Evidence {
        kind: ResourceKind::Other,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(0i64),
        protected: false,
    };
    let mq_result = classify(CheckId::UnusedMqBroker, ev);
    assert(mq_result == Classification::NotEligible);
    let docdb_result = classify(CheckId::IdleDocumentDbCluster, ev);
    assert(docdb_result == Classification::NotEligible);
}

/// Thresholds are checked on the deployed classifier for each ID at both sides.
fn witness_threshold_either_side() {
    let mq_idle = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(0i64),
        protected: false,
    };
    let mq_idle_result = classify(CheckId::UnusedMqBroker, mq_idle);
    assert(mq_idle_result == Classification::FindingUnpriced);
    let mq_active = Evidence { max_value: Some(1i64), ..mq_idle };
    let mq_active_result = classify(CheckId::UnusedMqBroker, mq_active);
    assert(mq_active_result == Classification::NotEligible);

    let docdb_idle = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(1_000i64),
        protected: false,
    };
    let docdb_idle_result = classify(CheckId::IdleDocumentDbCluster, docdb_idle);
    assert(docdb_idle_result == Classification::FindingUnpriced);
    let docdb_active = Evidence { max_value: Some(1_001i64), ..docdb_idle };
    let docdb_active_result = classify(CheckId::IdleDocumentDbCluster, docdb_active);
    assert(docdb_active_result == Classification::NotEligible);
}

/// Boundary exactness: DocDB at exactly 1 percent flags, at one thousandth
/// above that the cluster is active and does not.
fn witness_threshold_boundary() {
    let at = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(DOCDB_IDLE_THRESHOLD_MILLI),
        protected: false,
    };
    let at_result = classify(CheckId::IdleDocumentDbCluster, at);
    assert(at_result == Classification::FindingUnpriced);
    let above = Evidence { max_value: Some(1_001i64), ..at };
    let above_result = classify(CheckId::IdleDocumentDbCluster, above);
    assert(above_result == Classification::NotEligible);
}

/// A negative observation is InvalidValue, never idle, never priced.
fn witness_negative_value_invalid() {
    let ev = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(-1i64),
        protected: false,
    };
    let result = classify(CheckId::IdleDocumentDbCluster, ev);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidValue));
}

/// An absent signal value is MissingSignal: unknown stays unknown and is
/// never recast as zero or as a savings claim.
fn witness_missing_signal_not_assessed() {
    let ev = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: None,
        protected: false,
    };
    let result = classify(CheckId::IdleDocumentDbCluster, ev);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingSignal));
}

/// Matching kind, unit, and numeric threshold are insufficient unless the
/// exact source metric and aggregation statistic match the policy too.
fn witness_wrong_metric_is_not_assessed() {
    let wrong = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(0i64),
        protected: false,
    };
    let wrong = Evidence { metric: MetricId::DocumentDbCpuUtilizationMaximum, ..wrong };
    let result = classify(CheckId::UnusedMqBroker, wrong);
    assert(result == Classification::NotAssessed(NotAssessedReason::WrongSignal));
}

/// Protection or retention flags are provenance only: they never turn an
/// idle finding into a non-finding nor gate the classification.
fn witness_protection_does_not_gate() {
    let ev = Evidence {
        kind: ResourceKind::AmazonMqBroker,
        scope_matches: true,
        signal: Signal::Connections,
        unit: SignalUnit::Count,
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        observed_days: LOOKBACK_DAYS,
        window_complete: true,
        max_value: Some(0i64),
        protected: true,
    };
    let result = classify(CheckId::UnusedMqBroker, ev);
    assert(result == Classification::FindingUnpriced);
}

fn main() {
}

} // verus!

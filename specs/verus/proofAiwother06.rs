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
        max_value: Some(0),
        protected: false,
    };
    assert(classify_spec(CheckId::UnusedMqBroker, ev) == Classification::FindingUnpriced);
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
    assert(classify_spec(CheckId::IdleDocumentDbCluster, ev) == Classification::FindingUnpriced);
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
        max_value: Some(0),
        protected: false,
    };
    assert(classify_spec(CheckId::UnusedMqBroker, ev) == Classification::NotAssessed(
        NotAssessedReason::MissingScope,
    ));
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
    assert(classify_spec(CheckId::IdleDocumentDbCluster, ev) == Classification::NotAssessed(
        NotAssessedReason::MissingScope,
    ));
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
        observed_days: 29,
        window_complete: false,
        max_value: Some(0),
        protected: false,
    };
    assert(classify_spec(CheckId::UnusedMqBroker, partial) == Classification::NotAssessed(
        NotAssessedReason::MissingInterval,
    ));
    let absent = Evidence {
        kind: ResourceKind::DocumentDbCluster,
        scope_matches: true,
        signal: Signal::CpuPercent,
        unit: SignalUnit::Percent,
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        observed_days: 0,
        window_complete: false,
        max_value: None,
        protected: false,
    };
    assert(classify_spec(CheckId::IdleDocumentDbCluster, absent) == Classification::NotAssessed(
        NotAssessedReason::MissingInterval,
    ));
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
        max_value: Some(1000),
        protected: false,
    };
    assert(classify_spec(CheckId::UnusedMqBroker, active) == Classification::NotEligible);
}

/// Check-ID isolation, proven symbolically for every evidence/kind pair:
/// a non-matching kind is always NotEligible, for both IDs.
fn witness_kind_isolation() {
    assert(forall|ev: Evidence|
        ev.kind != ResourceKind::AmazonMqBroker ==> classify_spec(CheckId::UnusedMqBroker, ev)
            == Classification::NotEligible);
    assert(forall|ev: Evidence|
        ev.kind != ResourceKind::DocumentDbCluster ==> classify_spec(
            CheckId::IdleDocumentDbCluster,
            ev,
        ) == Classification::NotEligible);
}

/// Either-side invariant uses the threshold selected by this check's own
/// production rule; no caller-supplied threshold can weaken the proof.
fn witness_threshold_either_side_symbolic() {
    assert(forall|id: CheckId, ev: Evidence|
        kinds_match(rule_for_spec(id), ev) && scope_proven(ev) && interval_complete(
            rule_for_spec(id),
            ev,
        ) && signal_matches(rule_for_spec(id), ev) ==> match ev.max_value {
            None => classify_spec(id, ev) == Classification::NotAssessed(
                NotAssessedReason::MissingSignal,
            ),
            Some(max) if max < 0 => classify_spec(id, ev) == Classification::NotAssessed(
                NotAssessedReason::InvalidValue,
            ),
            Some(max) if max > rule_for_spec(id).idle_threshold_milli => classify_spec(id, ev)
                == Classification::NotEligible,
            Some(max) if max >= 0 && max <= rule_for_spec(id).idle_threshold_milli => classify_spec(
                id,
                ev,
            ) == Classification::FindingUnpriced,
            Some(_) => false,
        });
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
    assert(classify_spec(CheckId::IdleDocumentDbCluster, at) == Classification::FindingUnpriced);
    let above = Evidence { max_value: Some(DOCDB_IDLE_THRESHOLD_MILLI + 1), ..at };
    assert(classify_spec(CheckId::IdleDocumentDbCluster, above) == Classification::NotEligible);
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
        max_value: Some(-1),
        protected: false,
    };
    assert(classify_spec(CheckId::IdleDocumentDbCluster, ev) == Classification::NotAssessed(
        NotAssessedReason::InvalidValue,
    ));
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
    assert(classify_spec(CheckId::IdleDocumentDbCluster, ev) == Classification::NotAssessed(
        NotAssessedReason::MissingSignal,
    ));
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
        max_value: Some(0),
        protected: false,
    };
    let wrong = Evidence { metric: MetricId::DocumentDbCpuUtilizationMaximum, ..wrong };
    assert(classify(CheckId::UnusedMqBroker, wrong) == Classification::NotAssessed(
        NotAssessedReason::WrongSignal,
    ));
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
        max_value: Some(0),
        protected: true,
    };
    assert(classify_spec(CheckId::UnusedMqBroker, ev) == Classification::FindingUnpriced);
}

fn main() {
}

} // verus!

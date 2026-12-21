#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wdynamodb04.rs"]
mod wdynamodb04;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {
    use wdynamodb04::*;

    fn global(latency: Option<i128>, interval: Option<i128>) -> (r: DynamoDbEvidence)
        ensures r.resource_kind == ResourceKind::GlobalTable,
              r.dependency_scope_complete,
              r.replica_count == Some(2),
              r.replication_latency_ms == latency,
              r.observed_interval_ms == interval,
    {
        DynamoDbEvidence {
            resource_kind: ResourceKind::GlobalTable,
            observed_interval_ms: interval,
            dependency_scope_complete: true,
            replica_count: Some(2),
            replication_latency_ms: latency,
            stream_enabled: None,
            active_consumer_count: None,
            iterator_age_ms: None,
        }
    }

    fn stream(consumers: Option<i128>, age: Option<i128>, interval: Option<i128>) -> (r: DynamoDbEvidence)
        ensures r.resource_kind == ResourceKind::Stream,
              r.dependency_scope_complete,
              r.stream_enabled == Some(true),
              r.active_consumer_count == consumers,
              r.iterator_age_ms == age,
              r.observed_interval_ms == interval,
    {
        DynamoDbEvidence {
            resource_kind: ResourceKind::Stream,
            observed_interval_ms: interval,
            dependency_scope_complete: true,
            replica_count: None,
            replication_latency_ms: None,
            stream_enabled: Some(true),
            active_consumer_count: consumers,
            iterator_age_ms: age,
        }
    }

    /// The executable production classifier matches only the stale-replica ID.
    fn witness_stale_global_replica() {
        let p = Policy::standard();
        let e = global(Some(p.stale_latency_ms), Some(p.lookback_ms));
        assert(classify(CheckId::StaleGlobalReplica, e, p) == Classification::ReviewReplica);
        assert(classify(CheckId::UnconsumedStreamRetention, e, p) == Classification::NotEligible);
    }

    /// The executable production classifier matches only the stream-retention ID.
    fn witness_unconsumed_stream() {
        let p = Policy::standard();
        let e = stream(Some(0), Some(p.stream_retention_ms), Some(p.lookback_ms));
        assert(classify(CheckId::UnconsumedStreamRetention, e, p) == Classification::ReviewStream);
        assert(classify(CheckId::StaleGlobalReplica, e, p) == Classification::NotEligible);
    }

    /// Missing observations and incomplete consumer scope never become guidance.
    fn witness_required_evidence_and_active_counterexamples() {
        let p = Policy::standard();
        let missing = global(None, Some(p.lookback_ms));
        assert(classify(CheckId::StaleGlobalReplica, missing, p)
            == Classification::NotAssessed(NotAssessedReason::MissingSignal));
        let absent_interval = stream(Some(0), Some(p.stream_retention_ms), None);
        assert(classify(CheckId::UnconsumedStreamRetention, absent_interval, p)
            == Classification::NotAssessed(NotAssessedReason::MissingObservation));
        let active = stream(Some(1), Some(p.stream_retention_ms), Some(p.lookback_ms));
        assert(classify(CheckId::UnconsumedStreamRetention, active, p) == Classification::NotEligible);
        let incomplete = DynamoDbEvidence { dependency_scope_complete: false, ..active };
        assert(classify(CheckId::UnconsumedStreamRetention, incomplete, p)
            == Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope));
    }

    /// Both cutoff boundaries are inclusive at the threshold, and the immediately
    /// preceding millisecond is not a match.
    fn witness_boundaries() {
        let p = Policy::standard();
        assert(classify(CheckId::StaleGlobalReplica,
            global(Some(p.stale_latency_ms - 1), Some(p.lookback_ms)), p) == Classification::NotEligible);
        assert(classify(CheckId::StaleGlobalReplica,
            global(Some(p.stale_latency_ms), Some(p.lookback_ms)), p) == Classification::ReviewReplica);
        assert(classify(CheckId::UnconsumedStreamRetention,
            stream(Some(0), Some(p.stream_retention_ms - 1), Some(p.lookback_ms)), p) == Classification::NotEligible);
        assert(classify(CheckId::UnconsumedStreamRetention,
            stream(Some(0), Some(p.stream_retention_ms), Some(p.lookback_ms)), p) == Classification::ReviewStream);
    }

    fn main() {}
}

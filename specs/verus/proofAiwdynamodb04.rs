#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wdynamodb04.rs"]
mod wdynamodb04;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use wdynamodb04::*;

fn global(latency: Option<i128>, interval: Option<i128>) -> (r: DynamoDbEvidence)
    ensures
        r.resource_kind == ResourceKind::GlobalTable,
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

fn stream(consumers: Option<i128>, age: Option<i128>, interval: Option<i128>) -> (r:
    DynamoDbEvidence)
    ensures
        r.resource_kind == ResourceKind::Stream,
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

fn witness_stale_global_replica() {
    let p = Policy::standard();
    assert(p == wdynamodb04::policy_standard_spec());
    let stale = p.stale_latency_ms();
    assert(stale == 900_000);
    let lookback = p.lookback_ms();
    assert(lookback == 3_600_000);
    let e = global(Some(stale), Some(lookback));
    let stale = classify(CheckId::StaleGlobalReplica, e, p);
    assert(stale == Classification::ReviewReplica);
    let stream = classify(CheckId::UnconsumedStreamRetention, e, p);
    assert(stream == Classification::NotEligible);
}

fn witness_unconsumed_stream() {
    let p = Policy::standard();
    assert(p == wdynamodb04::policy_standard_spec());
    let retention = p.stream_retention_ms();
    assert(retention == 86_400_000);
    let lookback = p.lookback_ms();
    assert(lookback == 3_600_000);
    let e = stream(Some(0), Some(retention), Some(lookback));
    let stream = classify(CheckId::UnconsumedStreamRetention, e, p);
    assert(stream == Classification::ReviewStream);
    let stale = classify(CheckId::StaleGlobalReplica, e, p);
    assert(stale == Classification::NotEligible);
}

fn witness_required_evidence_and_active_counterexamples() {
    let p = Policy::standard();
    let missing = global(None, Some(p.lookback_ms()));
    let missing_result = classify(CheckId::StaleGlobalReplica, missing, p);
    assert(missing_result == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    let absent_interval = stream(Some(0), Some(p.stream_retention_ms()), None);
    let interval_result = classify(CheckId::UnconsumedStreamRetention, absent_interval, p);
    assert(interval_result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let active = stream(Some(1), Some(p.stream_retention_ms()), Some(p.lookback_ms()));
    let active_result = classify(CheckId::UnconsumedStreamRetention, active, p);
    assert(active_result == Classification::NotEligible);
    let incomplete = DynamoDbEvidence { dependency_scope_complete: false, ..active };
    let scope_result = classify(CheckId::UnconsumedStreamRetention, incomplete, p);
    assert(scope_result == Classification::NotAssessed(
        NotAssessedReason::IncompleteDependencyScope,
    ));
}

fn witness_boundaries() {
    reveal(classify_spec);
    reveal(classify_stale_global_replica_input_spec);
    reveal(classify_unconsumed_stream_retention_input_spec);
    reveal(policy_stale_latency_ms_spec);
    reveal(policy_lookback_ms_spec);
    reveal(policy_stream_retention_ms_spec);
    let p = Policy::standard();
    let stale_below = classify(
        CheckId::StaleGlobalReplica,
        global(Some(899_999), Some(p.lookback_ms())),
        p,
    );
    assert(stale_below == Classification::NotEligible);
    let stale_at = classify(
        CheckId::StaleGlobalReplica,
        global(Some(900_000), Some(p.lookback_ms())),
        p,
    );
    assert(stale_at == Classification::ReviewReplica);
    let stream_below = classify(
        CheckId::UnconsumedStreamRetention,
        stream(Some(0), Some(86_399_999), Some(p.lookback_ms())),
        p,
    );
    assert(stream_below == Classification::NotEligible);
    let stream_at = classify(
        CheckId::UnconsumedStreamRetention,
        stream(Some(0), Some(86_400_000), Some(p.lookback_ms())),
        p,
    );
    assert(stream_at == Classification::ReviewStream);
}

fn main() {
}

}

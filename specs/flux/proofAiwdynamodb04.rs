#[path = "../../crates/assessment/src/waste/wdynamodb04/flux_core.rs"]
mod dynamodb_core;

use dynamodb_core::{ReplicaDecisionInput, StreamDecisionInput};

#[cfg_attr(flux, flux::sig(fn(kind_matches: bool[@kind], scope_complete: bool[@scope], interval_present: bool[@interval_present_idx], interval: i128[@interval_idx], replicas_present: bool[@replicas_present_idx], replicas: i128[@replicas_idx], latency_present: bool[@latency_present_idx], latency: i128[@latency_idx], stale_latency_ms: i128[@stale], lookback_ms: i128[@lookback]) -> ReplicaDecisionInput[kind, scope, interval_present_idx, interval_idx, replicas_present_idx, replicas_idx, latency_present_idx, latency_idx, stale, lookback]))]
fn replica(
    kind_matches: bool,
    scope_complete: bool,
    interval_present: bool,
    interval: i128,
    replicas_present: bool,
    replicas: i128,
    latency_present: bool,
    latency: i128,
    stale_latency_ms: i128,
    lookback_ms: i128,
) -> ReplicaDecisionInput {
    ReplicaDecisionInput {
        kind_matches,
        scope_complete,
        interval_present,
        interval,
        replicas_present,
        replicas,
        latency_present,
        latency,
        stale_latency_ms,
        lookback_ms,
    }
}

#[cfg_attr(flux, flux::sig(fn(kind_matches: bool[@kind], scope_complete: bool[@scope], interval_present: bool[@interval_present_idx], interval: i128[@interval_idx], enabled_present: bool[@enabled_present_idx], enabled: bool[@enabled_idx], consumers_present: bool[@consumers_present_idx], consumers: i128[@consumers_idx], age_present: bool[@age_present_idx], age: i128[@age_idx], stream_retention_ms: i128[@retention], lookback_ms: i128[@lookback]) -> StreamDecisionInput[kind, scope, interval_present_idx, interval_idx, enabled_present_idx, enabled_idx, consumers_present_idx, consumers_idx, age_present_idx, age_idx, retention, lookback]))]
fn stream(
    kind_matches: bool,
    scope_complete: bool,
    interval_present: bool,
    interval: i128,
    enabled_present: bool,
    enabled: bool,
    consumers_present: bool,
    consumers: i128,
    age_present: bool,
    age: i128,
    stream_retention_ms: i128,
    lookback_ms: i128,
) -> StreamDecisionInput {
    StreamDecisionInput {
        kind_matches,
        scope_complete,
        interval_present,
        interval,
        enabled_present,
        enabled,
        consumers_present,
        consumers,
        age_present,
        age,
        stream_retention_ms,
        lookback_ms,
    }
}

#[cfg_attr(flux, flux::sig(fn(kind: bool[@kind_idx], scope: bool[@scope_idx], interval_present: bool[@interval_present_idx], interval: i128[@interval_idx], replicas_present: bool[@replicas_present_idx], replicas: i128[@replicas_idx], latency_present: bool[@latency_present_idx], latency: i128[@latency_idx], stale: i128[@stale_idx], lookback: i128[@lookback_idx]) -> dynamodb_core::Classification[
    if !kind_idx { 2 }
    else if !scope_idx { 4 }
    else if !interval_present_idx { 3 }
    else if !replicas_present_idx || !latency_present_idx { 6 }
    else if stale_idx <= 0 || lookback_idx <= 0 { 8 }
    else if interval_idx < lookback_idx || replicas_idx < 2 || latency_idx < 0 { 5 }
    else if latency_idx >= stale_idx { 0 }
    else { 2 }
]))]
fn classify_stale_global_replica(
    kind: bool,
    scope: bool,
    interval_present: bool,
    interval: i128,
    replicas_present: bool,
    replicas: i128,
    latency_present: bool,
    latency: i128,
    stale: i128,
    lookback: i128,
) -> dynamodb_core::Classification {
    dynamodb_core::classify_stale_global_replica_input(replica(
        kind,
        scope,
        interval_present,
        interval,
        replicas_present,
        replicas,
        latency_present,
        latency,
        stale,
        lookback,
    ))
}

#[cfg_attr(flux, flux::sig(fn(kind: bool[@kind_idx], scope: bool[@scope_idx], interval_present: bool[@interval_present_idx], interval: i128[@interval_idx], enabled_present: bool[@enabled_present_idx], enabled: bool[@enabled_idx], consumers_present: bool[@consumers_present_idx], consumers: i128[@consumers_idx], age_present: bool[@age_present_idx], age: i128[@age_idx], retention: i128[@retention_idx], lookback: i128[@lookback_idx]) -> dynamodb_core::Classification[
    if !kind_idx { 2 }
    else if !scope_idx { 4 }
    else if !interval_present_idx { 3 }
    else if !enabled_present_idx || !consumers_present_idx || !age_present_idx { 6 }
    else if retention_idx <= 0 || lookback_idx <= 0 { 8 }
    else if interval_idx < lookback_idx || consumers_idx < 0 || age_idx < 0 { 5 }
    else if !enabled_idx || consumers_idx > 0 { 2 }
    else if age_idx >= retention_idx { 1 }
    else { 2 }
]))]
fn classify_unconsumed_stream_retention(
    kind: bool,
    scope: bool,
    interval_present: bool,
    interval: i128,
    enabled_present: bool,
    enabled: bool,
    consumers_present: bool,
    consumers: i128,
    age_present: bool,
    age: i128,
    retention: i128,
    lookback: i128,
) -> dynamodb_core::Classification {
    dynamodb_core::classify_unconsumed_stream_retention_input(stream(
        kind,
        scope,
        interval_present,
        interval,
        enabled_present,
        enabled,
        consumers_present,
        consumers,
        age_present,
        age,
        retention,
        lookback,
    ))
}

const STALE_MS: i128 = 900_000;
const LOOKBACK_MS: i128 = 3_600_000;
const RETENTION_MS: i128 = 86_400_000;

#[cfg_attr(flux, flux::sig(fn() -> ReplicaDecisionInput[true, true, true, LOOKBACK_MS, true, 2, true, STALE_MS, STALE_MS, LOOKBACK_MS]))]
fn replica_input_preserves_refined_fields() -> ReplicaDecisionInput {
    replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        true,
        STALE_MS,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> StreamDecisionInput[true, true, true, LOOKBACK_MS, true, true, true, 0, true, RETENTION_MS, RETENTION_MS, LOOKBACK_MS]))]
fn stream_input_preserves_refined_fields() -> StreamDecisionInput {
    stream(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[0]))]
fn replica_exact_stale_threshold_is_review() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        true,
        STALE_MS,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[2]))]
fn replica_one_below_stale_threshold_is_not_eligible() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        true,
        STALE_MS - 1,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[0]))]
fn replica_one_above_stale_threshold_is_review() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        true,
        STALE_MS + 1,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[5]))]
fn replica_one_below_lookback_is_invalid_observation() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS - 1,
        true,
        2,
        true,
        STALE_MS,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[5]))]
fn replica_too_few_replicas_is_invalid_observation() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        1,
        true,
        STALE_MS,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[5]))]
fn replica_negative_latency_is_invalid_observation() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        true,
        -1,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[3]))]
fn replica_missing_interval_is_missing_observation() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        false,
        0,
        true,
        2,
        true,
        STALE_MS,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn replica_missing_replica_count_is_missing_signal() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        false,
        0,
        true,
        STALE_MS,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn replica_missing_latency_is_missing_signal() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        false,
        0,
        STALE_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[2]))]
fn replica_wrong_kind_fails_before_other_gates() -> dynamodb_core::Classification {
    classify_stale_global_replica(false, false, false, 0, false, 0, false, 0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[4]))]
fn replica_incomplete_scope_fails_before_missing_interval() -> dynamodb_core::Classification {
    classify_stale_global_replica(true, false, false, 0, false, 0, false, 0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[3]))]
fn replica_missing_interval_precedes_missing_signals() -> dynamodb_core::Classification {
    classify_stale_global_replica(true, true, false, 0, false, 0, false, 0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn replica_missing_signals_precede_invalid_policy() -> dynamodb_core::Classification {
    classify_stale_global_replica(true, true, true, LOOKBACK_MS, false, 0, false, 0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[8]))]
fn replica_nonpositive_policy_is_invalid_policy() -> dynamodb_core::Classification {
    classify_stale_global_replica(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        2,
        true,
        STALE_MS,
        0,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[8]))]
fn replica_invalid_policy_precedes_invalid_observation() -> dynamodb_core::Classification {
    classify_stale_global_replica(true, true, true, 0, true, 1, true, -1, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[1]))]
fn stream_exact_retention_threshold_is_review() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[2]))]
fn stream_one_below_retention_threshold_is_not_eligible() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS - 1,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[1]))]
fn stream_one_above_retention_threshold_is_review() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS + 1,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[2]))]
fn stream_disabled_stream_is_not_eligible() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        false,
        true,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[2]))]
fn stream_active_consumer_is_not_eligible() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        1,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[5]))]
fn stream_one_below_lookback_is_invalid_observation() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS - 1,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[5]))]
fn stream_negative_consumer_count_is_invalid_observation() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        -1,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[5]))]
fn stream_negative_iterator_age_is_invalid_observation() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        true,
        -1,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[3]))]
fn stream_missing_interval_is_missing_observation() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        false,
        0,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn stream_missing_enabled_signal_is_missing_signal() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        false,
        false,
        true,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn stream_missing_consumer_count_is_missing_signal() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        false,
        0,
        true,
        RETENTION_MS,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn stream_missing_iterator_age_is_missing_signal() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        false,
        0,
        RETENTION_MS,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[2]))]
fn stream_wrong_kind_fails_before_other_gates() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        false, false, false, 0, false, false, false, 0, false, 0, 0, 0,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[4]))]
fn stream_incomplete_scope_fails_before_missing_interval() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true, false, false, 0, false, false, false, 0, false, 0, 0, 0,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[3]))]
fn stream_missing_interval_precedes_missing_signals() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true, true, false, 0, false, false, false, 0, false, 0, 0, 0,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[6]))]
fn stream_missing_signals_precede_invalid_policy() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        false,
        false,
        false,
        0,
        false,
        0,
        0,
        0,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[8]))]
fn stream_nonpositive_retention_policy_is_invalid_policy() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(
        true,
        true,
        true,
        LOOKBACK_MS,
        true,
        true,
        true,
        0,
        true,
        RETENTION_MS,
        0,
        LOOKBACK_MS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> dynamodb_core::Classification[8]))]
fn stream_invalid_policy_precedes_invalid_observation() -> dynamodb_core::Classification {
    classify_unconsumed_stream_retention(true, true, true, 0, true, true, true, -1, true, -1, 0, 0)
}

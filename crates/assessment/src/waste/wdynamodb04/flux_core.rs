//! Pure DynamoDB hygiene decisions shared by the production adapter and Flux proofs.
//! Presence flags keep absent signals distinct from numeric zero; a value is
//! ignored unless its corresponding presence flag is true.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable, independent policy IDs.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleGlobalReplica,
    UnconsumedStreamRetention,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StaleGlobalReplica => "wdynamodb04.stale_global_replica",
            Self::UnconsumedStreamRetention => "wdynamodb04.unconsumed_stream_retention",
        }
    }

    /// Service-side signals and their AWS units; neither is a price source.
    pub const fn source_unit(self) -> (&'static str, &'static str) {
        match self {
            Self::StaleGlobalReplica => (
                "DynamoDB:DescribeTable+CloudWatch ReplicationLatency",
                "milliseconds",
            ),
            Self::UnconsumedStreamRetention => (
                "DynamoDB:DescribeStream+CloudWatch IteratorAgeMilliseconds",
                "milliseconds",
            ),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    GlobalTable,
    Stream,
}

/// A single source-bound observation. `dependency_scope_complete` means the
/// producer enumerated every in-scope stream consumer; false is unknown, not
/// evidence of no consumers. Time fields are milliseconds.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbEvidence {
    pub resource_kind: ResourceKind,
    pub observed_interval_ms: Option<i128>,
    pub dependency_scope_complete: bool,
    pub replica_count: Option<i128>,
    pub replication_latency_ms: Option<i128>,
    pub stream_enabled: Option<bool>,
    pub active_consumer_count: Option<i128>,
    pub iterator_age_ms: Option<i128>,
}

/// Fixed policy constants are explicit and bounded; no caller can weaken them.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub stale_latency_ms: i128,
    pub lookback_ms: i128,
    pub stream_retention_ms: i128,
}

impl Policy {
    pub const fn standard() -> Self {
        Self {
            stale_latency_ms: 900_000,
            lookback_ms: 3_600_000,
            stream_retention_ms: 86_400_000,
        }
    }
}

/// Codes are internal Flux refinements, not wire values. The `NotAssessed`
/// payload carries its code directly into `Classification`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingObservation,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    IncompleteDependencyScope,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    InvalidObservation,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    MissingSignal,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[7]))]
    NoBillableQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[8]))]
    InvalidPolicy,
}

/// Guidance never implies savings or authorizes deletion by itself.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant(Classification[0]))]
    ReviewReplica,
    #[cfg_attr(flux, flux::variant(Classification[1]))]
    ReviewStream,
    #[cfg_attr(flux, flux::variant(Classification[2]))]
    NotEligible,
    #[cfg_attr(
        flux,
        flux::variant((NotAssessedReason[@code]) -> Classification[code])
    )]
    NotAssessed(NotAssessedReason),
}

/// Decide the stale-global-replica policy from already unpacked evidence.
/// This is the production kernel called by `classify`; no service or price
/// state is hidden in the decision.
#[cfg_attr(flux, flux::sig(fn(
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
) -> Classification[
    if !kind_matches { 2 }
    else if !scope_complete { 4 }
    else if !interval_present { 3 }
    else if !replicas_present || !latency_present { 6 }
    else if stale_latency_ms <= 0 || lookback_ms <= 0 { 8 }
    else if interval < lookback_ms || replicas < 2 || latency < 0 { 5 }
    else if latency >= stale_latency_ms { 0 }
    else { 2 }
]))]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_stale_global_replica_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_stale_global_replica_spec(kind_matches, scope_complete, interval_present, interval, replicas_present, replicas, latency_present, latency, stale_latency_ms, lookback_ms)))]
pub fn classify_stale_global_replica(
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
) -> Classification {
    if !kind_matches {
        Classification::NotEligible
    } else if !scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !replicas_present || !latency_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if stale_latency_ms <= 0 || lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if interval < lookback_ms || replicas < 2 || latency < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if latency >= stale_latency_ms {
        Classification::ReviewReplica
    } else {
        Classification::NotEligible
    }
}

/// Decide the unconsumed-stream-retention policy from already unpacked evidence.
/// Active consumers and a disabled stream fail closed before retention review.
#[cfg_attr(flux, flux::sig(fn(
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
) -> Classification[
    if !kind_matches { 2 }
    else if !scope_complete { 4 }
    else if !interval_present { 3 }
    else if !enabled_present || !consumers_present || !age_present { 6 }
    else if stream_retention_ms <= 0 || lookback_ms <= 0 { 8 }
    else if interval < lookback_ms || consumers < 0 || age < 0 { 5 }
    else if !enabled || consumers > 0 { 2 }
    else if age >= stream_retention_ms { 1 }
    else { 2 }
]))]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_unconsumed_stream_retention_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_unconsumed_stream_retention_spec(kind_matches, scope_complete, interval_present, interval, enabled_present, enabled, consumers_present, consumers, age_present, age, stream_retention_ms, lookback_ms)))]
pub fn classify_unconsumed_stream_retention(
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
) -> Classification {
    if !kind_matches {
        Classification::NotEligible
    } else if !scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !enabled_present || !consumers_present || !age_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if stream_retention_ms <= 0 || lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if interval < lookback_ms || consumers < 0 || age < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if !enabled || consumers > 0 {
        Classification::NotEligible
    } else if age >= stream_retention_ms {
        Classification::ReviewStream
    } else {
        Classification::NotEligible
    }
}

/// Deterministic decision; no service calls, pricing, or cleanup effects.
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, evidence, policy)))]
pub fn classify(check: CheckId, evidence: DynamoDbEvidence, policy: Policy) -> Classification {
    match check {
        CheckId::StaleGlobalReplica => classify_stale_global_replica(
            match evidence.resource_kind {
                ResourceKind::GlobalTable => true,
                ResourceKind::Stream => false,
            },
            evidence.dependency_scope_complete,
            match evidence.observed_interval_ms {
                Some(_) => true,
                None => false,
            },
            match evidence.observed_interval_ms {
                Some(value) => value,
                None => 0,
            },
            match evidence.replica_count {
                Some(_) => true,
                None => false,
            },
            match evidence.replica_count {
                Some(value) => value,
                None => 0,
            },
            match evidence.replication_latency_ms {
                Some(_) => true,
                None => false,
            },
            match evidence.replication_latency_ms {
                Some(value) => value,
                None => 0,
            },
            policy.stale_latency_ms,
            policy.lookback_ms,
        ),
        CheckId::UnconsumedStreamRetention => classify_unconsumed_stream_retention(
            match evidence.resource_kind {
                ResourceKind::Stream => true,
                ResourceKind::GlobalTable => false,
            },
            evidence.dependency_scope_complete,
            match evidence.observed_interval_ms {
                Some(_) => true,
                None => false,
            },
            match evidence.observed_interval_ms {
                Some(value) => value,
                None => 0,
            },
            match evidence.stream_enabled {
                Some(_) => true,
                None => false,
            },
            match evidence.stream_enabled {
                Some(value) => value,
                None => false,
            },
            match evidence.active_consumer_count {
                Some(_) => true,
                None => false,
            },
            match evidence.active_consumer_count {
                Some(value) => value,
                None => 0,
            },
            match evidence.iterator_age_ms {
                Some(_) => true,
                None => false,
            },
            match evidence.iterator_age_ms {
                Some(value) => value,
                None => 0,
            },
            policy.stream_retention_ms,
            policy.lookback_ms,
        ),
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn classify_stale_global_replica_spec(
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
) -> Classification {
    if !kind_matches {
        Classification::NotEligible
    } else if !scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !replicas_present || !latency_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if stale_latency_ms <= 0 || lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if interval < lookback_ms || replicas < 2 || latency < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if latency >= stale_latency_ms {
        Classification::ReviewReplica
    } else {
        Classification::NotEligible
    }
}

pub open spec fn classify_unconsumed_stream_retention_spec(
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
) -> Classification {
    if !kind_matches {
        Classification::NotEligible
    } else if !scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !enabled_present || !consumers_present || !age_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if stream_retention_ms <= 0 || lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if interval < lookback_ms || consumers < 0 || age < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if !enabled || consumers > 0 {
        Classification::NotEligible
    } else if age >= stream_retention_ms {
        Classification::ReviewStream
    } else {
        Classification::NotEligible
    }
}

pub open spec fn classify_spec(check: CheckId, e: DynamoDbEvidence, p: Policy) -> Classification {
    match check {
        CheckId::StaleGlobalReplica => classify_stale_global_replica_spec(
            match e.resource_kind {
                ResourceKind::GlobalTable => true,
                ResourceKind::Stream => false,
            },
            e.dependency_scope_complete,
            match e.observed_interval_ms {
                Some(_) => true,
                None => false,
            },
            match e.observed_interval_ms {
                Some(value) => value,
                None => 0,
            },
            match e.replica_count {
                Some(_) => true,
                None => false,
            },
            match e.replica_count {
                Some(value) => value,
                None => 0,
            },
            match e.replication_latency_ms {
                Some(_) => true,
                None => false,
            },
            match e.replication_latency_ms {
                Some(value) => value,
                None => 0,
            },
            p.stale_latency_ms,
            p.lookback_ms,
        ),
        CheckId::UnconsumedStreamRetention => classify_unconsumed_stream_retention_spec(
            match e.resource_kind {
                ResourceKind::Stream => true,
                ResourceKind::GlobalTable => false,
            },
            e.dependency_scope_complete,
            match e.observed_interval_ms {
                Some(_) => true,
                None => false,
            },
            match e.observed_interval_ms {
                Some(value) => value,
                None => 0,
            },
            match e.stream_enabled {
                Some(_) => true,
                None => false,
            },
            match e.stream_enabled {
                Some(value) => value,
                None => false,
            },
            match e.active_consumer_count {
                Some(_) => true,
                None => false,
            },
            match e.active_consumer_count {
                Some(value) => value,
                None => 0,
            },
            match e.iterator_age_ms {
                Some(_) => true,
                None => false,
            },
            match e.iterator_age_ms {
                Some(value) => value,
                None => 0,
            },
            p.stream_retention_ms,
            p.lookback_ms,
        ),
    }
}

} // verus!

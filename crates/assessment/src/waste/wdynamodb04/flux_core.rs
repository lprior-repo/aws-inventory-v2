#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleGlobalReplica,
    UnconsumedStreamRetention,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StaleGlobalReplica => "wdynamodb04.stale_global_replica",
            Self::UnconsumedStreamRetention => "wdynamodb04.unconsumed_stream_retention",
        }
    }

    #[must_use]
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    stale_latency_ms: i128,
    lookback_ms: i128,
    stream_retention_ms: i128,
}

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    stale_latency_ms: i128,
    lookback_ms: i128,
    stream_retention_ms: i128,
}

pub closed spec fn policy_standard_spec() -> Policy {
    Policy {
        stale_latency_ms: 900_000,
        lookback_ms: 3_600_000,
        stream_retention_ms: 86_400_000,
    }
}

pub closed spec fn policy_stale_latency_ms_spec(policy: Policy) -> i128 {
    policy.stale_latency_ms
}

pub closed spec fn policy_lookback_ms_spec(policy: Policy) -> i128 {
    policy.lookback_ms
}

pub closed spec fn policy_stream_retention_ms_spec(policy: Policy) -> i128 {
    policy.stream_retention_ms
}

impl Policy {
    pub fn standard() -> (result: Self)
        ensures result == policy_standard_spec()
    {
        Self {
            stale_latency_ms: 900_000,
            lookback_ms: 3_600_000,
            stream_retention_ms: 86_400_000,
        }
    }

    pub fn stale_latency_ms(self) -> (result: i128)
        ensures
            result == policy_stale_latency_ms_spec(self),
            self == policy_standard_spec() ==> result == 900_000,
    {
        self.stale_latency_ms
    }

    pub fn lookback_ms(self) -> (result: i128)
        ensures
            result == policy_lookback_ms_spec(self),
            self == policy_standard_spec() ==> result == 3_600_000,
    {
        self.lookback_ms
    }

    pub fn stream_retention_ms(self) -> (result: i128)
        ensures
            result == policy_stream_retention_ms_spec(self),
            self == policy_standard_spec() ==> result == 86_400_000,
    {
        self.stream_retention_ms
    }
}

pub fn standard_policy_thresholds()
    ensures
        policy_stale_latency_ms_spec(policy_standard_spec()) == 900_000,
        policy_lookback_ms_spec(policy_standard_spec()) == 3_600_000,
        policy_stream_retention_ms_spec(policy_standard_spec()) == 86_400_000,
{
    let policy = Policy::standard();
    assert(policy == policy_standard_spec());
    let stale_latency_ms = policy.stale_latency_ms();
    let lookback_ms = policy.lookback_ms();
    let stream_retention_ms = policy.stream_retention_ms();
    assert(stale_latency_ms == 900_000);
    assert(lookback_ms == 3_600_000);
    assert(stream_retention_ms == 86_400_000);
    assert(stale_latency_ms == policy_stale_latency_ms_spec(policy));
    assert(lookback_ms == policy_lookback_ms_spec(policy));
    assert(stream_retention_ms == policy_stream_retention_ms_spec(policy));
    assert(
        policy_stale_latency_ms_spec(policy) == policy_stale_latency_ms_spec(policy_standard_spec())
    );
    assert(
        policy_lookback_ms_spec(policy) == policy_lookback_ms_spec(policy_standard_spec())
    );
    assert(
        policy_stream_retention_ms_spec(policy)
            == policy_stream_retention_ms_spec(policy_standard_spec())
    );
}

}

#[cfg(not(inventory_verus))]
impl Policy {
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            stale_latency_ms: 900_000,
            lookback_ms: 3_600_000,
            stream_retention_ms: 86_400_000,
        }
    }

    #[must_use]
    pub const fn stale_latency_ms(self) -> i128 {
        self.stale_latency_ms
    }

    #[must_use]
    pub const fn lookback_ms(self) -> i128 {
        self.lookback_ms
    }

    #[must_use]
    pub const fn stream_retention_ms(self) -> i128 {
        self.stream_retention_ms
    }

    #[cfg(test)]
    pub(crate) const fn with_values(
        stale_latency_ms: i128,
        lookback_ms: i128,
        stream_retention_ms: i128,
    ) -> Self {
        Self {
            stale_latency_ms,
            lookback_ms,
            stream_retention_ms,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: bool, scope: bool, interval_present: bool, interval: int, replicas_present: bool, replicas: int, latency_present: bool, latency: int, stale: int, lookback: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplicaDecisionInput {
    #[cfg_attr(flux, flux::field(bool[kind]))]
    pub kind_matches: bool,
    #[cfg_attr(flux, flux::field(bool[scope]))]
    pub scope_complete: bool,
    #[cfg_attr(flux, flux::field(bool[interval_present]))]
    pub interval_present: bool,
    #[cfg_attr(flux, flux::field(i128[interval]))]
    pub interval: i128,
    #[cfg_attr(flux, flux::field(bool[replicas_present]))]
    pub replicas_present: bool,
    #[cfg_attr(flux, flux::field(i128[replicas]))]
    pub replicas: i128,
    #[cfg_attr(flux, flux::field(bool[latency_present]))]
    pub latency_present: bool,
    #[cfg_attr(flux, flux::field(i128[latency]))]
    pub latency: i128,
    #[cfg_attr(flux, flux::field(i128[stale]))]
    pub stale_latency_ms: i128,
    #[cfg_attr(flux, flux::field(i128[lookback]))]
    pub lookback_ms: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: bool, scope: bool, interval_present: bool, interval: int, enabled_present: bool, enabled: bool, consumers_present: bool, consumers: int, age_present: bool, age: int, retention: int, lookback: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamDecisionInput {
    #[cfg_attr(flux, flux::field(bool[kind]))]
    pub kind_matches: bool,
    #[cfg_attr(flux, flux::field(bool[scope]))]
    pub scope_complete: bool,
    #[cfg_attr(flux, flux::field(bool[interval_present]))]
    pub interval_present: bool,
    #[cfg_attr(flux, flux::field(i128[interval]))]
    pub interval: i128,
    #[cfg_attr(flux, flux::field(bool[enabled_present]))]
    pub enabled_present: bool,
    #[cfg_attr(flux, flux::field(bool[enabled]))]
    pub enabled: bool,
    #[cfg_attr(flux, flux::field(bool[consumers_present]))]
    pub consumers_present: bool,
    #[cfg_attr(flux, flux::field(i128[consumers]))]
    pub consumers: i128,
    #[cfg_attr(flux, flux::field(bool[age_present]))]
    pub age_present: bool,
    #[cfg_attr(flux, flux::field(i128[age]))]
    pub age: i128,
    #[cfg_attr(flux, flux::field(i128[retention]))]
    pub stream_retention_ms: i128,
    #[cfg_attr(flux, flux::field(i128[lookback]))]
    pub lookback_ms: i128,
}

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

#[cfg_attr(flux, flux::sig(fn(input: ReplicaDecisionInput[@kind_idx, @scope_idx, @interval_present_idx, @interval_idx, @replicas_present_idx, @replicas_idx, @latency_present_idx, @latency_idx, @stale_idx, @lookback_idx]) -> Classification[
    if !kind_idx { 2 }
    else if !scope_idx { 4 }
    else if !interval_present_idx { 3 }
    else if !replicas_present_idx || !latency_present_idx { 6 }
    else if stale_idx <= 0 || lookback_idx <= 0 { 8 }
    else if interval_idx < lookback_idx || replicas_idx < 2 || latency_idx < 0 { 5 }
    else if latency_idx >= stale_idx { 0 }
    else { 2 }
]))]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_stale_global_replica_input_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_stale_global_replica_input_spec(input)))]
pub fn classify_stale_global_replica_input(input: ReplicaDecisionInput) -> Classification {
    if !input.kind_matches {
        Classification::NotEligible
    } else if !input.scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !input.interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !input.replicas_present || !input.latency_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if input.stale_latency_ms <= 0 || input.lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if input.interval < input.lookback_ms || input.replicas < 2 || input.latency < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if input.latency >= input.stale_latency_ms {
        Classification::ReviewReplica
    } else {
        Classification::NotEligible
    }
}

#[cfg_attr(flux, flux::sig(fn(input: StreamDecisionInput[@kind_idx, @scope_idx, @interval_present_idx, @interval_idx, @enabled_present_idx, @enabled_idx, @consumers_present_idx, @consumers_idx, @age_present_idx, @age_idx, @retention_idx, @lookback_idx]) -> Classification[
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
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_unconsumed_stream_retention_input_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_unconsumed_stream_retention_input_spec(input)))]
pub fn classify_unconsumed_stream_retention_input(input: StreamDecisionInput) -> Classification {
    if !input.kind_matches {
        Classification::NotEligible
    } else if !input.scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !input.interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !input.enabled_present || !input.consumers_present || !input.age_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if input.stream_retention_ms <= 0 || input.lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if input.interval < input.lookback_ms || input.consumers < 0 || input.age < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if !input.enabled || input.consumers > 0 {
        Classification::NotEligible
    } else if input.age >= input.stream_retention_ms {
        Classification::ReviewStream
    } else {
        Classification::NotEligible
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, evidence, policy)))]
#[must_use]
pub fn classify(check: CheckId, evidence: DynamoDbEvidence, policy: Policy) -> Classification {
    match check {
        CheckId::StaleGlobalReplica => classify_stale_global_replica_input(ReplicaDecisionInput {
            kind_matches: matches!(evidence.resource_kind, ResourceKind::GlobalTable),
            scope_complete: evidence.dependency_scope_complete,
            interval_present: evidence.observed_interval_ms.is_some(),
            interval: evidence.observed_interval_ms.unwrap_or_default(),
            replicas_present: evidence.replica_count.is_some(),
            replicas: evidence.replica_count.unwrap_or_default(),
            latency_present: evidence.replication_latency_ms.is_some(),
            latency: evidence.replication_latency_ms.unwrap_or_default(),
            stale_latency_ms: policy.stale_latency_ms(),
            lookback_ms: policy.lookback_ms(),
        }),
        CheckId::UnconsumedStreamRetention => {
            classify_unconsumed_stream_retention_input(StreamDecisionInput {
                kind_matches: matches!(evidence.resource_kind, ResourceKind::Stream),
                scope_complete: evidence.dependency_scope_complete,
                interval_present: evidence.observed_interval_ms.is_some(),
                interval: evidence.observed_interval_ms.unwrap_or_default(),
                enabled_present: evidence.stream_enabled.is_some(),
                enabled: evidence.stream_enabled.unwrap_or_default(),
                consumers_present: evidence.active_consumer_count.is_some(),
                consumers: evidence.active_consumer_count.unwrap_or_default(),
                age_present: evidence.iterator_age_ms.is_some(),
                age: evidence.iterator_age_ms.unwrap_or_default(),
                stream_retention_ms: policy.stream_retention_ms(),
                lookback_ms: policy.lookback_ms(),
            })
        }
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn classify_stale_global_replica_input_spec(input: ReplicaDecisionInput) -> Classification {
    if !input.kind_matches {
        Classification::NotEligible
    } else if !input.scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !input.interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !input.replicas_present || !input.latency_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if input.stale_latency_ms <= 0 || input.lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if input.interval < input.lookback_ms || input.replicas < 2 || input.latency < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if input.latency >= input.stale_latency_ms {
        Classification::ReviewReplica
    } else {
        Classification::NotEligible
    }
}

pub open spec fn classify_unconsumed_stream_retention_input_spec(input: StreamDecisionInput) -> Classification {
    if !input.kind_matches {
        Classification::NotEligible
    } else if !input.scope_complete {
        Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    } else if !input.interval_present {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !input.enabled_present || !input.consumers_present || !input.age_present {
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    } else if input.stream_retention_ms <= 0 || input.lookback_ms <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if input.interval < input.lookback_ms || input.consumers < 0 || input.age < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if !input.enabled || input.consumers > 0 {
        Classification::NotEligible
    } else if input.age >= input.stream_retention_ms {
        Classification::ReviewStream
    } else {
        Classification::NotEligible
    }
}

pub open spec fn classify_spec(check: CheckId, e: DynamoDbEvidence, p: Policy) -> Classification {
    match check {
        CheckId::StaleGlobalReplica => classify_stale_global_replica_input_spec(ReplicaDecisionInput {
            kind_matches: match e.resource_kind {
                ResourceKind::GlobalTable => true,
                ResourceKind::Stream => false,
            },
            scope_complete: e.dependency_scope_complete,
            interval_present: match e.observed_interval_ms {
                Some(_) => true,
                None => false,
            },
            interval: match e.observed_interval_ms {
                Some(value) => value,
                None => 0,
            },
            replicas_present: match e.replica_count {
                Some(_) => true,
                None => false,
            },
            replicas: match e.replica_count {
                Some(value) => value,
                None => 0,
            },
            latency_present: match e.replication_latency_ms {
                Some(_) => true,
                None => false,
            },
            latency: match e.replication_latency_ms {
                Some(value) => value,
                None => 0,
            },
            stale_latency_ms: policy_stale_latency_ms_spec(p),
            lookback_ms: policy_lookback_ms_spec(p),
        }),
        CheckId::UnconsumedStreamRetention => classify_unconsumed_stream_retention_input_spec(StreamDecisionInput {
            kind_matches: match e.resource_kind {
                ResourceKind::Stream => true,
                ResourceKind::GlobalTable => false,
            },
            scope_complete: e.dependency_scope_complete,
            interval_present: match e.observed_interval_ms {
                Some(_) => true,
                None => false,
            },
            interval: match e.observed_interval_ms {
                Some(value) => value,
                None => 0,
            },
            enabled_present: match e.stream_enabled {
                Some(_) => true,
                None => false,
            },
            enabled: match e.stream_enabled {
                Some(value) => value,
                None => false,
            },
            consumers_present: match e.active_consumer_count {
                Some(_) => true,
                None => false,
            },
            consumers: match e.active_consumer_count {
                Some(value) => value,
                None => 0,
            },
            age_present: match e.iterator_age_ms {
                Some(_) => true,
                None => false,
            },
            age: match e.iterator_age_ms {
                Some(value) => value,
                None => 0,
            },
            stream_retention_ms: policy_stream_retention_ms_spec(p),
            lookback_ms: policy_lookback_ms_spec(p),
        }),
    }
}

}

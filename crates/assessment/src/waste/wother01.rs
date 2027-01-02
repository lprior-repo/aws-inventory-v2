#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    IdleElastiCacheCluster,
    IdleRedshiftCluster,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IdleElastiCacheCluster => "wother01.idle_elasticache_cluster",
            Self::IdleRedshiftCluster => "wother01.idle_redshift_cluster",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    ElastiCacheCacheCluster,
    RedshiftCluster,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloudEngine {
    RedisOss,
    Valkey,
    Memcached,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricIdentity {
    ProcessedCommands,
    CpuUtilization,
    DatabaseConnections,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricStatistic {
    Sum,
    Maximum,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricScope {
    CacheNode,
    Cluster,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub source: String,
    pub identity: MetricIdentity,
    pub unit: MetricUnit,
    pub statistic: MetricStatistic,
    pub scope: MetricScope,
    pub scope_id: String,
    pub owner_cluster_id: String,
    pub region_id: String,
    pub samples: Vec<Sample>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeEvidence {
    pub node_id: String,
    pub processed_commands: Series,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricRule {
    /// AWS CloudWatch namespace providing the observation.
    pub source: &'static str,
    pub identity: MetricIdentity,
    pub unit: MetricUnit,
    pub statistic: MetricStatistic,
    pub scope: MetricScope,
    /// Every sample must equal this value to prove idle.
    pub threshold: MetricReading,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerReviewBeforeCacheResizeOrRetirement,
    OwnerReviewBeforeRedshiftSuspendOrResize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDefinition {
    pub check: CheckId,
    pub resource: ResourceKind,
    pub eligible_engines: [CloudEngine; 2],
    pub engine_count: usize,
    pub signals: [Option<MetricRule>; 2],
    pub signal_count: usize,
    pub lookback_days: u16,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const CACHE_ENGINES: [CloudEngine; 2] = [CloudEngine::RedisOss, CloudEngine::Valkey];
#[cfg_attr(inventory_verus, verus_verify)]
pub const CACHE_SIGNALS: [Option<MetricRule>; 2] = [
    Some(MetricRule {
        source: "AWS/ElastiCache",
        identity: MetricIdentity::ProcessedCommands,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Sum,
        scope: MetricScope::CacheNode,
        threshold: MetricReading::Count(0),
    }),
    None,
];
#[cfg_attr(inventory_verus, verus_verify)]
pub const REDSHIFT_SIGNALS: [Option<MetricRule>; 2] = [
    Some(MetricRule {
        source: "AWS/Redshift",
        identity: MetricIdentity::CpuUtilization,
        unit: MetricUnit::Percent,
        statistic: MetricStatistic::Maximum,
        scope: MetricScope::Cluster,
        threshold: MetricReading::PercentMilli(0),
    }),
    Some(MetricRule {
        source: "AWS/Redshift",
        identity: MetricIdentity::DatabaseConnections,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Maximum,
        scope: MetricScope::Cluster,
        threshold: MetricReading::Count(0),
    }),
];
#[cfg_attr(inventory_verus, verus_verify)]
pub const NO_ENGINES: [CloudEngine; 2] = [CloudEngine::Other, CloudEngine::Other];
#[cfg_attr(inventory_verus, verus_verify)]
pub const CACHE_POLICY: PolicyDefinition = PolicyDefinition {
    check: CheckId::IdleElastiCacheCluster,
    resource: ResourceKind::ElastiCacheCacheCluster,
    eligible_engines: CACHE_ENGINES,
    engine_count: 2,
    signals: CACHE_SIGNALS,
    signal_count: 1,
    lookback_days: 30,
    remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
};
#[cfg_attr(inventory_verus, verus_verify)]
pub const REDSHIFT_POLICY: PolicyDefinition = PolicyDefinition {
    check: CheckId::IdleRedshiftCluster,
    resource: ResourceKind::RedshiftCluster,
    eligible_engines: NO_ENGINES,
    engine_count: 0,
    signals: REDSHIFT_SIGNALS,
    signal_count: 2,
    lookback_days: 30,
    remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
};
#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICIES: [PolicyDefinition; 2] = [CACHE_POLICY, REDSHIFT_POLICY];
#[cfg_attr(inventory_verus, verus_verify)]
#[must_use]
pub fn policy(check: CheckId) -> &'static PolicyDefinition {
    match check {
        CheckId::IdleElastiCacheCluster => &CACHE_POLICY,
        CheckId::IdleRedshiftCluster => &REDSHIFT_POLICY,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
impl PolicyDefinition {
    #[must_use]
    pub fn supports_engine(&self, engine: CloudEngine) -> bool {
        self.eligible_engines
            .get(..self.engine_count)
            .is_some_and(|engines| engines.contains(&engine))
    }
    #[must_use]
    pub fn signal(&self, index: usize) -> Option<&MetricRule> {
        if index < self.signal_count {
            match self.signals.get(index) {
                Some(Some(signal)) => Some(signal),
                _ => None,
            }
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IneligibleReason {
    UnsupportedEngine,
    Protected,
    RetentionLocked,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NoProvenBillableQuantity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    CacheCluster { covered_nodes: usize, days: u16 },
    RedshiftCluster { cpu_days: u16, connection_days: u16 },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Classified resource identity, carried to the observation boundary.
    pub resource_id: String,
    pub check: CheckId,
    pub evidence: Evidence,
    pub unpriced_reason: UnpricedReason,
    pub remediation: Remediation,
}

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Classification {
    Idle {
        finding: Finding,
    },
    NotAssessed {
        check: CheckId,
        reason: NotAssessedReason,
    },
    NotEligible {
        check: CheckId,
        reason: IneligibleReason,
    },
    NoFinding {
        check: CheckId,
    },
}

/// Classification paired with the AWS account, region, and telemetry window
/// that produced it; consumers must record observations against this binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundClassification {
    resource_id: String,
    account_id: String,
    region_id: String,
    period: Option<u64>,
    window_end_ms: Option<u64>,
    classification: Classification,
}

impl BoundClassification {
    #[must_use]
    pub fn resource_id(&self) -> &str {
        &self.resource_id
    }

    #[must_use]
    pub fn account_id(&self) -> &str {
        &self.account_id
    }

    #[must_use]
    pub fn region_id(&self) -> &str {
        &self.region_id
    }

    #[must_use]
    pub fn period(&self) -> Option<u64> {
        self.period
    }

    #[must_use]
    pub fn window_end_ms(&self) -> Option<u64> {
        self.window_end_ms
    }

    #[must_use]
    pub fn classification(&self) -> &Classification {
        &self.classification
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheInput {
    pub cluster_id: String,
    pub account_id: String,
    pub engine: CloudEngine,
    pub region_id: String,
    pub window_start_ms: i64,
    pub lookback_days: u16,
    pub expected_node_ids: Vec<String>,
    pub nodes: Vec<NodeEvidence>,
    pub protected: bool,
    pub retention_locked: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedshiftInput {
    pub cluster_id: String,
    pub account_id: String,
    pub region_id: String,
    pub window_start_ms: i64,
    pub lookback_days: u16,
    pub cpu: Series,
    pub connections: Series,
    pub protected: bool,
    pub retention_locked: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_NODES: usize = 16;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_IDENTIFIER_BYTES: usize = 128;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::NotAssessed { check: actual, reason: actual_reason } =>
            actual == check && actual_reason == reason,
        _ => false,
    },
    spec::not_assessed_exact_spec(result, check, reason),
    idle_classification_contract(result, check, ""@),
))]
fn not_assessed(check: CheckId, reason: NotAssessedReason) -> Classification {
    Classification::NotAssessed { check, reason }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::NotEligible { check: actual, reason: actual_reason } =>
            actual == check && actual_reason == reason,
        _ => false,
    },
    spec::not_eligible_exact_spec(result, check, reason),
    idle_classification_contract(result, check, ""@),
))]
fn not_eligible(check: CheckId, reason: IneligibleReason) -> Classification {
    Classification::NotEligible { check, reason }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::NoFinding { check: actual } => actual == check,
        _ => false,
    },
    spec::no_finding_exact_spec(result, check),
    idle_classification_contract(result, check, ""@),
))]
fn no_finding(check: CheckId) -> Classification {
    Classification::NoFinding { check }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::identifier_spec(id)))]
fn valid_identifier(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_IDENTIFIER_BYTES && id.is_ascii()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::account_id_spec(account_id@)))]
fn valid_account_id(account_id: &str) -> bool {
    if account_id.len() != 12 {
        return false;
    }
    let bytes = account_id.as_bytes();
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            bytes.len() == 12,
            forall|position: int| 0 <= position < index ==>
                b'0' <= #[trigger] bytes@[position] <= b'9',
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(&byte) = bytes.get(index) else {
            return false;
        };
        if !byte.is_ascii_digit() {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::identifier_spec(region_id)))]
pub(crate) fn valid_region_id(region_id: &str) -> bool {
    valid_identifier(region_id)
}

#[path = "wother01/decision.rs"]
pub(crate) mod decision;
#[path = "wother01/flux_core.rs"]
mod flux_core;

pub use flux_core::LOOKBACK_DAYS;
use flux_core::window_end;

#[cfg(inventory_verus)]
#[path = "wother01/spec.rs"]
pub(crate) mod spec;

use decision::SeriesDecision;
pub use decision::{
    MAX_COUNT, MAX_DAILY_POINTS, MAX_PERCENT_MILLI, MetricReading, MetricUnit, NotAssessedReason,
    Sample,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SeriesValidation<'a> {
    pub series: &'a Series,
    pub rule: &'a MetricRule,
    pub cluster_id: &'a str,
    pub region_id: &'a str,
    pub scope_id: &'a str,
    pub start: i64,
    pub end: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::validate_series_metadata_spec(
    request.series, *request.rule, request.cluster_id@, request.region_id@, request.scope_id@, request.start, request.end,
)))]
fn validate_series_metadata(request: &SeriesValidation<'_>) -> Result<bool, NotAssessedReason> {
    let SeriesValidation {
        series,
        rule,
        cluster_id,
        region_id,
        scope_id,
        start,
        end,
    } = *request;
    if series.identity != rule.identity {
        return Err(NotAssessedReason::WrongMetric);
    }
    if series.source != rule.source {
        return Err(NotAssessedReason::WrongSource);
    }
    if series.unit != rule.unit {
        return Err(NotAssessedReason::WrongUnit);
    }
    if series.statistic != rule.statistic {
        return Err(NotAssessedReason::WrongStatistic);
    }
    if series.scope != rule.scope {
        return Err(NotAssessedReason::WrongScope);
    }
    if !valid_identifier(&series.scope_id)
        || !valid_identifier(&series.owner_cluster_id)
        || !valid_identifier(&series.region_id)
    {
        return Err(NotAssessedReason::InvalidIdentifier);
    }
    if series.owner_cluster_id != cluster_id {
        return Err(NotAssessedReason::ClusterIdentityMismatch);
    }
    if series.region_id != region_id {
        return Err(NotAssessedReason::RegionIdentityMismatch);
    }
    if series.scope_id != scope_id {
        return Err(NotAssessedReason::ScopeIdentityMismatch);
    }
    if series.samples.is_empty() {
        return Err(NotAssessedReason::EmptySeries);
    }
    if series.samples.len() > MAX_DAILY_POINTS {
        return Err(NotAssessedReason::TooManySamples);
    }
    if series.samples.len() != MAX_DAILY_POINTS {
        return Err(NotAssessedReason::PartialWindow);
    }
    let mut index = 1;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= series.samples.len(),
        decreases series.samples.len() - index,
    ))]
    while index < series.samples.len() {
        let Some(previous) = series.samples.get(index.saturating_sub(1)) else {
            return Err(NotAssessedReason::PartialWindow);
        };
        let Some(current) = series.samples.get(index) else {
            return Err(NotAssessedReason::PartialWindow);
        };
        if previous.timestamp_ms == current.timestamp_ms {
            return Err(NotAssessedReason::DuplicateSample);
        }
        if previous.timestamp_ms > current.timestamp_ms {
            return Err(NotAssessedReason::OutOfOrderSample);
        }
        index = index.saturating_add(1);
    }
    decision::validate_series(&series.samples, rule.unit, rule.threshold, start, end)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::resource_identity_spec(cluster_id, region_id)))]
fn valid_resource_identity(cluster_id: &str, region_id: &str) -> bool {
    valid_identifier(cluster_id) && valid_identifier(region_id)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::cache_coverage_valid_spec(input)))]
fn cache_coverage_valid(input: &CacheInput) -> Result<(), NotAssessedReason> {
    if input.expected_node_ids.is_empty()
        || input.expected_node_ids.len() > MAX_NODES
        || input.nodes.len() != input.expected_node_ids.len()
    {
        return Err(NotAssessedReason::PartialNodeCoverage);
    }
    for (index, id) in input.expected_node_ids.iter().enumerate() {
        if !valid_identifier(id) {
            return Err(NotAssessedReason::InvalidIdentifier);
        }
        if input
            .expected_node_ids
            .get(..index)
            .is_some_and(|ids| ids.contains(id))
        {
            return Err(NotAssessedReason::DuplicateNode);
        }
    }
    for (index, node) in input.nodes.iter().enumerate() {
        if !valid_identifier(&node.node_id) {
            return Err(NotAssessedReason::InvalidIdentifier);
        }
        if input
            .nodes
            .get(..index)
            .is_some_and(|nodes| nodes.iter().any(|prior| prior.node_id == node.node_id))
        {
            return Err(NotAssessedReason::DuplicateNode);
        }
        if !input
            .expected_node_ids
            .iter()
            .any(|expected| expected == &node.node_id)
        {
            return Err(NotAssessedReason::NodeOutOfScope);
        }
    }
    if input
        .expected_node_ids
        .iter()
        .any(|expected| !input.nodes.iter().any(|node| &node.node_id == expected))
    {
        return Err(NotAssessedReason::PartialNodeCoverage);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::protection_reason_spec(protected, retained)))]
fn protection_reason(protected: bool, retained: bool) -> Option<IneligibleReason> {
    if protected {
        Some(IneligibleReason::Protected)
    } else if retained {
        Some(IneligibleReason::RetentionLocked)
    } else {
        None
    }
}

#[cfg(inventory_verus)]
verus! {

    pub open spec fn idle_classification_contract(
    classification: Classification,
    expected_check: CheckId,
    expected_resource_id: Seq<char>,
) -> bool {
    match classification {
        Classification::Idle { finding } => {
            finding.check == expected_check && finding.resource_id@ == expected_resource_id
                && finding.unpriced_reason == UnpricedReason::NoProvenBillableQuantity && match (
                expected_check,
                finding.evidence,
            ) {
                (
                    CheckId::IdleElastiCacheCluster,
                    Evidence::CacheCluster { covered_nodes, days },
                ) => covered_nodes > 0 && covered_nodes <= MAX_NODES && days == LOOKBACK_DAYS,
                (
                    CheckId::IdleRedshiftCluster,
                    Evidence::RedshiftCluster { cpu_days, connection_days },
                ) => cpu_days == LOOKBACK_DAYS && connection_days == LOOKBACK_DAYS,
                _ => false,
            }
        },
        Classification::NotAssessed { check, .. } => check == expected_check,
        Classification::NotEligible { check, .. } => check == expected_check,
        Classification::NoFinding { check } => check == expected_check,
    }
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    idle_classification_contract(result, check, resource_id@),
    spec::idle_finding_exact_spec(result, check, resource_id@, evidence),
))]
pub(crate) fn idle_finding(
    check: CheckId,
    resource_id: &str,
    evidence: Evidence,
) -> Classification {
    let remediation = policy(check).remediation;
    Classification::Idle {
        finding: Finding {
            resource_id: resource_id.to_owned(),
            check,
            evidence,
            unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
            remediation,
        },
    }
}

#[cfg(inventory_verus)]
verus! {

/// Exact continuation/adverse result shared by both resource classifiers.
pub closed spec fn series_classification_contract(
    result: Result<bool, Classification>,
    decision: SeriesDecision,
    expected_check: CheckId,
) -> bool {
    match (result, decision) {
        (Ok(all_zero), SeriesDecision::Idle) => all_zero,
        (Ok(all_zero), SeriesDecision::Active) => !all_zero,
        (
            Err(Classification::NotAssessed { check, reason }),
            SeriesDecision::Unknown(expected_reason),
        ) => check == expected_check && reason == expected_reason,
        _ => false,
    }
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    series_classification_contract(result, decision, check),
    match result {
        Ok(_) => true,
        Err(classification) => idle_classification_contract(classification, check, ""@),
    },
))]
fn classify_series_for_resource(
    check: CheckId,
    decision: SeriesDecision,
) -> Result<bool, Classification> {
    match decision {
        SeriesDecision::Idle => Ok(true),
        SeriesDecision::Active => Ok(false),
        SeriesDecision::Unknown(reason) => Err(not_assessed(check, reason)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    idle_classification_contract(result, CheckId::IdleElastiCacheCluster, input.cluster_id@),
    spec::cache_classification_exact_spec(result, input),
    (match spec::cache_coverage_valid_spec(input) {
        Err(reason) => spec::cache_before_coverage_spec(input)
            ==> spec::not_assessed_exact_spec(
                result,
                CheckId::IdleElastiCacheCluster,
                reason,
            ),
        Ok(()) => true,
    }),
    (spec::cache_accepted_spec(input) ==> spec::cache_idle_exact_spec(result, input)),
    (spec::cache_invalid_identity_spec(input) ==> spec::not_assessed_exact_spec(
        result, CheckId::IdleElastiCacheCluster, NotAssessedReason::InvalidIdentifier,
    )),
    (spec::cache_invalid_window_spec(input) ==> spec::not_assessed_exact_spec(
        result,
        CheckId::IdleElastiCacheCluster,
        spec::window_error_reason_spec(input.window_start_ms, input.lookback_days),
    )),
    (spec::cache_active_spec(input) ==> spec::no_finding_exact_spec(
        result, CheckId::IdleElastiCacheCluster,
    )),
))]
#[must_use]
pub fn classify_cache(input: &CacheInput) -> Classification {
    let check = CheckId::IdleElastiCacheCluster;
    let definition = policy(check);
    if !definition.supports_engine(input.engine) {
        return not_eligible(check, IneligibleReason::UnsupportedEngine);
    }
    if let Some(reason) = protection_reason(input.protected, input.retention_locked) {
        return not_eligible(check, reason);
    }
    let end = match window_end(input.window_start_ms, input.lookback_days) {
        Ok(end) => end,
        Err(reason) => return not_assessed(check, reason),
    };
    if !valid_resource_identity(&input.cluster_id, &input.region_id)
        || !valid_account_id(&input.account_id)
    {
        return not_assessed(check, NotAssessedReason::InvalidIdentifier);
    }
    #[cfg(inventory_verus)]
    verus! {
        assert(spec::window_end_spec(input.window_start_ms, input.lookback_days).is_ok());
        assert(spec::account_id_spec(input.account_id@));
        assert(spec::resource_identity_bytes_spec(input.cluster_id@, input.region_id@));
    }
    if let Err(reason) = cache_coverage_valid(input) {
        return not_assessed(check, reason);
    }
    let Some(rule) = definition.signal(0).copied() else {
        return not_assessed(check, NotAssessedReason::WrongMetric);
    };
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= input.nodes.len(),
        rule == spec::cache_rule_spec(),
        spec::cache_nodes_decision_spec(input, end, 0)
            == spec::cache_nodes_decision_spec(input, end, index as int),
        forall|prior: int| 0 <= prior < index ==>
            spec::validate_series_metadata_spec(
                &input.nodes@[prior].processed_commands,
                rule,
                input.cluster_id@,
                input.region_id@,
                input.nodes@[prior].node_id@,
                input.window_start_ms,
                end,
            ) == Ok(true),
        decreases input.nodes.len() - index,
    ))]
    while index < input.nodes.len() {
        let Some(node) = input.nodes.get(index) else {
            return not_assessed(check, NotAssessedReason::PartialNodeCoverage);
        };
        let all_zero = match classify_series_for_resource(
            check,
            decision::classify_decision(validate_series_metadata(&SeriesValidation {
                series: &node.processed_commands,
                rule: &rule,
                cluster_id: &input.cluster_id,
                region_id: &input.region_id,
                scope_id: &node.node_id,
                start: input.window_start_ms,
                end,
            })),
        ) {
            Ok(all_zero) => all_zero,
            Err(classification) => return classification,
        };
        if !all_zero {
            return no_finding(check);
        }
        index = index.saturating_add(1);
    }
    idle_finding(
        check,
        &input.cluster_id,
        Evidence::CacheCluster {
            covered_nodes: input.nodes.len(),
            days: input.lookback_days,
        },
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    idle_classification_contract(result, CheckId::IdleRedshiftCluster, input.cluster_id@),
    spec::redshift_classification_exact_spec(result, input),
    (match spec::window_end_spec(input.window_start_ms, input.lookback_days) {
        Ok(end) => match spec::validate_series_metadata_spec(
            &input.cpu,
            spec::redshift_cpu_rule_spec(),
            input.cluster_id@,
            input.region_id@,
            input.cluster_id@,
            input.window_start_ms,
            end,
        ) {
            Err(reason) => spec::redshift_before_series_spec(input)
                ==> spec::not_assessed_exact_spec(
                    result,
                    CheckId::IdleRedshiftCluster,
                    reason,
                ),
            Ok(_) => match spec::validate_series_metadata_spec(
                &input.connections,
                spec::redshift_connections_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.cluster_id@,
                input.window_start_ms,
                end,
            ) {
                Err(reason) => spec::redshift_before_series_spec(input)
                    ==> spec::not_assessed_exact_spec(
                        result,
                        CheckId::IdleRedshiftCluster,
                        reason,
                    ),
                Ok(_) => true,
            },
        },
        Err(_) => true,
    }),
    (spec::redshift_accepted_spec(input) ==> spec::redshift_idle_exact_spec(result, input)),
    (spec::redshift_invalid_identity_spec(input) ==> spec::not_assessed_exact_spec(
        result, CheckId::IdleRedshiftCluster, NotAssessedReason::InvalidIdentifier,
    )),
    (spec::redshift_invalid_window_spec(input) ==> spec::not_assessed_exact_spec(
        result,
        CheckId::IdleRedshiftCluster,
        spec::window_error_reason_spec(input.window_start_ms, input.lookback_days),
    )),
    (spec::redshift_active_spec(input) ==> spec::no_finding_exact_spec(
        result, CheckId::IdleRedshiftCluster,
    )),
))]
#[must_use]
pub fn classify_redshift(input: &RedshiftInput) -> Classification {
    let check = CheckId::IdleRedshiftCluster;
    let definition = policy(check);
    if let Some(reason) = protection_reason(input.protected, input.retention_locked) {
        return not_eligible(check, reason);
    }
    let end = match window_end(input.window_start_ms, input.lookback_days) {
        Ok(end) => end,
        Err(reason) => return not_assessed(check, reason),
    };
    if !valid_resource_identity(&input.cluster_id, &input.region_id)
        || !valid_account_id(&input.account_id)
    {
        return not_assessed(check, NotAssessedReason::InvalidIdentifier);
    }
    let (cpu_rule, connections_rule) = match (definition.signal(0), definition.signal(1)) {
        (Some(cpu), Some(connections)) => (*cpu, *connections),
        _ => return not_assessed(check, NotAssessedReason::WrongMetric),
    };
    #[cfg(inventory_verus)]
    verus! {
        assert(spec::window_end_spec(input.window_start_ms, input.lookback_days).is_ok());
        assert(spec::account_id_spec(input.account_id@));
        assert(spec::resource_identity_bytes_spec(input.cluster_id@, input.region_id@));
    }
    let cpu_zero = match classify_series_for_resource(
        check,
        decision::classify_decision(validate_series_metadata(&SeriesValidation {
            series: &input.cpu,
            rule: &cpu_rule,
            cluster_id: &input.cluster_id,
            region_id: &input.region_id,
            scope_id: &input.cluster_id,
            start: input.window_start_ms,
            end,
        })),
    ) {
        Ok(all_zero) => all_zero,
        Err(classification) => return classification,
    };
    let connections_zero = match classify_series_for_resource(
        check,
        decision::classify_decision(validate_series_metadata(&SeriesValidation {
            series: &input.connections,
            rule: &connections_rule,
            cluster_id: &input.cluster_id,
            region_id: &input.region_id,
            scope_id: &input.cluster_id,
            start: input.window_start_ms,
            end,
        })),
    ) {
        Ok(all_zero) => all_zero,
        Err(classification) => return classification,
    };
    if !cpu_zero || !connections_zero {
        return no_finding(check);
    }
    idle_finding(
        check,
        &input.cluster_id,
        Evidence::RedshiftCluster {
            cpu_days: input.lookback_days,
            connection_days: input.lookback_days,
        },
    )
}

#[cfg(inventory_verus)]
verus! {

fn witness_idle_findings_are_unpriced() {
    let cache = idle_finding(
        CheckId::IdleElastiCacheCluster,
        "cache-proof",
        Evidence::CacheCluster { covered_nodes: 2, days: LOOKBACK_DAYS },
    );
    let cache_id = "cache-proof";
    assert(idle_classification_contract(cache, CheckId::IdleElastiCacheCluster, cache_id@));
    match cache {
        Classification::Idle { finding } => {
            assert(finding.check == CheckId::IdleElastiCacheCluster);
            assert(finding.unpriced_reason == UnpricedReason::NoProvenBillableQuantity);
        },
        _ => assert(false),
    }
    let redshift = idle_finding(
        CheckId::IdleRedshiftCluster,
        "redshift-proof",
        Evidence::RedshiftCluster { cpu_days: LOOKBACK_DAYS, connection_days: LOOKBACK_DAYS },
    );
    assert(idle_classification_contract(redshift, CheckId::IdleRedshiftCluster, "redshift-proof"@));
    match redshift {
        Classification::Idle { finding } => {
            assert(finding.check == CheckId::IdleRedshiftCluster);
            assert(finding.unpriced_reason == UnpricedReason::NoProvenBillableQuantity);
        },
        _ => assert(false),
    }
}

fn witness_adverse_classifications_are_check_bound() {
    let cache = CheckId::IdleElastiCacheCluster;
    let redshift = CheckId::IdleRedshiftCluster;

    let active_result = classify_series_for_resource(cache, SeriesDecision::Active);
    assert!(matches!(active_result, Ok(false)));
    let active = no_finding(cache);
    assert!(matches!(active, Classification::NoFinding { check } if check == cache));
    let empty_id = "";
    assert(idle_classification_contract(active, cache, empty_id@));
    assert(!idle_classification_contract(active, redshift, empty_id@));

    let unknown_result = classify_series_for_resource(
        cache,
        SeriesDecision::Unknown(NotAssessedReason::WrongUnit),
    );
    match unknown_result {
        Err(classification @ Classification::NotAssessed { check, reason }) => {
            assert(check == cache);
            assert(reason == NotAssessedReason::WrongUnit);
            assert(idle_classification_contract(classification, cache, ""@));
            assert(!idle_classification_contract(classification, redshift, ""@));
        },
        _ => assert(false),
    }

    let ineligible = not_eligible(redshift, IneligibleReason::Protected);
    assert!(matches!(ineligible, Classification::NotEligible { check: CheckId::IdleRedshiftCluster, reason: IneligibleReason::Protected }));
    assert(idle_classification_contract(ineligible, redshift, ""@));
    assert(!idle_classification_contract(ineligible, cache, ""@));
}

} // verus!
// The fact-intake link is kept out of the executable proof import. The
// classifiers and their specifications remain shared by both cfgs.
#[cfg(not(inventory_verus))]
mod production_link;
#[cfg(not(inventory_verus))]
pub use production_link::*;

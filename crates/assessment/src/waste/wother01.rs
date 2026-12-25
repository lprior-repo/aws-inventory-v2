#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CheckId {
    IdleElastiCacheCluster,
    IdleRedshiftCluster,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IdleElastiCacheCluster => "wother01.idle_elasticache_cluster",
            Self::IdleRedshiftCluster => "wother01.idle_redshift_cluster",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    ElastiCacheCacheCluster,
    RedshiftCluster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloudEngine {
    RedisOss,
    Valkey,
    Memcached,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricIdentity {
    ProcessedCommands,
    CpuUtilization,
    QueriesCompleted,
    DatabaseConnections,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricUnit {
    Count,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricStatistic {
    Sum,
    Maximum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricScope {
    CacheNode,
    Cluster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricReading {
    Count(u64),
    PercentMilli(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub timestamp_ms: i64,
    pub reading: MetricReading,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub identity: MetricIdentity,
    pub unit: MetricUnit,
    pub statistic: MetricStatistic,
    pub scope: MetricScope,
    pub scope_id: String,
    pub owner_cluster_id: String,
    pub region_id: String,
    pub samples: Vec<Sample>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeEvidence {
    pub node_id: String,
    pub processed_commands: Series,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricRule {
    pub identity: MetricIdentity,
    pub unit: MetricUnit,
    pub statistic: MetricStatistic,
    pub scope: MetricScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Remediation {
    OwnerReviewBeforeCacheResizeOrRetirement,
    OwnerReviewBeforeRedshiftSuspendOrResize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDefinition {
    pub check: CheckId,
    pub resource: ResourceKind,
    pub eligible_engines: &'static [CloudEngine],
    pub signals: &'static [MetricRule],
    pub lookback_days: u16,
    pub remediation: Remediation,
}

const CACHE_ENGINES: &[CloudEngine] = &[CloudEngine::RedisOss, CloudEngine::Valkey];

const CACHE_SIGNALS: &[MetricRule] = &[MetricRule {
    identity: MetricIdentity::ProcessedCommands,
    unit: MetricUnit::Count,
    statistic: MetricStatistic::Sum,
    scope: MetricScope::CacheNode,
}];

const REDSHIFT_SIGNALS: &[MetricRule] = &[
    MetricRule {
        identity: MetricIdentity::QueriesCompleted,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Sum,
        scope: MetricScope::Cluster,
    },
    MetricRule {
        identity: MetricIdentity::DatabaseConnections,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Maximum,
        scope: MetricScope::Cluster,
    },
];

const ELASTICACHE_POLICY: PolicyDefinition = PolicyDefinition {
    check: CheckId::IdleElastiCacheCluster,
    resource: ResourceKind::ElastiCacheCacheCluster,
    eligible_engines: CACHE_ENGINES,
    signals: CACHE_SIGNALS,
    lookback_days: 30,
    remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
};

const REDSHIFT_POLICY: PolicyDefinition = PolicyDefinition {
    check: CheckId::IdleRedshiftCluster,
    resource: ResourceKind::RedshiftCluster,
    eligible_engines: &[],
    signals: REDSHIFT_SIGNALS,
    lookback_days: 30,
    remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    InvalidLookback,
    InvalidWindow,
    InvalidIdentifier,
    EmptySeries,
    TooManySamples,
    DuplicateSample,
    OutOfOrderSample,
    TimestampOutOfRange,
    PartialWindow,
    ValueOutOfRange,
    WrongMetric,
    WrongUnit,
    WrongStatistic,
    WrongScope,
    PartialNodeCoverage,
    DuplicateNode,
    NodeOutOfScope,
    ClusterIdentityMismatch,
    RegionIdentityMismatch,
    ScopeIdentityMismatch,
    ExclusionEvidenceMissing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum IneligibleReason {
    UnsupportedEngine,
    Protected,
    RetentionLocked,
    Standby,
    ReservedOrDisasterRecovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum UnpricedReason {
    NoProvenBillableQuantity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Evidence {
    CacheCluster {
        covered_nodes: usize,
        days: u16,
    },
    RedshiftCluster {
        query_days: u16,
        connection_days: u16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Finding {
    pub check: CheckId,
    pub evidence: Evidence,
    pub unpriced_reason: UnpricedReason,
    pub remediation: Remediation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheInput {
    pub cluster_id: String,
    pub engine: CloudEngine,
    pub region_id: String,
    pub window_start_ms: i64,
    pub lookback_days: u16,
    pub expected_node_ids: Vec<String>,
    pub nodes: Vec<NodeEvidence>,
    pub protected: bool,
    pub retention_locked: bool,
    pub standby: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedshiftInput {
    pub cluster_id: String,
    pub region_id: String,
    pub window_start_ms: i64,
    pub lookback_days: u16,
    pub queries: Series,
    pub connections: Series,
    pub protected: bool,
    pub retention_locked: bool,
    pub reserved_or_dr: Option<bool>,
}

/// Digested cache facts. `validation` is `Ok(true)` when every node's every day is zero,
/// `Ok(false)` when any sample is nonzero, and `Err` when the evidence is not assessable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct CacheDecision {
    pub engine_supported: bool,
    pub protected: bool,
    pub retention_locked: bool,
    pub standby: Option<bool>,
    pub covered_nodes: usize,
    pub lookback_days: u16,
    pub validation: Result<bool, NotAssessedReason>,
    pub remediation: Remediation,
}

/// Digested Redshift facts. `validation` is `Ok(true)` when queries and connections are all zero,
/// `Ok(false)` when either has a nonzero day, and `Err` when the evidence is not assessable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RedshiftDecision {
    pub protected: bool,
    pub retention_locked: bool,
    pub reserved_or_dr: Option<bool>,
    pub lookback_days: u16,
    pub validation: Result<bool, NotAssessedReason>,
    pub remediation: Remediation,
}

pub const MAX_NODES: usize = 16;
pub const MAX_IDENTIFIER_BYTES: usize = 128;
pub const MAX_DAILY_POINTS: usize = 30;
pub const MAX_COUNT: u64 = 1_000_000_000;
pub const MAX_PERCENT_MILLI: u32 = 100_000;
pub const LOOKBACK_DAYS: u16 = 30;
const DAY_MS: i64 = 86_400_000;

#[cfg(inventory_verus)]
verus! {

pub open spec fn idle_model(check: CheckId, evidence: Evidence, remediation: Remediation) -> Classification {
    Classification::Idle {
        finding: Finding {
            check,
            evidence,
            unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
            remediation,
        },
    }
}

pub open spec fn cache_model(d: CacheDecision) -> Classification {
    if !d.engine_supported {
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::UnsupportedEngine,
        }
    } else if d.protected {
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::Protected,
        }
    } else if d.retention_locked {
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::RetentionLocked,
        }
    } else {
        match d.standby {
            None => Classification::NotAssessed {
                check: CheckId::IdleElastiCacheCluster,
                reason: NotAssessedReason::ExclusionEvidenceMissing,
            },
            Some(true) => Classification::NotEligible {
                check: CheckId::IdleElastiCacheCluster,
                reason: IneligibleReason::Standby,
            },
            Some(false) => match d.validation {
                Err(reason) => Classification::NotAssessed {
                    check: CheckId::IdleElastiCacheCluster,
                    reason,
                },
                Ok(true) => idle_model(
                    CheckId::IdleElastiCacheCluster,
                    Evidence::CacheCluster { covered_nodes: d.covered_nodes, days: d.lookback_days },
                    d.remediation,
                ),
                Ok(false) => Classification::NoFinding { check: CheckId::IdleElastiCacheCluster },
            },
        }
    }
}

pub open spec fn redshift_model(d: RedshiftDecision) -> Classification {
    if d.protected {
        Classification::NotEligible {
            check: CheckId::IdleRedshiftCluster,
            reason: IneligibleReason::Protected,
        }
    } else if d.retention_locked {
        Classification::NotEligible {
            check: CheckId::IdleRedshiftCluster,
            reason: IneligibleReason::RetentionLocked,
        }
    } else {
        match d.reserved_or_dr {
            None => Classification::NotAssessed {
                check: CheckId::IdleRedshiftCluster,
                reason: NotAssessedReason::ExclusionEvidenceMissing,
            },
            Some(true) => Classification::NotEligible {
                check: CheckId::IdleRedshiftCluster,
                reason: IneligibleReason::ReservedOrDisasterRecovery,
            },
            Some(false) => match d.validation {
                Err(reason) => Classification::NotAssessed {
                    check: CheckId::IdleRedshiftCluster,
                    reason,
                },
                Ok(true) => idle_model(
                    CheckId::IdleRedshiftCluster,
                    Evidence::RedshiftCluster { query_days: d.lookback_days, connection_days: d.lookback_days },
                    d.remediation,
                ),
                Ok(false) => Classification::NoFinding { check: CheckId::IdleRedshiftCluster },
            },
        }
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == idle_model(check, evidence, remediation)))]
fn idle_finding(check: CheckId, evidence: Evidence, remediation: Remediation) -> Classification {
    Classification::Idle {
        finding: Finding {
            check,
            evidence,
            unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
            remediation,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == cache_model(decision)))]
pub fn classify_cache_decision(decision: CacheDecision) -> Classification {
    let check = CheckId::IdleElastiCacheCluster;
    if !decision.engine_supported {
        return Classification::NotEligible {
            check,
            reason: IneligibleReason::UnsupportedEngine,
        };
    }
    if decision.protected {
        return Classification::NotEligible {
            check,
            reason: IneligibleReason::Protected,
        };
    }
    if decision.retention_locked {
        return Classification::NotEligible {
            check,
            reason: IneligibleReason::RetentionLocked,
        };
    }
    match decision.standby {
        None => {
            return Classification::NotAssessed {
                check,
                reason: NotAssessedReason::ExclusionEvidenceMissing,
            };
        }
        Some(true) => {
            return Classification::NotEligible {
                check,
                reason: IneligibleReason::Standby,
            };
        }
        Some(false) => {}
    }
    match decision.validation {
        Err(reason) => Classification::NotAssessed { check, reason },
        Ok(true) => idle_finding(
            check,
            Evidence::CacheCluster {
                covered_nodes: decision.covered_nodes,
                days: decision.lookback_days,
            },
            decision.remediation,
        ),
        Ok(false) => Classification::NoFinding { check },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == redshift_model(decision)))]
pub fn classify_redshift_decision(decision: RedshiftDecision) -> Classification {
    let check = CheckId::IdleRedshiftCluster;
    if decision.protected {
        return Classification::NotEligible {
            check,
            reason: IneligibleReason::Protected,
        };
    }
    if decision.retention_locked {
        return Classification::NotEligible {
            check,
            reason: IneligibleReason::RetentionLocked,
        };
    }
    match decision.reserved_or_dr {
        None => {
            return Classification::NotAssessed {
                check,
                reason: NotAssessedReason::ExclusionEvidenceMissing,
            };
        }
        Some(true) => {
            return Classification::NotEligible {
                check,
                reason: IneligibleReason::ReservedOrDisasterRecovery,
            };
        }
        Some(false) => {}
    }
    match decision.validation {
        Err(reason) => Classification::NotAssessed { check, reason },
        Ok(true) => idle_finding(
            check,
            Evidence::RedshiftCluster {
                query_days: decision.lookback_days,
                connection_days: decision.lookback_days,
            },
            decision.remediation,
        ),
        Ok(false) => Classification::NoFinding { check },
    }
}

pub fn policy(check: CheckId) -> &'static PolicyDefinition {
    match check {
        CheckId::IdleElastiCacheCluster => &ELASTICACHE_POLICY,
        CheckId::IdleRedshiftCluster => &REDSHIFT_POLICY,
    }
}

fn valid_identifier(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_IDENTIFIER_BYTES && id.is_ascii()
}

fn window_end(start: i64, days: u16) -> Result<i64, NotAssessedReason> {
    if days != LOOKBACK_DAYS {
        return Err(NotAssessedReason::InvalidLookback);
    }
    if start < 0 || start % DAY_MS != 0 {
        return Err(NotAssessedReason::InvalidWindow);
    }
    let span = i64::from(days)
        .checked_mul(DAY_MS)
        .ok_or(NotAssessedReason::InvalidWindow)?;
    start
        .checked_add(span)
        .ok_or(NotAssessedReason::InvalidWindow)
}

fn reading_is_zero(reading: MetricReading, unit: MetricUnit) -> Result<bool, NotAssessedReason> {
    match (reading, unit) {
        (MetricReading::Count(value), MetricUnit::Count) if value <= MAX_COUNT => Ok(value == 0),
        (MetricReading::PercentMilli(value), MetricUnit::Percent) if value <= MAX_PERCENT_MILLI => {
            Ok(value == 0)
        }
        (MetricReading::Count(_), MetricUnit::Count)
        | (MetricReading::PercentMilli(_), MetricUnit::Percent) => {
            Err(NotAssessedReason::ValueOutOfRange)
        }
        _ => Err(NotAssessedReason::WrongUnit),
    }
}

fn validate_series(
    series: &Series,
    rule: MetricRule,
    cluster_id: &str,
    region_id: &str,
    scope_id: &str,
    start: i64,
    end: i64,
) -> Result<bool, NotAssessedReason> {
    if series.identity != rule.identity {
        return Err(NotAssessedReason::WrongMetric);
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
    for pair in series.samples.windows(2) {
        if let [prior, next] = pair {
            if prior.timestamp_ms == next.timestamp_ms {
                return Err(NotAssessedReason::DuplicateSample);
            }
            if prior.timestamp_ms > next.timestamp_ms {
                return Err(NotAssessedReason::OutOfOrderSample);
            }
        }
    }
    let mut all_zero = true;
    for (day, sample) in series.samples.iter().enumerate() {
        if sample.timestamp_ms < start || sample.timestamp_ms >= end {
            return Err(NotAssessedReason::TimestampOutOfRange);
        }
        let day_offset = i64::try_from(day)
            .ok()
            .and_then(|day| day.checked_mul(DAY_MS))
            .ok_or(NotAssessedReason::InvalidWindow)?;
        let expected = start
            .checked_add(day_offset)
            .ok_or(NotAssessedReason::InvalidWindow)?;
        if sample.timestamp_ms != expected {
            return Err(NotAssessedReason::PartialWindow);
        }
        all_zero &= reading_is_zero(sample.reading, series.unit)?;
    }
    Ok(all_zero)
}

fn valid_resource_identity(cluster_id: &str, region_id: &str) -> bool {
    valid_identifier(cluster_id) && valid_identifier(region_id)
}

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
            .iter()
            .take(index)
            .any(|prior| prior == id)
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
            .iter()
            .take(index)
            .any(|prior| prior.node_id == node.node_id)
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

/// Validates every node's evidence before activity decides, so a malformed node is reported
/// whichever node order the input uses.
fn validate_cache(
    input: &CacheInput,
    definition: &PolicyDefinition,
) -> Result<bool, NotAssessedReason> {
    let end = window_end(input.window_start_ms, input.lookback_days)?;
    if !valid_resource_identity(&input.cluster_id, &input.region_id) {
        return Err(NotAssessedReason::InvalidIdentifier);
    }
    cache_coverage_valid(input)?;
    let Some(rule) = definition.signals.first().copied() else {
        return Err(NotAssessedReason::WrongMetric);
    };
    let mut all_nodes_zero = true;
    for node in &input.nodes {
        let all_zero = validate_series(
            &node.processed_commands,
            rule,
            &input.cluster_id,
            &input.region_id,
            &node.node_id,
            input.window_start_ms,
            end,
        )?;
        all_nodes_zero &= all_zero;
    }
    Ok(all_nodes_zero)
}

fn validate_redshift(
    input: &RedshiftInput,
    definition: &PolicyDefinition,
) -> Result<bool, NotAssessedReason> {
    let end = window_end(input.window_start_ms, input.lookback_days)?;
    if !valid_resource_identity(&input.cluster_id, &input.region_id) {
        return Err(NotAssessedReason::InvalidIdentifier);
    }
    let [queries_rule, connections_rule] = definition.signals else {
        return Err(NotAssessedReason::WrongMetric);
    };
    let queries_zero = validate_series(
        &input.queries,
        *queries_rule,
        &input.cluster_id,
        &input.region_id,
        &input.cluster_id,
        input.window_start_ms,
        end,
    )?;
    let connections_zero = validate_series(
        &input.connections,
        *connections_rule,
        &input.cluster_id,
        &input.region_id,
        &input.cluster_id,
        input.window_start_ms,
        end,
    )?;
    Ok(queries_zero && connections_zero)
}

pub fn classify_cache(input: &CacheInput) -> Classification {
    let definition = policy(CheckId::IdleElastiCacheCluster);
    classify_cache_decision(CacheDecision {
        engine_supported: definition.eligible_engines.contains(&input.engine),
        protected: input.protected,
        retention_locked: input.retention_locked,
        standby: input.standby,
        covered_nodes: input.nodes.len(),
        lookback_days: input.lookback_days,
        validation: validate_cache(input, definition),
        remediation: definition.remediation,
    })
}

pub fn classify_redshift(input: &RedshiftInput) -> Classification {
    let definition = policy(CheckId::IdleRedshiftCluster);
    classify_redshift_decision(RedshiftDecision {
        protected: input.protected,
        retention_locked: input.retention_locked,
        reserved_or_dr: input.reserved_or_dr,
        lookback_days: input.lookback_days,
        validation: validate_redshift(input, definition),
        remediation: definition.remediation,
    })
}

#[cfg(not(any(inventory_verus, flux)))]
mod consumer;
#[cfg(not(any(inventory_verus, flux)))]
pub use consumer::{
    IDLE_CONFIDENCE_PERMILLE, IDLE_RULE_VERSION, IntakeError, IntakeOutcome, Observation,
    record_observation,
};

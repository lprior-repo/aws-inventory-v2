#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
pub enum IneligibleReason {
    UnsupportedEngine,
    Protected,
    RetentionLocked,
    Standby,
    ReservedOrDisasterRecovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NoProvenBillableQuantity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    CacheCluster { covered_nodes: usize, days: u16 },
    RedshiftCluster { cpu_days: u16, connection_days: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub check: CheckId,
    pub evidence: Evidence,
    pub unpriced_reason: UnpricedReason,
    pub remediation: Remediation,
}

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
    pub cpu: Series,
    pub connections: Series,
    pub protected: bool,
    pub retention_locked: bool,
    pub reserved_or_dr: Option<bool>,
}

pub const MAX_NODES: usize = 16;
pub const MAX_IDENTIFIER_BYTES: usize = 128;
pub const MAX_DAILY_POINTS: usize = 30;
pub const MAX_COUNT: u64 = 1_000_000_000;
pub const MAX_PERCENT_MILLI: u32 = 100_000;
pub const LOOKBACK_DAYS: u16 = 30;
const DAY_MS: i64 = 86_400_000;

pub fn policy(check: CheckId) -> &'static PolicyDefinition {
    match check {
        CheckId::IdleElastiCacheCluster => &ELASTICACHE_POLICY,
        CheckId::IdleRedshiftCluster => &REDSHIFT_POLICY,
    }
}

fn not_assessed(check: CheckId, reason: NotAssessedReason) -> Classification {
    Classification::NotAssessed { check, reason }
}

fn not_eligible(check: CheckId, reason: IneligibleReason) -> Classification {
    Classification::NotEligible { check, reason }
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

fn protection_reason(protected: bool, retained: bool) -> Option<IneligibleReason> {
    if protected {
        Some(IneligibleReason::Protected)
    } else if retained {
        Some(IneligibleReason::RetentionLocked)
    } else {
        None
    }
}

fn idle_finding(check: CheckId, evidence: Evidence) -> Classification {
    Classification::Idle {
        finding: Finding {
            check,
            evidence,
            unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
            remediation: policy(check).remediation,
        },
    }
}

pub fn classify_cache(input: &CacheInput) -> Classification {
    let check = CheckId::IdleElastiCacheCluster;
    let definition = policy(check);
    if !definition.eligible_engines.contains(&input.engine) {
        return not_eligible(check, IneligibleReason::UnsupportedEngine);
    }
    if let Some(reason) = protection_reason(input.protected, input.retention_locked) {
        return not_eligible(check, reason);
    }
    match input.standby {
        Some(false) => {}
        Some(true) => return not_eligible(check, IneligibleReason::Standby),
        None => return not_assessed(check, NotAssessedReason::ExclusionEvidenceMissing),
    }
    let end = match window_end(input.window_start_ms, input.lookback_days) {
        Ok(end) => end,
        Err(reason) => return not_assessed(check, reason),
    };
    if !valid_resource_identity(&input.cluster_id, &input.region_id) {
        return not_assessed(check, NotAssessedReason::InvalidIdentifier);
    }
    if let Err(reason) = cache_coverage_valid(input) {
        return not_assessed(check, reason);
    }
    let Some(rule) = definition.signals.first().copied() else {
        return not_assessed(check, NotAssessedReason::WrongMetric);
    };
    for node in &input.nodes {
        let all_zero = match validate_series(
            &node.processed_commands,
            rule,
            &input.cluster_id,
            &input.region_id,
            &node.node_id,
            input.window_start_ms,
            end,
        ) {
            Ok(all_zero) => all_zero,
            Err(reason) => return not_assessed(check, reason),
        };
        if !all_zero {
            return Classification::NoFinding { check };
        }
    }
    idle_finding(
        check,
        Evidence::CacheCluster {
            covered_nodes: input.nodes.len(),
            days: input.lookback_days,
        },
    )
}

pub fn classify_redshift(input: &RedshiftInput) -> Classification {
    let check = CheckId::IdleRedshiftCluster;
    let definition = policy(check);
    if let Some(reason) = protection_reason(input.protected, input.retention_locked) {
        return not_eligible(check, reason);
    }
    match input.reserved_or_dr {
        Some(false) => {}
        Some(true) => {
            return not_eligible(check, IneligibleReason::ReservedOrDisasterRecovery);
        }
        None => return not_assessed(check, NotAssessedReason::ExclusionEvidenceMissing),
    }
    let end = match window_end(input.window_start_ms, input.lookback_days) {
        Ok(end) => end,
        Err(reason) => return not_assessed(check, reason),
    };
    if !valid_resource_identity(&input.cluster_id, &input.region_id) {
        return not_assessed(check, NotAssessedReason::InvalidIdentifier);
    }
    let [cpu_rule, connections_rule] = definition.signals else {
        return not_assessed(check, NotAssessedReason::WrongMetric);
    };
    let cpu_zero = match validate_series(
        &input.cpu,
        *cpu_rule,
        &input.cluster_id,
        &input.region_id,
        &input.cluster_id,
        input.window_start_ms,
        end,
    ) {
        Ok(all_zero) => all_zero,
        Err(reason) => return not_assessed(check, reason),
    };
    let connections_zero = match validate_series(
        &input.connections,
        *connections_rule,
        &input.cluster_id,
        &input.region_id,
        &input.cluster_id,
        input.window_start_ms,
        end,
    ) {
        Ok(all_zero) => all_zero,
        Err(reason) => return not_assessed(check, reason),
    };
    if !cpu_zero || !connections_zero {
        return Classification::NoFinding { check };
    }
    idle_finding(
        check,
        Evidence::RedshiftCluster {
            cpu_days: input.lookback_days,
            connection_days: input.lookback_days,
        },
    )
}

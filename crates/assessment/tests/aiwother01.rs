#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::waste::wother01::{
    self, CacheInput, CheckId, Classification, CloudEngine, Evidence, IneligibleReason,
    MAX_DAILY_POINTS, MAX_IDENTIFIER_BYTES, MAX_NODES, MetricIdentity, MetricReading, MetricScope,
    MetricStatistic, MetricUnit, NodeEvidence, NotAssessedReason, RedshiftInput, Remediation,
    ResourceKind, Sample, Series, UnpricedReason,
};

const START: i64 = 1_699_920_000_000;
const CACHE_ID: &str = "cache-a";
const CACHE_NODE_A: &str = "cache-a-001";
const CACHE_NODE_B: &str = "cache-a-002";
const REDSHIFT_ID: &str = "redshift-a";
const REGION: &str = "us-east-1";

fn samples(values: &[u64]) -> Vec<Sample> {
    values
        .iter()
        .enumerate()
        .map(|(day, value)| Sample {
            timestamp_ms: START + day as i64 * 86_400_000,
            reading: MetricReading::Count(*value),
        })
        .collect()
}

fn percent_samples(values: &[u32]) -> Vec<Sample> {
    values
        .iter()
        .enumerate()
        .map(|(day, value)| Sample {
            timestamp_ms: START + day as i64 * 86_400_000,
            reading: MetricReading::PercentMilli(*value),
        })
        .collect()
}

fn cache_series(node: &str, values: &[u64]) -> Series {
    Series {
        identity: MetricIdentity::ProcessedCommands,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Sum,
        scope: MetricScope::CacheNode,
        scope_id: node.to_owned(),
        owner_cluster_id: CACHE_ID.to_owned(),
        region_id: REGION.to_owned(),
        samples: samples(values),
    }
}

fn node(node_id: &str, values: &[u64]) -> NodeEvidence {
    NodeEvidence {
        node_id: node_id.to_owned(),
        processed_commands: cache_series(node_id, values),
    }
}

fn cache(nodes: Vec<NodeEvidence>) -> CacheInput {
    CacheInput {
        cluster_id: CACHE_ID.to_owned(),
        engine: CloudEngine::RedisOss,
        region_id: REGION.to_owned(),
        window_start_ms: START,
        lookback_days: 30,
        expected_node_ids: vec![CACHE_NODE_A.to_owned(), CACHE_NODE_B.to_owned()],
        nodes,
        protected: false,
        retention_locked: false,
        standby: Some(false),
    }
}

fn zeros_count() -> [u64; 30] {
    [0; 30]
}

fn redshift_queries(values: &[u64]) -> Series {
    Series {
        identity: MetricIdentity::QueriesCompleted,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Sum,
        scope: MetricScope::Cluster,
        scope_id: REDSHIFT_ID.to_owned(),
        owner_cluster_id: REDSHIFT_ID.to_owned(),
        region_id: REGION.to_owned(),
        samples: samples(values),
    }
}

fn redshift_connections(values: &[u64]) -> Series {
    Series {
        identity: MetricIdentity::DatabaseConnections,
        unit: MetricUnit::Count,
        statistic: MetricStatistic::Maximum,
        scope: MetricScope::Cluster,
        scope_id: REDSHIFT_ID.to_owned(),
        owner_cluster_id: REDSHIFT_ID.to_owned(),
        region_id: REGION.to_owned(),
        samples: samples(values),
    }
}

fn redshift() -> RedshiftInput {
    RedshiftInput {
        cluster_id: REDSHIFT_ID.to_owned(),
        region_id: REGION.to_owned(),
        window_start_ms: START,
        lookback_days: 30,
        queries: redshift_queries(&[0; 30]),
        connections: redshift_connections(&[0; 30]),
        protected: false,
        retention_locked: false,
        reserved_or_dr: Some(false),
    }
}

#[test]
fn table_exposes_stable_eligible_kind_signal_lookback_and_remediation() {
    let cache_policy = wother01::policy(CheckId::IdleElastiCacheCluster);
    let redshift_policy = wother01::policy(CheckId::IdleRedshiftCluster);
    assert_eq!(cache_policy.check, CheckId::IdleElastiCacheCluster);
    assert_eq!(cache_policy.resource, ResourceKind::ElastiCacheCacheCluster);
    assert_eq!(
        cache_policy.eligible_engines,
        &[CloudEngine::RedisOss, CloudEngine::Valkey]
    );
    assert_eq!(cache_policy.lookback_days, 30);
    assert_eq!(cache_policy.signals.len(), 1);
    assert_eq!(
        cache_policy.signals[0].identity,
        MetricIdentity::ProcessedCommands
    );
    assert_eq!(cache_policy.signals[0].unit, MetricUnit::Count);
    assert_eq!(cache_policy.signals[0].statistic, MetricStatistic::Sum);
    assert_eq!(
        cache_policy.remediation,
        Remediation::OwnerReviewBeforeCacheResizeOrRetirement
    );

    assert_eq!(redshift_policy.check, CheckId::IdleRedshiftCluster);
    assert_eq!(redshift_policy.resource, ResourceKind::RedshiftCluster);
    assert!(redshift_policy.eligible_engines.is_empty());
    assert_eq!(redshift_policy.lookback_days, 30);
    assert_eq!(redshift_policy.signals.len(), 2);
    assert_eq!(
        redshift_policy.signals[0].identity,
        MetricIdentity::QueriesCompleted
    );
    assert_eq!(redshift_policy.signals[0].unit, MetricUnit::Count);
    assert_eq!(redshift_policy.signals[0].statistic, MetricStatistic::Sum);
    assert_eq!(
        redshift_policy.signals[1].identity,
        MetricIdentity::DatabaseConnections
    );
    assert_eq!(redshift_policy.signals[1].unit, MetricUnit::Count);
    assert_eq!(
        redshift_policy.remediation,
        Remediation::OwnerReviewBeforeRedshiftSuspendOrResize
    );
}

#[test]
fn idle_cache_yields_only_its_evidence_and_explicit_unpriced_reason() {
    let result = wother01::classify_cache(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]));
    assert_eq!(
        result,
        Classification::Idle {
            finding: wother01::Finding {
                check: CheckId::IdleElastiCacheCluster,
                evidence: Evidence::CacheCluster {
                    covered_nodes: 2,
                    days: 30,
                },
                unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
                remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
            }
        }
    );
}

#[test]
fn idle_redshift_requires_both_cluster_level_series_yielding_only_its_id() {
    let mut partial_connections = redshift();
    partial_connections.connections.samples.pop();
    assert_eq!(
        wother01::classify_redshift(&partial_connections),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::PartialWindow,
        }
    );

    let mut misplaced_connections = redshift();
    misplaced_connections.connections.scope = MetricScope::CacheNode;
    assert_eq!(
        wother01::classify_redshift(&misplaced_connections),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongScope,
        }
    );

    let mut misplaced_queries = redshift();
    misplaced_queries.queries.scope = MetricScope::CacheNode;
    assert_eq!(
        wother01::classify_redshift(&misplaced_queries),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongScope,
        }
    );

    let result = wother01::classify_redshift(&redshift());
    assert_eq!(
        result,
        Classification::Idle {
            finding: wother01::Finding {
                check: CheckId::IdleRedshiftCluster,
                evidence: Evidence::RedshiftCluster {
                    query_days: 30,
                    connection_days: 30,
                },
                unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
                remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
            }
        }
    );
}

#[test]
fn any_active_sample_blocks_its_idle_finding() {
    let mut commands = zeros_count();
    commands[19] = 1;
    assert_eq!(
        wother01::classify_cache(&cache(vec![
            node(CACHE_NODE_A, &commands),
            node(CACHE_NODE_B, &zeros_count()),
        ])),
        Classification::NoFinding {
            check: CheckId::IdleElastiCacheCluster
        }
    );

    let mut connections = zeros_count();
    connections[11] = 2;
    let mut input = redshift();
    input.connections = redshift_connections(&connections);
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NoFinding {
            check: CheckId::IdleRedshiftCluster
        }
    );
}

#[test]
fn partial_or_mismatched_cache_coverage_is_not_assessed() {
    let partial = wother01::classify_cache(&cache(vec![node(CACHE_NODE_A, &zeros_count())]));
    assert_eq!(
        partial,
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::PartialNodeCoverage,
        }
    );

    let duplicate = wother01::classify_cache(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_A, &zeros_count()),
    ]));
    assert_eq!(
        duplicate,
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::DuplicateNode,
        }
    );

    let out_of_scope = wother01::classify_cache(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node("other-cache-node", &zeros_count()),
    ]));
    assert_eq!(
        out_of_scope,
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::NodeOutOfScope,
        }
    );
}

#[test]
fn metric_scope_identity_statistics_and_units_are_validated() {
    let mut input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    input.nodes[0].processed_commands.unit = MetricUnit::Percent;
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::WrongUnit,
        }
    );

    let mut input = redshift();
    input.queries.scope = MetricScope::CacheNode;
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongScope,
        }
    );

    let mut input = redshift();
    input.connections.scope_id = "another-cluster".to_owned();
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::ScopeIdentityMismatch,
        }
    );

    let mut input = redshift();
    input.connections.statistic = MetricStatistic::Sum;
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongStatistic,
        }
    );

    let mut input = redshift();
    input.connections.unit = MetricUnit::Percent;
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongUnit,
        }
    );
}

#[test]
fn missing_duplicate_out_of_order_and_out_of_range_samples_are_not_assessed() {
    let base = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    let mut input = base.clone();
    input.nodes[0].processed_commands.samples.pop();
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::PartialWindow,
        }
    );

    let mut input = base.clone();
    input.nodes[0].processed_commands.samples[5].timestamp_ms =
        input.nodes[0].processed_commands.samples[4].timestamp_ms;
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::DuplicateSample,
        }
    );

    let mut input = base.clone();
    input.nodes[0].processed_commands.samples.swap(5, 6);
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::OutOfOrderSample,
        }
    );

    let mut input = base;
    input.nodes[0].processed_commands.samples[5].reading =
        MetricReading::Count(wother01::MAX_COUNT + 1);
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::ValueOutOfRange,
        }
    );
}

#[test]
fn protection_and_retention_gates_prevent_cleanup_guidance() {
    let mut cache_input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    cache_input.protected = true;
    assert_eq!(
        wother01::classify_cache(&cache_input),
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::Protected,
        }
    );
    cache_input.protected = false;
    cache_input.retention_locked = true;
    assert_eq!(
        wother01::classify_cache(&cache_input),
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::RetentionLocked,
        }
    );

    let mut redshift_input = redshift();
    redshift_input.protected = true;
    assert_eq!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotEligible {
            check: CheckId::IdleRedshiftCluster,
            reason: IneligibleReason::Protected,
        }
    );
}

#[test]
fn wrong_lookback_unsupported_engine_and_invalid_identifiers_never_match() {
    let mut cache_input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    cache_input.lookback_days = 7;
    assert_eq!(
        wother01::classify_cache(&cache_input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::InvalidLookback,
        }
    );
    cache_input.lookback_days = 30;
    cache_input.engine = CloudEngine::Memcached;
    assert_eq!(
        wother01::classify_cache(&cache_input),
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::UnsupportedEngine,
        }
    );
    cache_input.engine = CloudEngine::Valkey;
    cache_input.cluster_id = "".to_owned();
    assert_eq!(
        wother01::classify_cache(&cache_input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::InvalidIdentifier,
        }
    );
}

#[test]
fn bounded_input_caps_are_enforced() {
    let mut input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    input.cluster_id = "x".repeat(MAX_IDENTIFIER_BYTES + 1);
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::InvalidIdentifier,
        }
    );
    input.cluster_id = CACHE_ID.to_owned();
    input.expected_node_ids = (0..MAX_NODES + 1).map(|n| n.to_string()).collect();
    input.nodes = input
        .expected_node_ids
        .iter()
        .map(|id| node(id, &zeros_count()))
        .collect();
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::PartialNodeCoverage,
        }
    );

    let mut redshift_input = redshift();
    redshift_input.queries.samples.resize(
        MAX_DAILY_POINTS + 1,
        Sample {
            timestamp_ms: START,
            reading: MetricReading::PercentMilli(0),
        },
    );
    assert_eq!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::TooManySamples,
        }
    );
}

#[test]
fn check_ids_are_stable_and_separate() {
    assert_eq!(
        CheckId::IdleElastiCacheCluster.as_str(),
        "wother01.idle_elasticache_cluster"
    );
    assert_eq!(
        CheckId::IdleRedshiftCluster.as_str(),
        "wother01.idle_redshift_cluster"
    );
    assert_ne!(
        CheckId::IdleElastiCacheCluster.as_str(),
        CheckId::IdleRedshiftCluster.as_str()
    );
}

#[test]
fn redshift_partial_coverage_and_identity_mismatch_are_not_assessed() {
    let mut input = redshift();
    input.queries.samples.pop();
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::PartialWindow,
        }
    );

    let mut input = redshift();
    input.queries.owner_cluster_id = "another-cluster".to_owned();
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::ClusterIdentityMismatch,
        }
    );

    let mut input = redshift();
    input.queries.region_id = "us-west-2".to_owned();
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::RegionIdentityMismatch,
        }
    );
}

#[test]
fn mixed_evidence_never_duplicates_subject_or_check() {
    let result = wother01::classify_cache(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]));
    let Classification::Idle { finding } = result else {
        panic!("complete idle cache evidence should match");
    };
    assert_eq!(finding.check, CheckId::IdleElastiCacheCluster);
    assert_eq!(
        finding.unpriced_reason,
        UnpricedReason::NoProvenBillableQuantity
    );
    assert_ne!(finding.check, CheckId::IdleRedshiftCluster);
}

#[test]
fn standby_cache_is_not_idle_and_unknown_standby_is_not_assessed() {
    let mut input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    input.standby = Some(true);
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::Standby,
        }
    );
    input.standby = None;
    assert_eq!(
        wother01::classify_cache(&input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::ExclusionEvidenceMissing,
        }
    );
}

#[test]
fn reserved_or_dr_redshift_is_not_idle_and_unknown_designation_is_not_assessed() {
    let mut input = redshift();
    input.reserved_or_dr = Some(true);
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotEligible {
            check: CheckId::IdleRedshiftCluster,
            reason: IneligibleReason::ReservedOrDisasterRecovery,
        }
    );
    input.reserved_or_dr = None;
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::ExclusionEvidenceMissing,
        }
    );
}

#[test]
fn one_query_on_any_day_blocks_redshift_idle() {
    let mut queries = [0_u64; 30];
    queries[14] = 1;
    let mut input = redshift();
    input.queries = redshift_queries(&queries);
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NoFinding {
            check: CheckId::IdleRedshiftCluster,
        }
    );
}

#[test]
fn redshift_cpu_series_is_not_query_evidence() {
    let mut input = redshift();
    input.queries.identity = MetricIdentity::CpuUtilization;
    input.queries.unit = MetricUnit::Percent;
    input.queries.statistic = MetricStatistic::Maximum;
    input.queries.samples = percent_samples(&[0; 30]);
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongMetric,
        }
    );
}

#[test]
fn active_and_incomplete_cache_evidence_report_consistent_classification() {
    let mut commands = zeros_count();
    commands[19] = 1;
    let active = node(CACHE_NODE_A, &commands);
    let partial = node(CACHE_NODE_B, &zeros_count()[..29]);
    let expected = Classification::NotAssessed {
        check: CheckId::IdleElastiCacheCluster,
        reason: NotAssessedReason::PartialWindow,
    };
    assert_eq!(
        wother01::classify_cache(&cache(vec![partial.clone(), active.clone()])),
        expected
    );
    assert_eq!(
        wother01::classify_cache(&cache(vec![active, partial])),
        expected
    );
}

#[test]
fn active_cache_node_does_not_hide_a_malformed_node_in_either_order() {
    let mut commands = zeros_count();
    commands[19] = 1;
    let active = node(CACHE_NODE_A, &commands);
    let mut malformed = node(CACHE_NODE_B, &zeros_count());
    malformed.processed_commands.unit = MetricUnit::Percent;
    let expected = Classification::NotAssessed {
        check: CheckId::IdleElastiCacheCluster,
        reason: NotAssessedReason::WrongUnit,
    };
    assert_eq!(
        wother01::classify_cache(&cache(vec![active.clone(), malformed.clone()])),
        expected
    );
    assert_eq!(
        wother01::classify_cache(&cache(vec![malformed, active])),
        expected
    );
}

#[test]
fn missing_workload_history_is_not_assessed_for_both_checks() {
    let mut cache_input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    cache_input.nodes[0].processed_commands.samples.clear();
    assert_eq!(
        wother01::classify_cache(&cache_input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::EmptySeries,
        }
    );

    let mut redshift_input = redshift();
    redshift_input.queries.samples.clear();
    assert_eq!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::EmptySeries,
        }
    );

    let mut redshift_input = redshift();
    redshift_input.connections.samples.clear();
    assert_eq!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::EmptySeries,
        }
    );
}

#[path = "aiwother01/consumer.rs"]
mod consumer;

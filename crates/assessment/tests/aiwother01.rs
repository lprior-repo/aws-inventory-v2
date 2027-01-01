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
            timestamp_ms: START
                + i64::try_from(day).expect("sample day index should fit in i64") * 86_400_000,
            reading: MetricReading::Count(*value),
        })
        .collect()
}

fn percent_samples(values: &[u32]) -> Vec<Sample> {
    values
        .iter()
        .enumerate()
        .map(|(day, value)| Sample {
            timestamp_ms: START
                + i64::try_from(day).expect("sample day index should fit in i64") * 86_400_000,
            reading: MetricReading::PercentMilli(*value),
        })
        .collect()
}

fn cache_series(node: &str, values: &[u64]) -> Series {
    Series {
        source: "AWS/ElastiCache".to_owned(),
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
        account_id: "123456789012".to_owned(),
        engine: CloudEngine::RedisOss,
        region_id: REGION.to_owned(),
        window_start_ms: START,
        lookback_days: 30,
        expected_node_ids: vec![CACHE_NODE_A.to_owned(), CACHE_NODE_B.to_owned()],
        nodes,
        protected: false,
        retention_locked: false,
    }
}

fn zeros_count() -> [u64; 30] {
    [0; 30]
}

fn redshift_cpu(values: &[u32]) -> Series {
    Series {
        source: "AWS/Redshift".to_owned(),
        identity: MetricIdentity::CpuUtilization,
        unit: MetricUnit::Percent,
        statistic: MetricStatistic::Maximum,
        scope: MetricScope::Cluster,
        scope_id: REDSHIFT_ID.to_owned(),
        owner_cluster_id: REDSHIFT_ID.to_owned(),
        region_id: REGION.to_owned(),
        samples: percent_samples(values),
    }
}

fn redshift_connections(values: &[u64]) -> Series {
    Series {
        source: "AWS/Redshift".to_owned(),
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
        account_id: "123456789012".to_owned(),
        region_id: REGION.to_owned(),
        window_start_ms: START,
        lookback_days: 30,
        cpu: redshift_cpu(&[0; 30]),
        connections: redshift_connections(&[0; 30]),
        protected: false,
        retention_locked: false,
    }
}

#[test]
fn table_exposes_stable_eligible_kind_signal_lookback_and_remediation() {
    assert_eq!(wother01::POLICIES.len(), 2);
    let Some(cache_policy) = wother01::POLICIES
        .iter()
        .find(|policy| policy.check == CheckId::IdleElastiCacheCluster)
    else {
        assert!(false, "cache policy missing");
        return;
    };
    let Some(redshift_policy) = wother01::POLICIES
        .iter()
        .find(|policy| policy.check == CheckId::IdleRedshiftCluster)
    else {
        assert!(false, "Redshift policy missing");
        return;
    };
    assert_eq!(cache_policy.check, CheckId::IdleElastiCacheCluster);
    assert_eq!(cache_policy.resource, ResourceKind::ElastiCacheCacheCluster);
    assert_eq!(
        cache_policy.eligible_engines,
        [CloudEngine::RedisOss, CloudEngine::Valkey]
    );
    assert_eq!(cache_policy.signal_count, 1);
    assert_eq!(cache_policy.lookback_days, 30);
    let Some(cache_signal) = cache_policy.signal(0) else {
        assert!(false, "cache signal missing");
        return;
    };
    assert!(cache_policy.signal(1).is_none());
    assert_eq!(cache_signal.identity, MetricIdentity::ProcessedCommands);
    assert_eq!(cache_signal.source, "AWS/ElastiCache");
    assert_eq!(cache_signal.unit, MetricUnit::Count);
    assert_eq!(cache_signal.threshold, MetricReading::Count(0));
    assert_eq!(cache_signal.statistic, MetricStatistic::Sum);
    assert_eq!(
        cache_policy.remediation,
        Remediation::OwnerReviewBeforeCacheResizeOrRetirement
    );

    assert_eq!(redshift_policy.check, CheckId::IdleRedshiftCluster);
    assert_eq!(redshift_policy.resource, ResourceKind::RedshiftCluster);
    assert_eq!(redshift_policy.engine_count, 0);
    assert_eq!(redshift_policy.lookback_days, 30);
    assert_eq!(redshift_policy.signal_count, 2);
    let Some(cpu_signal) = redshift_policy.signal(0) else {
        assert!(false, "Redshift CPU signal missing");
        return;
    };
    assert_eq!(cpu_signal.identity, MetricIdentity::CpuUtilization);
    assert_eq!(cpu_signal.source, "AWS/Redshift");
    assert_eq!(cpu_signal.unit, MetricUnit::Percent);
    assert_eq!(cpu_signal.threshold, MetricReading::PercentMilli(0));
    let Some(connections_signal) = redshift_policy.signal(1) else {
        assert!(false, "Redshift connections signal missing");
        return;
    };
    assert_eq!(
        connections_signal.identity,
        MetricIdentity::DatabaseConnections
    );
    assert_eq!(connections_signal.source, "AWS/Redshift");
    assert_eq!(connections_signal.unit, MetricUnit::Count);
    assert_eq!(connections_signal.threshold, MetricReading::Count(0));
    assert!(redshift_policy.signal(2).is_none());
    assert_eq!(
        redshift_policy.remediation,
        Remediation::OwnerReviewBeforeRedshiftSuspendOrResize
    );
}

#[test]
fn invalid_account_is_not_classified_as_known_zero() {
    let mut cache_input = cache(vec![node(CACHE_NODE_A, &zeros_count())]);
    cache_input.account_id = "not-an-account".to_owned();
    assert!(matches!(
        wother01::classify_cache(&cache_input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::InvalidIdentifier,
        }
    ));

    let mut redshift_input = redshift();
    redshift_input.account_id = "12345678901x".to_owned();
    assert!(matches!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::InvalidIdentifier,
        }
    ));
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
                resource_id: CACHE_ID.to_owned(),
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
fn idle_redshift_requires_both_cluster_level_series_and_yields_only_its_id() {
    let result = wother01::classify_redshift(&redshift());
    assert_eq!(
        result,
        Classification::Idle {
            finding: wother01::Finding {
                resource_id: REDSHIFT_ID.to_owned(),
                check: CheckId::IdleRedshiftCluster,
                evidence: Evidence::RedshiftCluster {
                    cpu_days: 30,
                    connection_days: 30,
                },
                unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
                remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
            }
        }
    );
}

#[test]
fn exact_zero_threshold_and_adjacent_active_values_are_distinguished() {
    let mut cache_active = zeros_count();
    cache_active[0] = 1;
    assert!(matches!(
        wother01::classify_cache(&cache(vec![
            node(CACHE_NODE_A, &cache_active),
            node(CACHE_NODE_B, &zeros_count()),
        ])),
        Classification::NoFinding {
            check: CheckId::IdleElastiCacheCluster
        }
    ));
    assert!(matches!(
        wother01::classify_cache(&cache(vec![
            node(CACHE_NODE_A, &zeros_count()),
            node(CACHE_NODE_B, &zeros_count()),
        ])),
        Classification::Idle { finding } if finding.check == CheckId::IdleElastiCacheCluster
    ));

    let mut cpu_above_zero = [0; 30];
    cpu_above_zero[0] = 1;
    let mut active_redshift = redshift();
    active_redshift.cpu = redshift_cpu(&cpu_above_zero);
    assert!(matches!(
        wother01::classify_redshift(&active_redshift),
        Classification::NoFinding {
            check: CheckId::IdleRedshiftCluster
        }
    ));
    assert!(matches!(
        wother01::classify_redshift(&redshift()),
        Classification::Idle { finding } if finding.check == CheckId::IdleRedshiftCluster
    ));

    let mut connections_active = zeros_count();
    connections_active[0] = 1;
    let mut next_active_redshift = redshift();
    next_active_redshift.connections = redshift_connections(&connections_active);
    assert!(matches!(
        wother01::classify_redshift(&next_active_redshift),
        Classification::NoFinding {
            check: CheckId::IdleRedshiftCluster
        }
    ));
}

#[test]
fn absent_or_wrong_namespace_signal_is_not_assessed() {
    let mut cache_input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    cache_input.nodes[0].processed_commands.source = "AWS/Other".to_owned();
    assert!(matches!(
        wother01::classify_cache(&cache_input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::WrongSource,
        }
    ));

    let mut redshift_input = redshift();
    redshift_input.cpu.samples.pop();
    assert!(matches!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::PartialWindow,
        }
    ));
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

    let mut mixed = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    mixed.expected_node_ids[1] = CACHE_NODE_A.to_owned();
    mixed.nodes[1].node_id = "bad id".to_owned();
    assert_eq!(
        wother01::classify_cache(&mixed),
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

    let mut next_input = redshift();
    next_input.cpu.scope = MetricScope::CacheNode;
    assert_eq!(
        wother01::classify_redshift(&next_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongScope,
        }
    );

    let mut pending_input = redshift();
    pending_input.connections.scope_id = "another-cluster".to_owned();
    assert_eq!(
        wother01::classify_redshift(&pending_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::ScopeIdentityMismatch,
        }
    );

    let mut metric_input = redshift();
    metric_input.connections.statistic = MetricStatistic::Sum;
    assert_eq!(
        wother01::classify_redshift(&metric_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::WrongStatistic,
        }
    );

    let mut incoming_sample = redshift();
    incoming_sample.connections.unit = MetricUnit::Percent;
    assert_eq!(
        wother01::classify_redshift(&incoming_sample),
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

    let mut input_copy = base.clone();
    input_copy.nodes[0].processed_commands.samples[5].timestamp_ms =
        input_copy.nodes[0].processed_commands.samples[4].timestamp_ms;
    assert_eq!(
        wother01::classify_cache(&input_copy),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::DuplicateSample,
        }
    );

    let mut input_clone = base.clone();
    input_clone.nodes[0].processed_commands.samples.swap(5, 6);
    assert_eq!(
        wother01::classify_cache(&input_clone),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::OutOfOrderSample,
        }
    );

    let mut base_input = base.clone();
    base_input.nodes[0].processed_commands.samples[0].timestamp_ms = START + 2 * 86_400_000;
    base_input.nodes[0].processed_commands.samples[1].timestamp_ms = START + 86_400_000;
    base_input.nodes[0].processed_commands.samples[2].timestamp_ms = START + 86_400_000;
    assert_eq!(
        wother01::classify_cache(&base_input),
        Classification::NotAssessed {
            check: CheckId::IdleElastiCacheCluster,
            reason: NotAssessedReason::OutOfOrderSample,
        }
    );

    let mut next_input = base;
    next_input.nodes[0].processed_commands.samples[5].reading =
        MetricReading::Count(wother01::MAX_COUNT + 1);
    assert_eq!(
        wother01::classify_cache(&next_input),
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
    redshift_input.protected = false;
    redshift_input.retention_locked = true;
    assert_eq!(
        wother01::classify_redshift(&redshift_input),
        Classification::NotEligible {
            check: CheckId::IdleRedshiftCluster,
            reason: IneligibleReason::RetentionLocked,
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
    redshift_input.cpu.samples.resize(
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
    input.cpu.samples.pop();
    assert_eq!(
        wother01::classify_redshift(&input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::PartialWindow,
        }
    );

    let mut next_input = redshift();
    next_input.cpu.owner_cluster_id = "another-cluster".to_owned();
    assert_eq!(
        wother01::classify_redshift(&next_input),
        Classification::NotAssessed {
            check: CheckId::IdleRedshiftCluster,
            reason: NotAssessedReason::ClusterIdentityMismatch,
        }
    );

    let mut next_input = redshift();
    next_input.cpu.region_id = "us-west-2".to_owned();
    assert_eq!(
        wother01::classify_redshift(&next_input),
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
    let Some(finding) = (match result {
        Classification::Idle { finding } => Some(finding),
        _ => None,
    }) else {
        assert!(false, "complete idle cache evidence should match");
        return;
    };
    assert_eq!(finding.check, CheckId::IdleElastiCacheCluster);
    assert_eq!(finding.resource_id, CACHE_ID);
    assert_eq!(
        finding.unpriced_reason,
        UnpricedReason::NoProvenBillableQuantity
    );
    assert_ne!(finding.check, CheckId::IdleRedshiftCluster);
}

#[path = "aiwother01/consumer.rs"]
mod consumer;

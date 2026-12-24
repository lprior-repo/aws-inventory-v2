#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother01.rs"]
mod wother01;

use vstd::prelude::*;
use wother01::*;

verus! {

pub open spec fn zeros() -> Seq<DailySample> {
    seq![
        DailySample { day: 0, value: 0 }, DailySample { day: 1, value: 0 },
        DailySample { day: 2, value: 0 }, DailySample { day: 3, value: 0 },
        DailySample { day: 4, value: 0 }, DailySample { day: 5, value: 0 },
        DailySample { day: 6, value: 0 }, DailySample { day: 7, value: 0 },
        DailySample { day: 8, value: 0 }, DailySample { day: 9, value: 0 },
        DailySample { day: 10, value: 0 }, DailySample { day: 11, value: 0 },
        DailySample { day: 12, value: 0 }, DailySample { day: 13, value: 0 },
        DailySample { day: 14, value: 0 }, DailySample { day: 15, value: 0 },
        DailySample { day: 16, value: 0 }, DailySample { day: 17, value: 0 },
        DailySample { day: 18, value: 0 }, DailySample { day: 19, value: 0 },
        DailySample { day: 20, value: 0 }, DailySample { day: 21, value: 0 },
        DailySample { day: 22, value: 0 }, DailySample { day: 23, value: 0 },
        DailySample { day: 24, value: 0 }, DailySample { day: 25, value: 0 },
        DailySample { day: 26, value: 0 }, DailySample { day: 27, value: 0 },
        DailySample { day: 28, value: 0 }, DailySample { day: 29, value: 0 },
    ]
}

pub open spec fn active(day: int) -> Seq<DailySample> {
    seq![
        DailySample { day: 0, value: if day == 0 { 1 } else { 0 } },
        DailySample { day: 1, value: if day == 1 { 1 } else { 0 } },
        DailySample { day: 2, value: if day == 2 { 1 } else { 0 } },
        DailySample { day: 3, value: if day == 3 { 1 } else { 0 } },
        DailySample { day: 4, value: if day == 4 { 1 } else { 0 } },
        DailySample { day: 5, value: if day == 5 { 1 } else { 0 } },
        DailySample { day: 6, value: if day == 6 { 1 } else { 0 } },
        DailySample { day: 7, value: if day == 7 { 1 } else { 0 } },
        DailySample { day: 8, value: if day == 8 { 1 } else { 0 } },
        DailySample { day: 9, value: if day == 9 { 1 } else { 0 } },
        DailySample { day: 10, value: if day == 10 { 1 } else { 0 } },
        DailySample { day: 11, value: if day == 11 { 1 } else { 0 } },
        DailySample { day: 12, value: if day == 12 { 1 } else { 0 } },
        DailySample { day: 13, value: if day == 13 { 1 } else { 0 } },
        DailySample { day: 14, value: if day == 14 { 1 } else { 0 } },
        DailySample { day: 15, value: if day == 15 { 1 } else { 0 } },
        DailySample { day: 16, value: if day == 16 { 1 } else { 0 } },
        DailySample { day: 17, value: if day == 17 { 1 } else { 0 } },
        DailySample { day: 18, value: if day == 18 { 1 } else { 0 } },
        DailySample { day: 19, value: if day == 19 { 1 } else { 0 } },
        DailySample { day: 20, value: if day == 20 { 1 } else { 0 } },
        DailySample { day: 21, value: if day == 21 { 1 } else { 0 } },
        DailySample { day: 22, value: if day == 22 { 1 } else { 0 } },
        DailySample { day: 23, value: if day == 23 { 1 } else { 0 } },
        DailySample { day: 24, value: if day == 24 { 1 } else { 0 } },
        DailySample { day: 25, value: if day == 25 { 1 } else { 0 } },
        DailySample { day: 26, value: if day == 26 { 1 } else { 0 } },
        DailySample { day: 27, value: if day == 27 { 1 } else { 0 } },
        DailySample { day: 28, value: if day == 28 { 1 } else { 0 } },
        DailySample { day: 29, value: if day == 29 { 1 } else { 0 } },
    ]
}

pub open spec fn cache_metric(node_id: int, cluster_id: int, region_id: int, values: Seq<DailySample>) -> Series {
    Series {
        identity: MetricIdentity::ProcessedCommands,
        scope: ScopeKind::CacheNode,
        scope_id: node_id,
        owner_id: cluster_id,
        region_id: region_id,
        samples: values,
    }
}

pub open spec fn cpu_metric(cluster_id: int, region_id: int, values: Seq<DailySample>) -> Series {
    Series {
        identity: MetricIdentity::CpuUtilization,
        scope: ScopeKind::Cluster,
        scope_id: cluster_id,
        owner_id: cluster_id,
        region_id: region_id,
        samples: values,
    }
}

pub open spec fn connection_metric(cluster_id: int, region_id: int, values: Seq<DailySample>) -> Series {
    Series {
        identity: MetricIdentity::DatabaseConnections,
        scope: ScopeKind::Cluster,
        scope_id: cluster_id,
        owner_id: cluster_id,
        region_id: region_id,
        samples: values,
    }
}

proof fn witness_cache_idle_isolated() {
    let nodes = seq![
        NodeEvidence { node_id: 11, series: cache_metric(11, 42, 1, zeros()) },
        NodeEvidence { node_id: 12, series: cache_metric(12, 42, 1, zeros()) },
    ];
    let result = classify_cache(30, 42, 1, seq![11, 12], nodes, false, false);
    assert(result == Classification::Idle { check: CheckId::IdleElastiCacheCluster });
    assert(classification_isolated(result, CheckId::IdleElastiCacheCluster));
}

proof fn witness_redshift_idle_isolated() {
    let result = classify_redshift(
        30,
        77,
        1,
        cpu_metric(77, 1, zeros()),
        connection_metric(77, 1, zeros()),
        false,
        false,
    );
    assert(result == Classification::Idle { check: CheckId::IdleRedshiftCluster });
    assert(classification_isolated(result, CheckId::IdleRedshiftCluster));
}

proof fn witness_partial_nodes_never_match() {
    let nodes = seq![NodeEvidence {
        node_id: 11,
        series: cache_metric(11, 42, 1, zeros()),
    }];
    let result = classify_cache(30, 42, 1, seq![11, 12], nodes, false, false);
    assert(result == Classification::NotAssessed {
        check: CheckId::IdleElastiCacheCluster,
        reason: NotAssessedReason::PartialCoverage,
    });
}

proof fn witness_any_active_sample_blocks_idle() {
    let nodes = seq![
        NodeEvidence { node_id: 11, series: cache_metric(11, 42, 1, active(4)) },
        NodeEvidence { node_id: 12, series: cache_metric(12, 42, 1, zeros()) },
    ];
    let cache_result = classify_cache(30, 42, 1, seq![11, 12], nodes, false, false);
    assert(cache_result == Classification::NoFinding {
        check: CheckId::IdleElastiCacheCluster,
    });

    let redshift_result = classify_redshift(
        30,
        77,
        1,
        cpu_metric(77, 1, active(8)),
        connection_metric(77, 1, zeros()),
        false,
        false,
    );
    assert(redshift_result == Classification::NoFinding {
        check: CheckId::IdleRedshiftCluster,
    });
}

proof fn witness_protection_blocks_guidance() {
    let nodes = seq![
        NodeEvidence { node_id: 11, series: cache_metric(11, 42, 1, zeros()) },
        NodeEvidence { node_id: 12, series: cache_metric(12, 42, 1, zeros()) },
    ];
    let result = classify_cache(30, 42, 1, seq![11, 12], nodes, true, false);
    assert(result == Classification::NotEligible {
        check: CheckId::IdleElastiCacheCluster,
        reason: IneligibleReason::Protected,
    });
}

fn main() {}
}

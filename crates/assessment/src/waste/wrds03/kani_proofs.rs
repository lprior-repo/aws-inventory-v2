//! Kani harnesses for RDS proxy and Aurora classification.

use super::{
    CheckId, Classification, ComponentCost, EligibleKind, NotAssessedReason, RdsEvidence, classify,
};

fn aurora(connections: Option<i128>, queries: Option<i128>) -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        proxy_p95_connections: None,
        connection_count: connections,
        query_count_per_day: queries,
        cluster_running: Some(true),
        standby_present: Some(false),
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn active_aurora_cluster_is_not_idle() {
    let result = classify(
        CheckId::IdleAuroraCluster,
        aurora(Some(1), Some(0)),
        ComponentCost::unbound(Some(10_000)),
    );
    assert_eq!(result, Classification::BelowThreshold { delta: 0 });
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_aurora_connection_evidence_fails_closed() {
    let result = classify(
        CheckId::IdleAuroraCluster,
        aurora(None, Some(0)),
        ComponentCost::unbound(Some(10_000)),
    );
    assert_eq!(
        result,
        Classification::NotAssessed(NotAssessedReason::MissingConnectionCount)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn protected_resource_is_not_priced() {
    let evidence = RdsEvidence {
        deletion_protection: Some(true),
        ..aurora(Some(0), Some(0))
    };
    let result = classify(
        CheckId::IdleAuroraCluster,
        evidence,
        ComponentCost::unbound(Some(10_000)),
    );
    assert_eq!(
        result,
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
}

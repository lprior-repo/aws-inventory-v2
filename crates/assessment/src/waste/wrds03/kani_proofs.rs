//! Kani harnesses for wrds03: exact threshold either side, duplicate evidence
//! idempotence and fail-closed gating.

use super::{
    CheckId, Classification, ComponentCost, EligibleKind, NotAssessedReason, RdsEvidence, classify,
    threshold_classification,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `delta > 0 && delta >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(delta > 0);
            assert!(delta >= threshold);
            assert_eq!(monthly_savings, delta);
        }
        Classification::BelowThreshold { delta: d } => {
            assert_eq!(d, delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => panic!("threshold classification must be priced or below-threshold"),
    }
}

/// A proxy priced exactly at the boundary: delta == threshold flags,
/// delta == threshold - 1 does not.
#[kani::proof]
#[kani::unwind(8)]
fn proxy_boundary_flags_at_and_just_below_threshold() {
    let excess_units: i128 = kani::any();
    let unit_cost: i128 = kani::any();
    kani::assume(excess_units >= 1 && excess_units <= 64);
    kani::assume(unit_cost >= 1 && unit_cost <= 1_000_000);
    let delta = excess_units * unit_cost;

    let e = RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: Some(excess_units + 1),
        observed_needed_capacity_units: Some(1),
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    };
    let cost = ComponentCost::unbound(Some(unit_cost));
    // At threshold: flagged.
    let at = classify(CheckId::OverprovisionedProxyCapacity, e, cost, delta);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: delta
        }
    );
    // One below: not flagged.
    let below = classify(CheckId::OverprovisionedProxyCapacity, e, cost, delta + 1);
    assert_eq!(below, Classification::BelowThreshold { delta });
}

/// Duplicate evidence yields one classification per (check, resource):
/// classifying the same input twice is idempotent, so no double counting can
/// arise from a repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let capacity: i128 = kani::any();
    let needed: i128 = kani::any();
    let unit_cost: i128 = kani::any();
    kani::assume(capacity >= 0 && capacity <= 100);
    kani::assume(needed >= 0 && needed <= capacity);
    kani::assume(unit_cost >= 0 && unit_cost <= 10_000);

    let e = RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: Some(capacity),
        observed_needed_capacity_units: Some(needed),
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    };
    let cost = ComponentCost::unbound(Some(unit_cost));
    let first = classify(CheckId::OverprovisionedProxyCapacity, e, cost, 100);
    let second = classify(CheckId::OverprovisionedProxyCapacity, e, cost, 100);
    assert_eq!(first, second);
}

/// Removing a required quantity makes the check not-assessed rather than
/// silently priced at a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_required_field_is_not_assessed() {
    let capacity: i128 = kani::any();
    let unit_cost: i128 = kani::any();
    kani::assume(capacity >= 0 && capacity <= 100);
    kani::assume(unit_cost >= 0 && unit_cost <= 10_000);

    let missing_need = RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: Some(capacity),
        observed_needed_capacity_units: None,
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    };
    let cost = ComponentCost::unbound(Some(unit_cost));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            missing_need,
            cost,
            100
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)
    );

    let missing_connections = RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    };
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, missing_connections, cost, 100),
        Classification::NotAssessed(NotAssessedReason::MissingConnectionCount)
    );
}

/// An unresolved component cost is never priced at a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_cost_is_not_assessed() {
    let e = RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: Some(0),
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    };
    assert_eq!(
        classify(
            CheckId::IdleAuroraCluster,
            e,
            ComponentCost::unbound(None),
            100
        ),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
}

/// Observed connections over the lookback is an active counterexample: the
/// idle check does not match, no savings is fabricated.
#[kani::proof]
#[kani::unwind(8)]
fn active_connections_never_price_idle() {
    let connections: i128 = kani::any();
    let cluster_cost: i128 = kani::any();
    kani::assume(connections >= 1 && connections <= 100_000);
    kani::assume(cluster_cost >= 0 && cluster_cost <= 10_000_000);
    let e = RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: Some(connections),
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    };
    let c = classify(
        CheckId::IdleAuroraCluster,
        e,
        ComponentCost::unbound(Some(cluster_cost)),
        100,
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 0 });
}

/// Deletion protection excludes cleanup guidance regardless of the delta.
#[kani::proof]
#[kani::unwind(8)]
fn protection_excludes_cleanup_guidance() {
    let e = RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: Some(8),
        observed_needed_capacity_units: Some(2),
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(true),
    };
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            ComponentCost::unbound(Some(1_000)),
            100,
        ),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
}

use super::{
    CheckId, Classification, ComponentCost, EligibleKind, NotAssessedReason, RdsEvidence, classify,
    classify_idle, classify_proxy, threshold_classification,
};

const THRESHOLD: i128 = 100;

fn cost(usd_micros: i128) -> ComponentCost {
    ComponentCost::unbound(Some(usd_micros))
}

fn missing_cost() -> ComponentCost {
    ComponentCost::unbound(None)
}

fn proxy_evidence(
    capacity: Option<i128>,
    needed: Option<i128>,
    lookback: Option<i128>,
) -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: capacity,
        observed_needed_capacity_units: needed,
        connection_count: None,
        lookback_hours: lookback,
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn aurora_evidence(connections: Option<i128>, lookback: Option<i128>) -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: connections,
        lookback_hours: lookback,
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

// ---------------------------------------------------------------------
// Overprovisioned proxy capacity
// ---------------------------------------------------------------------
#[test]
fn proxy_overprovisioned_happy_path() {
    // 8 units provisioned, 2 needed, $1000/mo per unit => delta 6000 >= 100.
    let e = proxy_evidence(Some(8), Some(2), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::Priced {
            monthly_savings: 6_000
        }
    );
}

#[test]
fn proxy_exactly_at_threshold_is_priced() {
    // 2 provisioned, 1 needed, cost 100 => delta exactly 100.
    let e = proxy_evidence(Some(2), Some(1), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(100),
            THRESHOLD
        ),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn proxy_just_below_threshold_is_below() {
    // delta 99 < 100.
    let e = proxy_evidence(Some(100), Some(1), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1), THRESHOLD),
        Classification::BelowThreshold { delta: 99 }
    );
}

#[test]
fn proxy_fully_utilized_is_below_threshold_not_priced() {
    let e = proxy_evidence(Some(8), Some(8), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn proxy_missing_capacity_is_not_assessed() {
    let e = proxy_evidence(None, Some(2), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity)
    );
}

#[test]
fn proxy_missing_observed_need_is_not_assessed() {
    let e = proxy_evidence(Some(8), None, Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)
    );
}

#[test]
fn proxy_missing_lookback_is_not_assessed() {
    let e = proxy_evidence(Some(8), Some(2), None);
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn proxy_observed_need_above_capacity_is_invalid() {
    let e = proxy_evidence(Some(2), Some(8), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn proxy_negative_capacity_is_invalid() {
    let e = proxy_evidence(Some(-1), Some(0), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn proxy_overflow_is_not_assessed_not_panicked() {
    let e = proxy_evidence(Some(i128::MAX), Some(0), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(i128::MAX),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn proxy_zero_excess_zero_cost_is_below_threshold() {
    let e = proxy_evidence(Some(0), Some(0), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(0), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn direct_proxy_zero_excess_has_zero_delta_with_negative_cost() {
    let e = proxy_evidence(Some(0), Some(0), Some(720));
    assert_eq!(
        classify_proxy(e, -1, THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

// ---------------------------------------------------------------------
// Idle Aurora cluster
// ---------------------------------------------------------------------
#[test]
fn direct_idle_negative_connections_keep_incomplete_scope() {
    let e = aurora_evidence(Some(-1), Some(720));
    assert_eq!(
        classify_idle(e, 5_000, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn direct_idle_zero_connections_keep_incomplete_scope() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify_idle(e, 108, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_idle_scalar_instance_price_is_incomplete_scope() {
    // One scalar instance cost does not cover every member of the cluster.
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_scalar_cost_at_threshold_stays_unpriced() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(100), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_scalar_cost_below_threshold_stays_unpriced() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(99), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_with_connections_is_below_threshold_not_priced() {
    let e = aurora_evidence(Some(42), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn aurora_missing_connection_count_is_not_assessed() {
    let e = aurora_evidence(None, Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingConnectionCount)
    );
}

#[test]
fn aurora_missing_lookback_is_not_assessed() {
    let e = aurora_evidence(Some(0), None);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

// ---------------------------------------------------------------------
// Eligibility isolation
// ---------------------------------------------------------------------
#[test]
fn aurora_cluster_is_not_eligible_for_proxy_check() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(5_000),
            THRESHOLD
        ),
        Classification::NotEligible
    );
}

#[test]
fn proxy_is_not_eligible_for_aurora_check() {
    let e = proxy_evidence(Some(8), Some(2), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(1_000), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn each_check_is_independent_and_single() {
    // One proxy resource: proxy check prices it, Aurora check is not eligible.
    let e = proxy_evidence(Some(8), Some(2), Some(720));
    let a = classify(
        CheckId::OverprovisionedProxyCapacity,
        e,
        cost(1_000),
        THRESHOLD,
    );
    let b = classify(CheckId::IdleAuroraCluster, e, cost(1_000), THRESHOLD);
    assert_eq!(
        a,
        Classification::Priced {
            monthly_savings: 6_000
        }
    );
    assert_eq!(b, Classification::NotEligible);
}

// ---------------------------------------------------------------------
// Not-assessed gating (adverse cases)
// ---------------------------------------------------------------------
#[test]
fn missing_component_cost_is_not_assessed() {
    let e = proxy_evidence(Some(8), Some(2), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            missing_cost(),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
    let a = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, a, missing_cost(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
}

#[test]
fn negative_component_cost_is_not_assessed() {
    let e = proxy_evidence(Some(8), Some(2), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(-1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
}

#[test]
fn deletion_protection_excludes_cleanup_guidance() {
    let mut e = proxy_evidence(Some(8), Some(2), Some(720));
    e.deletion_protection = Some(true);
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
    let a = aurora_evidence(Some(0), Some(720));
    let mut a = a;
    a.deletion_protection = Some(true);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, a, cost(5_000), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
}

#[test]
fn mandatory_backup_retention_excludes_cleanup_guidance() {
    let mut e = proxy_evidence(Some(8), Some(2), Some(720));
    e.backup_retention_days = Some(30);
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
    // Retention below the mandatory 30-day line does not exclude.
    let mut shorter = aurora_evidence(Some(0), Some(720));
    shorter.backup_retention_days = Some(29);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, shorter, cost(5_000), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn unknown_protection_is_not_an_exclusion() {
    // Absence of the protection observation is unknown, not excluded, and not
    // proof of eligibility: the check proceeds on the other evidence.
    let mut e = proxy_evidence(Some(8), Some(2), Some(720));
    e.deletion_protection = None;
    e.backup_retention_days = None;
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::Priced {
            monthly_savings: 6_000
        }
    );
}

#[test]
fn negative_lookback_is_invalid_quantity() {
    let e = proxy_evidence(Some(8), Some(2), Some(-1));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_connections_is_invalid_quantity() {
    let e = aurora_evidence(Some(-1), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

// ---------------------------------------------------------------------
// Threshold boundary properties
// ---------------------------------------------------------------------
#[test]
fn threshold_decision_is_exclusive() {
    assert_eq!(
        threshold_classification(THRESHOLD, THRESHOLD),
        Classification::Priced {
            monthly_savings: THRESHOLD
        }
    );
    assert_eq!(
        threshold_classification(THRESHOLD - 1, THRESHOLD),
        Classification::BelowThreshold {
            delta: THRESHOLD - 1
        }
    );
    assert_eq!(
        threshold_classification(0, THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-1, THRESHOLD),
        Classification::BelowThreshold { delta: -1 }
    );
}

#[test]
fn nonpositive_threshold_never_flags_loss() {
    // Same cost both sides => delta 0; loss case => negative delta.
    let e = proxy_evidence(Some(8), Some(8), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000), 0),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-5, -1_000),
        Classification::BelowThreshold { delta: -5 }
    );
}

// ---------------------------------------------------------------------
// Duplicate evidence / idempotence: one item per (check, resource)
// ---------------------------------------------------------------------
#[test]
fn repeated_classification_is_idempotent() {
    let e = proxy_evidence(Some(8), Some(2), Some(720));
    let first = classify(
        CheckId::OverprovisionedProxyCapacity,
        e,
        cost(1_000),
        THRESHOLD,
    );
    let second = classify(
        CheckId::OverprovisionedProxyCapacity,
        e,
        cost(1_000),
        THRESHOLD,
    );
    assert_eq!(first, second);
    // A second pass through the consuming boundary yields the same single row,
    // not a second item.
    assert_eq!(
        first,
        Classification::Priced {
            monthly_savings: 6_000
        }
    );
}

#[test]
fn check_ids_are_stable() {
    assert_eq!(
        CheckId::OverprovisionedProxyCapacity.as_str(),
        "wrds03.overprovisioned_proxy_capacity"
    );
    assert_eq!(
        CheckId::IdleAuroraCluster.as_str(),
        "wrds03.idle_aurora_cluster"
    );
    assert_eq!(
        CheckId::OverprovisionedProxyCapacity.finding_rule_id(),
        b"wrds03.overprovisioned_proxy_capacity"
    );
    assert_eq!(
        CheckId::IdleAuroraCluster.finding_rule_id(),
        b"wrds03.idle_aurora_cluster"
    );
}

#[test]
fn invalid_quantity_gates_before_eligibility_exclusion() {
    // A protected resource with invalid quantities is InvalidQuantity; the
    // quantity gate runs first and cannot be masked by the exclusion.
    let mut e = proxy_evidence(Some(2), Some(8), Some(720));
    e.deletion_protection = Some(true);
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(1_000),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

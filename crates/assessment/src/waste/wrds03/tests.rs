use super::{
    CheckId, Classification, ComponentCost, EligibleKind, NotAssessedReason, RdsEvidence, classify,
    threshold_classification,
};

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
        proxy_p95_connections: Some(25),
        connection_count: None,
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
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
        proxy_p95_connections: None,
        connection_count: connections,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        lookback_hours: lookback,
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

#[test]
fn proxy_rule_contract_boundaries() {
    for (capacity, p95, needed, expected) in [
        (
            100,
            25,
            94,
            Classification::Priced {
                monthly_savings: 6_000,
            },
        ),
        (
            40,
            10,
            30,
            Classification::Priced {
                monthly_savings: 10_000,
            },
        ),
        (40, 11, 30, Classification::BelowThreshold { delta: 0 }),
        (
            99,
            24,
            94,
            Classification::Priced {
                monthly_savings: 5_000,
            },
        ),
        (99, 25, 94, Classification::BelowThreshold { delta: 0 }),
        (
            101,
            25,
            94,
            Classification::Priced {
                monthly_savings: 7_000,
            },
        ),
        (101, 26, 94, Classification::BelowThreshold { delta: 0 }),
        (
            5000,
            1250,
            4000,
            Classification::Priced {
                monthly_savings: 1_000_000,
            },
        ),
        (
            5000,
            1251,
            4000,
            Classification::BelowThreshold { delta: 0 },
        ),
        (100, 26, 94, Classification::BelowThreshold { delta: 0 }),
        (100, 0, 100, Classification::BelowThreshold { delta: 0 }),
        (0, 0, 0, Classification::BelowThreshold { delta: 0 }),
        (0, 1, 0, Classification::BelowThreshold { delta: 0 }),
    ] {
        let mut evidence = proxy_evidence(Some(capacity), Some(needed), Some(720));
        evidence.proxy_p95_connections = Some(p95);
        assert_eq!(
            classify(CheckId::OverprovisionedProxyCapacity, evidence, cost(1_000)),
            expected
        );
    }
    let mut missing_p95 = proxy_evidence(Some(100), Some(94), Some(720));
    missing_p95.proxy_p95_connections = None;
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            missing_p95,
            cost(1_000)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProxyP95Connections)
    );
}

#[test]
fn proxy_overprovisioned_happy_path() {
    let e = proxy_evidence(Some(100), Some(94), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000)),
        Classification::Priced {
            monthly_savings: 6_000
        }
    );
}

#[test]
fn proxy_ratio_overflow_is_not_low() {
    let mut e = proxy_evidence(Some(100), Some(94), Some(720));
    e.proxy_p95_connections = Some(i128::MAX / 2);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000)),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn proxy_missing_p95_is_not_assessed() {
    let mut e = proxy_evidence(Some(100), Some(25), Some(720));
    e.proxy_p95_connections = None;
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000)),
        Classification::NotAssessed(NotAssessedReason::MissingProxyP95Connections)
    );
}

#[test]
fn proxy_negative_p95_is_invalid_quantity() {
    let mut e = proxy_evidence(Some(100), Some(25), Some(720));
    e.proxy_p95_connections = Some(-1);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000)),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn aurora_negative_query_count_is_invalid_quantity() {
    let mut e = aurora_evidence(Some(0), Some(720));
    e.query_count_per_day = Some(-1);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn proxy_p95_above_contract_boundary_is_not_priced() {
    let mut e = proxy_evidence(Some(100), Some(25), Some(720));
    e.proxy_p95_connections = Some(26);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000)),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn proxy_positive_savings_is_priced() {
    let e = proxy_evidence(Some(100), Some(99), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(100),),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn proxy_small_positive_savings_is_priced() {
    let e = proxy_evidence(Some(100), Some(99), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1)),
        Classification::Priced { monthly_savings: 1 }
    );
}

#[test]
fn proxy_fully_utilized_is_below_threshold_not_priced() {
    let e = proxy_evidence(Some(100), Some(100), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn proxy_missing_capacity_is_not_assessed() {
    let e = proxy_evidence(None, Some(2), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity)
    );
}

#[test]
fn proxy_missing_observed_need_is_not_assessed() {
    let e = proxy_evidence(Some(100), None, Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)
    );
}

#[test]
fn proxy_missing_lookback_is_not_assessed() {
    let e = proxy_evidence(Some(100), Some(2), None);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn proxy_observed_need_above_capacity_is_invalid() {
    let e = proxy_evidence(Some(100), Some(101), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn proxy_negative_capacity_is_invalid() {
    let e = proxy_evidence(Some(-1), Some(0), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn proxy_overflow_is_not_assessed_not_panicked() {
    let e = proxy_evidence(Some(100), Some(0), Some(720));
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            e,
            cost(i128::MAX / 10_000),
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn a_cost_too_large_to_scale_is_unpriced_in_both_units() {
    for usd_micros in [i128::MAX, i128::MIN, i128::MAX / 10_000 + 1] {
        assert_eq!(cost(usd_micros), ComponentCost::unpriced());
    }
    let largest = cost(i128::MAX / 10_000);
    assert_eq!(largest.usd_micros_per_month, Some(i128::MAX / 10_000));
    assert_eq!(
        largest.scaled_units_per_month,
        Some(i128::MAX / 10_000 * 10_000)
    );
}

#[test]
fn proxy_zero_excess_zero_cost_is_below_threshold() {
    let e = proxy_evidence(Some(100), Some(100), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(0)),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn negative_component_cost_is_not_assessed_for_zero_excess() {
    let e = proxy_evidence(Some(100), Some(100), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(-1)),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
}

#[test]
fn negative_connections_is_invalid_quantity() {
    let e = aurora_evidence(Some(-1), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn aurora_requires_complete_idle_telemetry() {
    let mut e = aurora_evidence(Some(0), Some(720));
    e.query_count_per_day = None;
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::MissingQueryCount)
    );
    let mut next_e = aurora_evidence(Some(0), Some(720));
    next_e.cluster_running = None;
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, next_e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::MissingClusterState)
    );
    let mut pending_evidence = aurora_evidence(Some(0), Some(720));
    pending_evidence.standby_present = None;
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, pending_evidence, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::MissingStandbyEvidence)
    );
    let mut evidence_entry = aurora_evidence(Some(0), Some(720));
    evidence_entry.query_count_per_day = Some(1);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, evidence_entry, cost(5_000)),
        Classification::BelowThreshold { delta: 0 }
    );
}
#[test]
fn aurora_idle_scalar_instance_price_is_incomplete_scope() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_scalar_cost_at_threshold_stays_unpriced() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(100)),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_scalar_cost_below_threshold_stays_unpriced() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(99)),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn aurora_with_connections_is_below_threshold_not_priced() {
    let e = aurora_evidence(Some(42), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn aurora_missing_connection_count_is_not_assessed() {
    let e = aurora_evidence(None, Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::MissingConnectionCount)
    );
}

#[test]
fn aurora_missing_lookback_is_not_assessed() {
    let e = aurora_evidence(Some(0), None);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn aurora_cluster_is_not_eligible_for_proxy_check() {
    let e = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(5_000),),
        Classification::NotEligible
    );
}

#[test]
fn proxy_is_not_eligible_for_aurora_check() {
    let e = proxy_evidence(Some(100), Some(94), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, e, cost(1_000)),
        Classification::NotEligible
    );
}

#[test]
fn each_check_is_independent_and_single() {
    let e = proxy_evidence(Some(100), Some(94), Some(720));
    let a = classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000));
    let b = classify(CheckId::IdleAuroraCluster, e, cost(1_000));
    assert_eq!(
        a,
        Classification::Priced {
            monthly_savings: 6_000
        }
    );
    assert_eq!(b, Classification::NotEligible);
}

#[test]
fn missing_component_cost_is_not_assessed() {
    let e = proxy_evidence(Some(100), Some(94), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, missing_cost(),),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
    let a = aurora_evidence(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, a, missing_cost()),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
}

#[test]
fn negative_component_cost_is_not_assessed() {
    let e = proxy_evidence(Some(100), Some(94), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(-1_000),),
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    );
}

#[test]
fn deletion_protection_excludes_cleanup_guidance() {
    let mut e = proxy_evidence(Some(100), Some(94), Some(720));
    e.deletion_protection = Some(true);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
    let a = aurora_evidence(Some(0), Some(720));
    let mut inner_a = a;
    inner_a.deletion_protection = Some(true);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, inner_a, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
}

#[test]
fn mandatory_backup_retention_excludes_cleanup_guidance() {
    let mut e = proxy_evidence(Some(100), Some(94), Some(720));
    e.backup_retention_days = Some(30);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
    let mut shorter = aurora_evidence(Some(0), Some(720));
    shorter.backup_retention_days = Some(29);
    assert_eq!(
        classify(CheckId::IdleAuroraCluster, shorter, cost(5_000)),
        Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
    );
}

#[test]
fn unknown_protection_or_retention_blocks_cleanup_guidance() {
    let complete = proxy_evidence(Some(100), Some(94), Some(720));
    let mut missing_protection = complete;
    missing_protection.deletion_protection = None;
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            missing_protection,
            cost(1_000),
        ),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
    let mut missing_retention = complete;
    missing_retention.backup_retention_days = None;
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            missing_retention,
            cost(1_000),
        ),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
    let mut missing_both = complete;
    missing_both.deletion_protection = None;
    missing_both.backup_retention_days = None;
    assert_eq!(
        classify(
            CheckId::OverprovisionedProxyCapacity,
            missing_both,
            cost(1_000),
        ),
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    );
}

#[test]
fn negative_lookback_is_invalid_quantity() {
    let e = proxy_evidence(Some(100), Some(94), Some(-1));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn positive_savings_classification() {
    assert_eq!(
        threshold_classification(100),
        Classification::Priced {
            monthly_savings: 100
        }
    );
    assert_eq!(
        threshold_classification(99),
        Classification::Priced {
            monthly_savings: 99
        }
    );
    assert_eq!(
        threshold_classification(0),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-1),
        Classification::BelowThreshold { delta: -1 }
    );
}

#[test]
fn nonpositive_savings_is_not_priced() {
    let e = proxy_evidence(Some(100), Some(100), Some(720));
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000)),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-5),
        Classification::BelowThreshold { delta: -5 }
    );
}

#[test]
fn repeated_classification_is_idempotent() {
    let e = proxy_evidence(Some(100), Some(94), Some(720));
    let first = classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000));
    let second = classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000));
    assert_eq!(first, second);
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
        "rds.overprovisioned_proxy_capacity"
    );
    assert_eq!(
        CheckId::IdleAuroraCluster.as_str(),
        "rds.idle_aurora_cluster"
    );
    assert_eq!(
        CheckId::OverprovisionedProxyCapacity.finding_rule_id(),
        b"rds.overprovisioned_proxy_capacity"
    );
    assert_eq!(
        CheckId::IdleAuroraCluster.finding_rule_id(),
        b"rds.idle_aurora_cluster"
    );
}

#[test]
fn invalid_quantity_gates_before_eligibility_exclusion() {
    let mut e = proxy_evidence(Some(100), Some(101), Some(720));
    e.deletion_protection = Some(true);
    assert_eq!(
        classify(CheckId::OverprovisionedProxyCapacity, e, cost(1_000),),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

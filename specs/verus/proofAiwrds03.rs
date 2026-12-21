#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds03.rs"]
mod wrds03;

use vstd::prelude::*;
use wrds03::*;

verus! {

pub open spec fn some_units(units: i128) -> Option<i128> {
    Some(units)
}

/// The production threshold decision is exact on both sides of the boundary.
proof fn threshold_boundary_exact(delta: i128, threshold: i128)
    ensures
        match wrds03::threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == delta && delta > 0 && delta >= threshold
            },
            Classification::BelowThreshold { delta: d } => {
                d == delta && (delta <= 0 || delta < threshold)
            },
            _ => false,
        },
{
    assert(wrds03::either_side_spec(delta, threshold));
}

/// Deployed proxy example: 8 units provisioned, 2 observed needed over a 720h
/// lookback, $1000/mo per unit => delta 6000 >= 100 threshold => Priced(6000),
/// the overprovisioned-proxy ID only.
proof fn witness_proxy_priced()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            100,
        ) == (Classification::Priced { monthly_savings: 6_000 }),
{
    let e = witness_proxy_evidence();
    let result = wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
        100,
    );
    assert(wrds03::quantities_valid(e));
    assert(wrds03::classify_proxy_spec(e, 1_000, 100) == (Classification::Priced {
        monthly_savings: 6_000,
    }));
    assert(wrds03::proxy_delta_spec(8, 2, 1_000) == 6_000);
    assert(wrds03::threshold_classification_spec(6_000, 100) == (Classification::Priced {
        monthly_savings: 6_000,
    }));
    assert(result == (Classification::Priced { monthly_savings: 6_000 }));
}

proof fn witness_tampered_measurement_never_prices()
    ensures
        wrds03::classify_bound_spec(
            CheckId::OverprovisionedProxyCapacity,
            RdsEvidence {
                proxy_capacity_units: some_units(40),
                observed_needed_capacity_units: some_units(0),
                ..witness_proxy_evidence()
            },
            witness_resolved_cost(1_000),
            100,
            false,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
{
    assert(wrds03::classify_bound_spec(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            proxy_capacity_units: some_units(40),
            observed_needed_capacity_units: some_units(0),
            ..witness_proxy_evidence()
        },
        witness_resolved_cost(1_000),
        100,
        false,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding));
}

proof fn witness_unbound_observation_never_prices()
    ensures
        wrds03::classify_bound_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            100,
            false,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
{
    assert(wrds03::classify_bound_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
        false,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding));
}

proof fn witness_bound_observation_classifies_proxy()
    ensures
        wrds03::classify_bound_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            100,
            true,
        ) == (Classification::Priced { monthly_savings: 6_000 }),
{
    assert(wrds03::classify_bound_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
        true,
    ) == wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
    ));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
    ) == (Classification::Priced { monthly_savings: 6_000 }));
}

pub open spec fn witness_proxy_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: some_units(8),
        observed_needed_capacity_units: some_units(2),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

/// A zero-connection Aurora cluster with a scalar instance cost is unpriced:
/// complete member-by-member cluster pricing scope is required.
proof fn witness_aurora_incomplete_cluster_pricing_scope()
    ensures
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_aurora_evidence(),
            witness_resolved_cost(5_000),
            100,
        ) == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope),
{
    let e = witness_aurora_evidence();
    let result = wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        e,
        witness_resolved_cost(5_000),
        100,
    );
    assert(wrds03::quantities_valid(e));
    assert(wrds03::classify_idle_spec(e, 5_000, 100) == Classification::NotAssessed(
        NotAssessedReason::IncompleteClusterPricingScope,
    ));
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope));
}

pub open spec fn witness_aurora_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: some_units(0),
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

pub open spec fn witness_resolved_cost(usd_micros: i128) -> ComponentCost {
    ComponentCost::unbound(Some(usd_micros))
}

/// Removing a required field (observed need) makes the proxy check NotAssessed
/// with MissingObservedNeed — no savings claimed.
proof fn witness_missing_need_not_assessed()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence_without_need(),
            witness_resolved_cost(1_000),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)),
{
    let e = witness_proxy_evidence_without_need();
    let result = wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
        100,
    );
    assert(wrds03::quantities_valid(e));
    assert(!wrds03::excluded_by_protection(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)));
}

pub open spec fn witness_proxy_evidence_without_need() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: some_units(8),
        observed_needed_capacity_units: None,
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

/// Removing the observation interval (lookback) makes the idle check
/// NotAssessed with MissingLookbackHours — no savings claimed.
proof fn witness_missing_lookback_not_assessed()
    ensures
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_aurora_evidence_without_lookback(),
            witness_resolved_cost(5_000),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)),
{
    let e = witness_aurora_evidence_without_lookback();
    let result = wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        e,
        witness_resolved_cost(5_000),
        100,
    );
    assert(wrds03::quantities_valid(e));
    assert(!wrds03::excluded_by_protection(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)));
}

pub open spec fn witness_aurora_evidence_without_lookback() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: some_units(0),
        lookback_hours: None,
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

/// An absent component cost remains MissingComponentCost for both checks;
/// scalar Aurora costs with a present amount are separately rejected for scope.
proof fn witness_missing_cost_not_assessed()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            ComponentCost::unbound(None),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)),
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_aurora_evidence(),
            ComponentCost::unbound(None),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)),
{
    let p = witness_proxy_evidence();
    assert(wrds03::quantities_valid(p));
    assert(!wrds03::excluded_by_protection(p));
    assert(wrds03::resolved_cost(ComponentCost::unbound(None)).is_none());
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        p,
        ComponentCost::unbound(None),
        100,
    ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)));
    let a = witness_aurora_evidence();
    assert(wrds03::quantities_valid(a));
    assert(!wrds03::excluded_by_protection(a));
    assert(wrds03::classify_spec(CheckId::IdleAuroraCluster, a, ComponentCost::unbound(None), 100)
        == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)));
}

/// Active counterexample: observed connections over the lookback => the idle
/// check is BelowThreshold with delta 0, no savings fabricated.
proof fn witness_active_aurora_no_match()
    ensures
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_active_aurora_evidence(),
            witness_resolved_cost(5_000),
            100,
        ) == (Classification::BelowThreshold { delta: 0 }),
{
    let e = witness_active_aurora_evidence();
    let result = wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        e,
        witness_resolved_cost(5_000),
        100,
    );
    assert(wrds03::quantities_valid(e));
    assert(!wrds03::excluded_by_protection(e));
    assert(result == (Classification::BelowThreshold { delta: 0 }));
}

pub open spec fn witness_active_aurora_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: some_units(42),
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

/// Active counterexample for the proxy ID: an Aurora cluster run through the
/// proxy check is NotEligible, so no savings is fabricated for the wrong kind.
proof fn witness_wrong_kind_not_eligible()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_aurora_evidence(),
            witness_resolved_cost(5_000),
            100,
        ) == Classification::NotEligible,
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            100,
        ) == Classification::NotEligible,
{
    assert(witness_aurora_evidence().kind != EligibleKind::RdsProxy);
    assert(witness_proxy_evidence().kind != EligibleKind::AuroraCluster);
}

/// Protection excludes cleanup guidance even on a fully-evidenced, priced case.
proof fn witness_protection_excluded()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_protected_proxy_evidence(),
            witness_resolved_cost(1_000),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::ExcludedProtected)),
{
    let e = witness_protected_proxy_evidence();
    assert(wrds03::quantities_valid(e));
    assert(wrds03::excluded_by_protection(e));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
        100,
    ) == (Classification::NotAssessed(NotAssessedReason::ExcludedProtected)));
}

pub open spec fn witness_protected_proxy_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: some_units(8),
        observed_needed_capacity_units: some_units(2),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(true),
    }
}

/// Core either-side invariant, proven symbolically for every delta/threshold
/// pair: Priced iff delta >= threshold and savings == delta; BelowThreshold
/// iff delta < threshold.
proof fn witness_threshold_either_side_symbolic()
    ensures
        forall|delta: i128, threshold: i128| wrds03::either_side_spec(delta, threshold),
{
    forall_int_proof::<i128>();
    assert(forall|delta: i128, threshold: i128| wrds03::either_side_spec(delta, threshold));
}

/// Boundary exactness on concrete values: == flags, one below does not.
proof fn witness_threshold_boundary()
    ensures
        wrds03::threshold_classification_spec(100, 100) == (Classification::Priced {
            monthly_savings: 100,
        }),
        wrds03::threshold_classification_spec(99, 100) == (Classification::BelowThreshold {
            delta: 99,
        }),
{
    assert(wrds03::either_side_spec(100, 100));
    assert(wrds03::either_side_spec(99, 100));
}

/// A negative provisioned quantity is InvalidQuantity, never a priced delta.
proof fn witness_negative_quantity_invalid()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_negative_capacity_evidence(),
            witness_resolved_cost(1_000),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::InvalidQuantity)),
{
    let e = witness_negative_capacity_evidence();
    assert(!wrds03::quantities_valid(e));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
        100,
    ) == (Classification::NotAssessed(NotAssessedReason::InvalidQuantity)));
}

pub open spec fn witness_negative_capacity_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: some_units(-1),
        observed_needed_capacity_units: some_units(0),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

/// An unresolved component cost is never priced at a placeholder: this is the
/// fail-closed "unknown or partial evidence" property.
proof fn witness_negative_cost_not_resolved()
    ensures
        wrds03::resolved_cost(ComponentCost::unbound(Some(-1_000))).is_none(),
{
    assert(wrds03::resolved_cost(ComponentCost::unbound(Some(-1_000))).is_none());
}

/// A non-positive threshold never turns a zero delta into a savings claim.
proof fn witness_zero_delta_zero_threshold()
    ensures
        wrds03::threshold_classification_spec(0, 0) == (Classification::BelowThreshold {
            delta: 0,
        }),
        wrds03::threshold_classification_spec(-200, -1_000) == (Classification::BelowThreshold {
            delta: -200,
        }),
{
    assert(wrds03::either_side_spec(0, 0));
    assert(wrds03::either_side_spec(-200, -1_000));
}

/// The pure gate rejects a priced proxy classification when its observation is
/// not joined to a current finding. The native consumer test separately checks
/// the deployed `assess_rds` boundary and publication behavior.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
))]
fn exec_witness_unmatched_proxy_binding_rejected() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
{
    wrds03::classify_bound(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
        false,
    )
}

fn exec_witness_proxy_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 6_000 }),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
    )
}

fn exec_witness_aurora_priced() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        witness_aurora_evidence(),
        witness_resolved_cost(5_000),
        100,
    )
}

fn exec_witness_proxy_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 99 }),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
            proxy_capacity_units: Some(100),
            observed_needed_capacity_units: Some(1),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(1),
        100,
    )
}

fn exec_witness_proxy_at_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
            proxy_capacity_units: Some(2),
            observed_needed_capacity_units: Some(1),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(100),
        100,
    )
}

fn exec_witness_aurora_below_threshold() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        RdsEvidence {
            kind: EligibleKind::AuroraCluster,
            proxy_capacity_units: None,
            observed_needed_capacity_units: None,
            connection_count: Some(0),
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(99),
        100,
    )
}

fn exec_witness_aurora_active_no_match() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 0 }),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        witness_active_aurora_evidence(),
        witness_resolved_cost(5_000),
        100,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (Classification::Priced { monthly_savings: 100 }),
))]
fn exec_witness_production_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    wrds03::threshold_classification(100, 100)
}

fn exec_witness_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    wrds03::threshold_classification(100, 100)
}

fn exec_witness_threshold_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 99 }),
{
    wrds03::threshold_classification(99, 100)
}

fn exec_witness_threshold_nonpositive() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { delta: 0 }),
        result.1 == (Classification::BelowThreshold { delta: -200i128 }),
{
    (wrds03::threshold_classification(0, 0), wrds03::threshold_classification(-200, -1_000))
}

fn exec_witness_missing_need_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservedNeed),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence_without_need(),
        witness_resolved_cost(1_000),
        100,
    )
}

fn exec_witness_missing_capacity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
            proxy_capacity_units: None,
            observed_needed_capacity_units: Some(2),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(1_000),
        100,
    )
}

fn exec_witness_missing_connections_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingConnectionCount),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        RdsEvidence {
            kind: EligibleKind::AuroraCluster,
            proxy_capacity_units: None,
            observed_needed_capacity_units: None,
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(5_000),
        100,
    )
}

fn exec_witness_missing_lookback_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        witness_aurora_evidence_without_lookback(),
        witness_resolved_cost(5_000),
        100,
    )
}

fn exec_witness_missing_cost_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingComponentCost),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        witness_aurora_evidence(),
        ComponentCost::unbound(None),
        100,
    )
}

fn exec_witness_invalid_quantity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        witness_negative_capacity_evidence(),
        witness_resolved_cost(1_000),
        100,
    )
}

fn exec_witness_need_above_capacity_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
            proxy_capacity_units: Some(2),
            observed_needed_capacity_units: Some(8),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(1_000),
        100,
    )
}

fn exec_witness_protection_excluded() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
{
    wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        witness_protected_proxy_evidence(),
        witness_resolved_cost(1_000),
        100,
    )
}

fn exec_witness_retention_excluded() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
{
    wrds03::classify(
        CheckId::IdleAuroraCluster,
        RdsEvidence {
            kind: EligibleKind::AuroraCluster,
            proxy_capacity_units: None,
            observed_needed_capacity_units: None,
            connection_count: Some(0),
            lookback_hours: Some(720),
            backup_retention_days: Some(30),
            deletion_protection: Some(false),
        },
        witness_resolved_cost(5_000),
        100,
    )
}

fn exec_witness_wrong_kind_not_eligible() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotEligible,
        result.1 == Classification::NotEligible,
{
    (
        wrds03::classify(
            CheckId::OverprovisionedProxyCapacity,
            witness_aurora_evidence(),
            witness_resolved_cost(5_000),
            100,
        ),
        wrds03::classify(
            CheckId::IdleAuroraCluster,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            100,
        ),
    )
}

} // verus!
fn main() {}

#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds03/flux_core.rs"]
pub mod flux_core;
#[path = "../../crates/assessment/src/waste/wrds03.rs"]
mod wrds03;

use vstd::prelude::*;
use wrds03::*;

verus! {

pub open spec fn some_units(units: i128) -> Option<i128> {
    Some(units)
}

proof fn threshold_boundary_exact(delta: i128)
    ensures
        match wrds03::threshold_classification_spec(delta) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == delta && delta > 0
            },
            Classification::BelowThreshold { delta: d } => {
                d == delta && delta <= 0
            },
            _ => false,
        },
{
    assert(wrds03::either_side_spec(delta));
}

proof fn witness_proxy_priced()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
        ) == (Classification::Priced { monthly_savings: 6_000 }),
{
    let e = witness_proxy_evidence();
    let result = wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
    );
    assert(wrds03::quantities_valid_spec(e));
    assert(wrds03::classify_proxy_spec(e, 10_000_000) == (Classification::Priced {
        monthly_savings: 6_000,
    }));
    assert(wrds03::proxy_delta_spec(100, 94, 10_000_000) == 60_000_000);
    assert(wrds03::threshold_classification_spec((60_000_000int / 10_000int) as i128) == (Classification::Priced {
        monthly_savings: 6_000,
    }));
    assert(result == (Classification::Priced { monthly_savings: 6_000 }));
}

pub open spec fn witness_fractional_scaled_cost() -> ComponentCost {
    ComponentCost {
        usd_micros_per_month: Some(10_080),
        scaled_units_per_month: Some(100_800_720),
    }
}

pub open spec fn witness_fractional_proxy_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: some_units(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: some_units(100),
        observed_needed_capacity_units: some_units(85),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

proof fn witness_proxy_priced_fractional_scaled_cost()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_fractional_proxy_evidence(),
            witness_fractional_scaled_cost(),
        ) == (Classification::Priced { monthly_savings: 151_201 }),
{
    let e = witness_fractional_proxy_evidence();
    let result = wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_fractional_scaled_cost(),
    );
    assert(wrds03::quantities_valid_spec(e));
    assert(wrds03::resolved_scaled_cost_spec(witness_fractional_scaled_cost()) == Some(100_800_720));
    assert(wrds03::classify_proxy_spec(e, 100_800_720) == (Classification::Priced {
        monthly_savings: 151_201,
    }));
    assert(wrds03::proxy_delta_spec(100, 85, 100_800_720) == 1_512_010_800);
    assert(wrds03::threshold_classification_spec((1_512_010_800int / 10_000int) as i128) == (Classification::Priced {
        monthly_savings: 151_201,
    }));
    assert(result == (Classification::Priced { monthly_savings: 151_201 }));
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
        false,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding));
}

proof fn witness_unbound_observation_never_prices()
    ensures
        wrds03::classify_bound_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            false,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
{
    assert(wrds03::classify_bound_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        false,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidBinding));
}

proof fn witness_bound_observation_classifies_proxy()
    ensures
        wrds03::classify_bound_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
            true,
        ) == (Classification::Priced { monthly_savings: 6_000 }),
{
    assert(wrds03::classify_bound_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
        true,
    ) == wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
    ));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        witness_proxy_evidence(),
        witness_resolved_cost(1_000),
    ) == (Classification::Priced { monthly_savings: 6_000 }));
}

pub open spec fn witness_proxy_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: some_units(100),
        observed_needed_capacity_units: some_units(94),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

proof fn witness_aurora_incomplete_cluster_pricing_scope()
    ensures
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_aurora_evidence(),
            witness_resolved_cost(5_000),
        ) == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope),
{
    let e = witness_aurora_evidence();
    let result = wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        e,
        witness_resolved_cost(5_000),
    );
    assert(wrds03::quantities_valid_spec(e));
    assert(wrds03::classify_idle_spec(e, 50_000_000) == Classification::NotAssessed(
        NotAssessedReason::IncompleteClusterPricingScope,
    ));
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope));
}

pub open spec fn witness_aurora_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: some_units(0),
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

pub open spec fn witness_resolved_cost(usd_micros: i128) -> ComponentCost {
    ComponentCost::unbound_spec(Some(usd_micros))
}

proof fn witness_missing_need_not_assessed()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence_without_need(),
            witness_resolved_cost(1_000),
        ) == (Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)),
{
    let e = witness_proxy_evidence_without_need();
    let result = wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
    );
    assert(wrds03::quantities_valid_spec(e));
    assert(!wrds03::excluded_by_protection_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingObservedNeed)));
}

pub open spec fn witness_proxy_evidence_without_need() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: some_units(100),
        observed_needed_capacity_units: None,
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

proof fn witness_missing_lookback_not_assessed()
    ensures
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_aurora_evidence_without_lookback(),
            witness_resolved_cost(5_000),
        ) == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)),
{
    let e = witness_aurora_evidence_without_lookback();
    let result = wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        e,
        witness_resolved_cost(5_000),
    );
    assert(wrds03::quantities_valid_spec(e));
    assert(!wrds03::excluded_by_protection_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)));
}

pub open spec fn witness_aurora_evidence_without_lookback() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: some_units(0),
        lookback_hours: None,
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

proof fn witness_missing_cost_not_assessed()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_proxy_evidence(),
            ComponentCost::unbound_spec(None),
        ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)),
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_aurora_evidence(),
            ComponentCost::unbound_spec(None),
        ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)),
{
    let p = witness_proxy_evidence();
    assert(wrds03::quantities_valid_spec(p));
    assert(!wrds03::excluded_by_protection_spec(p));
    assert(wrds03::resolved_scaled_cost_spec(ComponentCost::unbound_spec(None)).is_none());
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        p,
        ComponentCost::unbound_spec(None),
    ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)));
    let a = witness_aurora_evidence();
    assert(wrds03::quantities_valid_spec(a));
    assert(!wrds03::excluded_by_protection_spec(a));
    assert(wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        a,
        ComponentCost::unbound_spec(None),
    ) == (Classification::NotAssessed(NotAssessedReason::MissingComponentCost)));
}

proof fn witness_active_aurora_no_match()
    ensures
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_active_aurora_evidence(),
            witness_resolved_cost(5_000),
        ) == (Classification::BelowThreshold { delta: 0 }),
{
    let e = witness_active_aurora_evidence();
    let result = wrds03::classify_spec(
        CheckId::IdleAuroraCluster,
        e,
        witness_resolved_cost(5_000),
    );
    assert(wrds03::quantities_valid_spec(e));
    assert(!wrds03::excluded_by_protection_spec(e));
    assert(result == (Classification::BelowThreshold { delta: 0 }));
}

pub open spec fn witness_active_aurora_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: some_units(42),
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

proof fn witness_wrong_kind_not_eligible()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_aurora_evidence(),
            witness_resolved_cost(5_000),
        ) == Classification::NotEligible,
        wrds03::classify_spec(
            CheckId::IdleAuroraCluster,
            witness_proxy_evidence(),
            witness_resolved_cost(1_000),
        ) == Classification::NotEligible,
{
    assert(witness_aurora_evidence().kind != EligibleKind::RdsProxy);
    assert(witness_proxy_evidence().kind != EligibleKind::AuroraCluster);
}

proof fn witness_protection_excluded()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_protected_proxy_evidence(),
            witness_resolved_cost(1_000),
        ) == (Classification::NotAssessed(NotAssessedReason::ExcludedProtected)),
{
    let e = witness_protected_proxy_evidence();
    assert(wrds03::quantities_valid_spec(e));
    assert(wrds03::excluded_by_protection_spec(e));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
    ) == (Classification::NotAssessed(NotAssessedReason::ExcludedProtected)));
}

pub open spec fn witness_protected_proxy_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: some_units(100),
        observed_needed_capacity_units: some_units(94),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(true),
    }
}

proof fn witness_unknown_protection_excluded()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            RdsEvidence { deletion_protection: None, ..witness_proxy_evidence() },
            witness_resolved_cost(1_000),
        ) == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            RdsEvidence { backup_retention_days: None, ..witness_proxy_evidence() },
            witness_resolved_cost(1_000),
        ) == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            RdsEvidence {
                deletion_protection: None,
                backup_retention_days: None,
                ..witness_proxy_evidence()
            },
            witness_resolved_cost(1_000),
        ) == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
{
    let missing_protection = RdsEvidence { deletion_protection: None, ..witness_proxy_evidence() };
    let missing_retention = RdsEvidence { backup_retention_days: None, ..witness_proxy_evidence() };
    let missing_both = RdsEvidence {
        deletion_protection: None,
        backup_retention_days: None,
        ..witness_proxy_evidence()
    };
    assert(wrds03::excluded_by_protection_spec(missing_protection));
    assert(wrds03::excluded_by_protection_spec(missing_both));
    assert(wrds03::excluded_by_protection_spec(missing_retention));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        missing_protection,
        witness_resolved_cost(1_000),
    ) == Classification::NotAssessed(NotAssessedReason::ExcludedProtected));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        missing_retention,
        witness_resolved_cost(1_000),
    ) == Classification::NotAssessed(NotAssessedReason::ExcludedProtected));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        missing_both,
        witness_resolved_cost(1_000),
    ) == Classification::NotAssessed(NotAssessedReason::ExcludedProtected));
}

proof fn witness_threshold_either_side_symbolic()
    ensures
        forall|delta: i128| wrds03::either_side_spec(delta),
{
    assert forall|delta: i128| wrds03::either_side_spec(delta) by {
        if delta > 0 {
            assert(wrds03::threshold_classification_spec(delta)
                == Classification::Priced { monthly_savings: delta });
        } else {
            assert(wrds03::threshold_classification_spec(delta)
                == Classification::BelowThreshold { delta });
        }
    }
}

proof fn witness_threshold_boundary()
    ensures
        wrds03::threshold_classification_spec(100) == (Classification::Priced {
            monthly_savings: 100,
        }),
        wrds03::threshold_classification_spec(99) == (Classification::Priced {
            monthly_savings: 99,
        }),
{
    assert(wrds03::either_side_spec(100));
    assert(wrds03::either_side_spec(99));
}

proof fn witness_negative_quantity_invalid()
    ensures
        wrds03::classify_spec(
            CheckId::OverprovisionedProxyCapacity,
            witness_negative_capacity_evidence(),
            witness_resolved_cost(1_000),
        ) == (Classification::NotAssessed(NotAssessedReason::InvalidQuantity)),
{
    let e = witness_negative_capacity_evidence();
    assert(!wrds03::quantities_valid_spec(e));
    assert(wrds03::classify_spec(
        CheckId::OverprovisionedProxyCapacity,
        e,
        witness_resolved_cost(1_000),
    ) == (Classification::NotAssessed(NotAssessedReason::InvalidQuantity)));
}

pub open spec fn witness_negative_capacity_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: some_units(-1i128),
        observed_needed_capacity_units: some_units(0),
        connection_count: None,
        lookback_hours: some_units(720),
        backup_retention_days: some_units(7),
        deletion_protection: Some(false),
    }
}

proof fn witness_negative_cost_not_resolved()
    ensures
        wrds03::resolved_scaled_cost_spec(ComponentCost::unbound_spec(Some(-1_000i128))).is_none(),
{
    assert(wrds03::resolved_scaled_cost_spec(ComponentCost::unbound_spec(Some(-1_000i128))).is_none());
}

proof fn witness_zero_delta_zero_threshold()
    ensures
        wrds03::threshold_classification_spec(0) == (Classification::BelowThreshold {
            delta: 0,
        }),
        wrds03::threshold_classification_spec(-200i128) == (
        Classification::BelowThreshold { delta: -200i128 }),
{
    assert(wrds03::either_side_spec(0));
    assert(wrds03::either_side_spec(-200i128));
}

fn exec_witness_proxy_evidence() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::RdsProxy,
        e.proxy_p95_connections == Some(25),
        e.query_count_per_day == None,
        e.cluster_running == None,
        e.standby_present == None,
        e.proxy_capacity_units == Some(100),
        e.observed_needed_capacity_units == Some(94),
        e.connection_count == None,
        e.lookback_hours == Some(720),
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(false),
{
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: Some(100),
        observed_needed_capacity_units: Some(94),
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn exec_witness_aurora_evidence() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::AuroraCluster,
        e.proxy_p95_connections == None,
        e.query_count_per_day == Some(0),
        e.cluster_running == Some(true),
        e.standby_present == Some(false),
        e.proxy_capacity_units == None,
        e.observed_needed_capacity_units == None,
        e.connection_count == Some(0),
        e.lookback_hours == Some(720),
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(false),
{
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: Some(0),
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn exec_witness_active_aurora_evidence() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::AuroraCluster,
        e.proxy_p95_connections == None,
        e.query_count_per_day == Some(0),
        e.cluster_running == Some(true),
        e.standby_present == Some(false),
        e.proxy_capacity_units == None,
        e.observed_needed_capacity_units == None,
        e.connection_count == Some(42),
        e.lookback_hours == Some(720),
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(false),
{
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: Some(42),
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn exec_witness_proxy_evidence_without_need() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::RdsProxy,
        e.proxy_p95_connections == Some(25),
        e.query_count_per_day == None,
        e.cluster_running == None,
        e.standby_present == None,
        e.proxy_capacity_units == Some(100),
        e.observed_needed_capacity_units == None,
        e.connection_count == None,
        e.lookback_hours == Some(720),
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(false),
{
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: Some(100),
        observed_needed_capacity_units: None,
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn exec_witness_aurora_evidence_without_lookback() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::AuroraCluster,
        e.proxy_p95_connections == None,
        e.query_count_per_day == Some(0),
        e.cluster_running == Some(true),
        e.standby_present == Some(false),
        e.proxy_capacity_units == None,
        e.observed_needed_capacity_units == None,
        e.connection_count == Some(0),
        e.lookback_hours == None,
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(false),
{
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        connection_count: Some(0),
        lookback_hours: None,
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn exec_witness_negative_capacity_evidence() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::RdsProxy,
        e.proxy_p95_connections == Some(25),
        e.query_count_per_day == None,
        e.cluster_running == None,
        e.standby_present == None,
        e.proxy_capacity_units.is_some(),
        e.proxy_capacity_units.unwrap() == -1i128,
        e.observed_needed_capacity_units == Some(0),
        e.connection_count == None,
        e.lookback_hours == Some(720),
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(false),
{
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: Some(-1i128),
        observed_needed_capacity_units: Some(0),
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(false),
    }
}

fn exec_witness_protected_proxy_evidence() -> (e: RdsEvidence)
    ensures
        e.kind == EligibleKind::RdsProxy,
        e.proxy_p95_connections == Some(25),
        e.query_count_per_day == None,
        e.cluster_running == None,
        e.standby_present == None,
        e.proxy_capacity_units == Some(100),
        e.observed_needed_capacity_units == Some(94),
        e.connection_count == None,
        e.lookback_hours == Some(720),
        e.backup_retention_days == Some(7),
        e.deletion_protection == Some(true),
{
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: Some(100),
        observed_needed_capacity_units: Some(94),
        connection_count: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(7),
        deletion_protection: Some(true),
    }
}

fn exec_witness_production_classify_proxy() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 6_000 }),
{
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let evidence = exec_witness_proxy_evidence();
    let cost = ComponentCost::unbound(Some(1_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(CheckId::OverprovisionedProxyCapacity, evidence, cost);
    assert(result == Classification::Priced { monthly_savings: 6_000 });
    result
}

fn exec_witness_unmatched_proxy_fails_closed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
{
    let evidence = exec_witness_proxy_evidence();
    let cost = ComponentCost::unbound(Some(1_000));
    let result = wrds03::classify_bound(
        CheckId::OverprovisionedProxyCapacity,
        evidence,
        cost,
        false,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidBinding));
    result
}

fn exec_witness_proxy_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 6_000 }),
{
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let evidence = exec_witness_proxy_evidence();
    let cost = ComponentCost::unbound(Some(1_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(CheckId::OverprovisionedProxyCapacity, evidence, cost);
    assert(result == Classification::Priced { monthly_savings: 6_000 });
    result
}

fn exec_witness_aurora_priced() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope),
{
    let evidence = exec_witness_aurora_evidence();
    let cost = ComponentCost::unbound(Some(5_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(CheckId::IdleAuroraCluster, evidence, cost);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope));
    result
}

fn exec_witness_proxy_positive_savings() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 99 }),
{
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let cost = ComponentCost::unbound(Some(1));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
            proxy_capacity_units: Some(100),
            observed_needed_capacity_units: Some(1),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        cost,
    );
    assert(result == Classification::Priced { monthly_savings: 99 });
    result
}

fn exec_witness_proxy_at_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let cost = ComponentCost::unbound(Some(100));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: Some(100),
        observed_needed_capacity_units: Some(99),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        cost,
    );
    assert(result == Classification::Priced { monthly_savings: 100 });
    result
}

fn exec_witness_aurora_below_threshold() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope),
{
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(
        CheckId::IdleAuroraCluster,
        RdsEvidence {
            kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
            proxy_capacity_units: None,
            observed_needed_capacity_units: None,
            connection_count: Some(0),
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        ComponentCost::unbound(Some(99)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope));
    result
}

fn exec_witness_aurora_active_no_match() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 0 }),
{
    let evidence = exec_witness_active_aurora_evidence();
    let cost = ComponentCost::unbound(Some(5_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_proxy_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
        reveal(wrds03::threshold_classification_spec);
    }
    let result = wrds03::classify(CheckId::IdleAuroraCluster, evidence, cost);
    assert(result == (Classification::BelowThreshold { delta: 0 }));
    result
}

fn exec_witness_production_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    let result = wrds03::threshold_classification(100);
    assert(result == (Classification::Priced { monthly_savings: 100 }));
    result
}

fn exec_witness_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    let result = wrds03::threshold_classification(100);
    assert(result == (Classification::Priced { monthly_savings: 100 }));
    result
}

fn exec_witness_threshold_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 99 }),
{
    let result = wrds03::threshold_classification(99);
    assert(result == (Classification::Priced { monthly_savings: 99 }));
    result
}

fn exec_witness_threshold_nonpositive() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { delta: 0 }),
        result.1 == (Classification::BelowThreshold { delta: -200i128 }),
{
    let zero = wrds03::threshold_classification(0);
    let negative = wrds03::threshold_classification(-200i128);
    assert(zero == (Classification::BelowThreshold { delta: 0 }));
    assert(negative == (Classification::BelowThreshold { delta: -200i128 }));
    (zero, negative)
}

fn exec_witness_missing_need_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservedNeed),
{
    let result = wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        exec_witness_proxy_evidence_without_need(),
        ComponentCost::unbound(Some(1_000)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservedNeed));
    result
}

fn exec_witness_missing_capacity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity),
{
    let result = wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
            proxy_capacity_units: None,
            observed_needed_capacity_units: Some(94),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        ComponentCost::unbound(Some(1_000)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity));
    result
}

fn exec_witness_missing_connections_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingConnectionCount),
{
    let result = wrds03::classify(
        CheckId::IdleAuroraCluster,
        RdsEvidence {
            kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
            proxy_capacity_units: None,
            observed_needed_capacity_units: None,
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        ComponentCost::unbound(Some(5_000)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingConnectionCount));
    result
}

fn exec_witness_missing_lookback_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    let evidence = exec_witness_aurora_evidence_without_lookback();
    let cost = ComponentCost::unbound(Some(5_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::classify_idle_spec);
        reveal(wrds03::quantities_valid_spec);
        reveal(wrds03::excluded_by_protection_spec);
        reveal(wrds03::resolved_scaled_cost_spec);
    }
    let result = wrds03::classify(CheckId::IdleAuroraCluster, evidence, cost);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
    result
}

fn exec_witness_missing_cost_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingComponentCost),
{
    let result = wrds03::classify(
        CheckId::IdleAuroraCluster,
        exec_witness_aurora_evidence(),
        ComponentCost::unbound(None),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingComponentCost));
    result
}

fn exec_witness_invalid_quantity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let evidence = exec_witness_negative_capacity_evidence();
    let cost = ComponentCost::unbound(Some(1_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::quantities_valid_spec);
    }
    let result = wrds03::classify(CheckId::OverprovisionedProxyCapacity, evidence, cost);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_need_above_capacity_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let result = wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        RdsEvidence {
            kind: EligibleKind::RdsProxy,
        proxy_p95_connections: Some(25),
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        proxy_capacity_units: Some(100),
        observed_needed_capacity_units: Some(101),
            connection_count: None,
            lookback_hours: Some(720),
            backup_retention_days: Some(7),
            deletion_protection: Some(false),
        },
        ComponentCost::unbound(Some(1_000)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_protection_excluded() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
{
    let evidence = exec_witness_protected_proxy_evidence();
    let cost = ComponentCost::unbound(Some(1_000));
    proof! {
        reveal(wrds03::classify_spec);
        reveal(wrds03::excluded_by_protection_spec);
    }
    let result = wrds03::classify(CheckId::OverprovisionedProxyCapacity, evidence, cost);
    assert(result == Classification::NotAssessed(NotAssessedReason::ExcludedProtected));
    result
}

fn exec_witness_retention_excluded() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ExcludedProtected),
{
    let result = wrds03::classify(
        CheckId::IdleAuroraCluster,
        RdsEvidence {
            kind: EligibleKind::AuroraCluster,
        proxy_p95_connections: None,
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
            proxy_capacity_units: None,
            observed_needed_capacity_units: None,
            connection_count: Some(0),
            lookback_hours: Some(720),
            backup_retention_days: Some(30),
            deletion_protection: Some(false),
        },
        ComponentCost::unbound(Some(5_000)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::ExcludedProtected));
    result
}

fn exec_witness_wrong_kind_not_eligible() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotEligible,
        result.1 == Classification::NotEligible,
{
    let aurora_evidence = exec_witness_aurora_evidence();
    let proxy_cost = ComponentCost::unbound(Some(5_000));
    let proxy = wrds03::classify(
        CheckId::OverprovisionedProxyCapacity,
        aurora_evidence,
        proxy_cost,
    );
    let proxy_evidence = exec_witness_proxy_evidence();
    let aurora_cost = ComponentCost::unbound(Some(1_000));
    let aurora = wrds03::classify(CheckId::IdleAuroraCluster, proxy_evidence, aurora_cost);
    assert(proxy == Classification::NotEligible);
    assert(aurora == Classification::NotEligible);
    (proxy, aurora)
}

}
fn main() {}

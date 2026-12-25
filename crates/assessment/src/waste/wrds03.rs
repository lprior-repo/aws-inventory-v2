#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
#[path = "wrds03/flux_core.rs"]
mod flux_core;
#[cfg(inventory_verus)]
use crate::flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OverprovisionedProxyCapacity,
    IdleAuroraCluster,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EligibleKind {
    RdsProxy,
    AuroraCluster,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub kind: EligibleKind,
    pub proxy_capacity_units: Option<i128>,
    pub observed_needed_capacity_units: Option<i128>,
    pub proxy_p95_connections: Option<i128>,
    pub connection_count: Option<i128>,
    pub query_count_per_day: Option<i128>,
    pub cluster_running: Option<bool>,
    pub standby_present: Option<bool>,
    pub lookback_hours: Option<i128>,
    pub backup_retention_days: Option<i128>,
    pub deletion_protection: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentCost {
    #[cfg(inventory_verus)]
    pub usd_micros_per_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    usd_micros_per_month: Option<i128>,
    #[cfg(inventory_verus)]
    pub scaled_units_per_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    scaled_units_per_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    pricing_binding: Option<consumer::PricingBinding>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl ComponentCost {
    pub const fn unpriced() -> Self {
        Self {
            usd_micros_per_month: None,
            scaled_units_per_month: None,
            #[cfg(not(inventory_verus))]
            pricing_binding: None,
        }
    }

    #[cfg(any(test, kani, inventory_verus))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_micros_per_month == usd_micros_per_month
            && result.scaled_units_per_month == match usd_micros_per_month {
                Some(v) => Some(if v as int * 10_000int > i128::MAX as int {
                    i128::MAX
                } else if v as int * 10_000int < i128::MIN as int {
                    i128::MIN
                } else {
                    (v as int * 10_000int) as i128
                }),
                None => None,
            },
    ))]
    pub const fn unbound(usd_micros_per_month: Option<i128>) -> Self {
        Self {
            scaled_units_per_month: match usd_micros_per_month {
                Some(v) => Some(match v.checked_mul(10_000) {
                    Some(scaled) => scaled,
                    None => {
                        if v > 0 {
                            i128::MAX
                        } else {
                            i128::MIN
                        }
                    }
                }),
                None => None,
            },
            usd_micros_per_month,
            #[cfg(not(inventory_verus))]
            pricing_binding: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingProxyCapacity,
    MissingObservedNeed,
    MissingProxyP95Connections,
    ProxyCapacityNotAtContractMaximum,
    MissingConnectionCount,
    MissingQueryCount,
    MissingClusterState,
    MissingStandbyEvidence,
    ClusterNotRunning,
    StandbyPresent,
    MissingLookbackHours,
    InsufficientLookbackHours,
    InvalidQuantity,
    MissingComponentCost,
    ArithmeticOverflow,
    ExcludedProtected,
    InvalidBinding,
    IncompleteClusterPricingScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {

impl ComponentCost {
    pub open spec fn unbound_spec(usd_micros_per_month: Option<i128>) -> Self {
        Self {
            usd_micros_per_month,
            scaled_units_per_month: match usd_micros_per_month {
                Some(v) => Some(if v as int * 10_000int > i128::MAX as int {
                    i128::MAX
                } else if v as int * 10_000int < i128::MIN as int {
                    i128::MIN
                } else {
                    (v as int * 10_000int) as i128
                }),
                None => None,
            },
        }
    }
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid_spec(e: RdsEvidence) -> bool {
    opt_nonneg(e.proxy_capacity_units)
        && opt_nonneg(e.observed_needed_capacity_units)
        && opt_nonneg(e.proxy_p95_connections)
        && opt_nonneg(e.connection_count)
        && opt_nonneg(e.query_count_per_day)
        && opt_nonneg(e.lookback_hours)
        && opt_nonneg(e.backup_retention_days)
        && match (e.proxy_capacity_units, e.observed_needed_capacity_units) {
            (Some(capacity), Some(needed)) => {
                capacity >= 0 && needed >= 0 && needed <= capacity
            }
            _ => true,
        }
}

pub open spec fn excluded_by_protection_spec(e: RdsEvidence) -> bool {
    e.deletion_protection != Some(false)
        || match e.backup_retention_days {
            Some(days) => days >= 30,
            None => true,
        }
}

pub open spec fn classify_bound_spec(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
    observation_binding_valid: bool,
) -> Classification {
    if observation_binding_valid {
        classify_spec(check, e, cost)
    } else {
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    }
}
pub open spec fn resolved_scaled_cost_spec(cost: ComponentCost) -> Option<i128> {
    match cost.scaled_units_per_month {
        Some(c) if c >= 0 => Some(c),
        _ => None,
    }
}

pub open spec fn proxy_delta_spec(capacity: i128, needed: i128, cost: i128) -> int {
    (capacity - needed) * cost
}


pub open spec fn threshold_classification_spec(delta: i128) -> Classification {
    if delta > 0 {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn either_side_spec(delta: i128) -> bool {
    match threshold_classification_spec(delta) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && delta <= 0
        }
        _ => false,
    }
}

pub open spec fn classify_proxy_spec(e: RdsEvidence, cost: i128) -> Classification {
    if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if excluded_by_protection_spec(e) {
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    } else if cost < 0 {
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    } else if e.kind != EligibleKind::RdsProxy {
        Classification::NotEligible
    } else {
        match e.proxy_capacity_units {
            None => Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity),
            Some(capacity) => match e.observed_needed_capacity_units {
                None => Classification::NotAssessed(NotAssessedReason::MissingObservedNeed),
                Some(needed) => match e.lookback_hours {
                    None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                    Some(hours) if hours < 720 => Classification::NotAssessed(
                        NotAssessedReason::InsufficientLookbackHours,
                    ),
                    Some(_) if capacity != 100 => {
                        Classification::NotAssessed(NotAssessedReason::ProxyCapacityNotAtContractMaximum)
                    }
                    Some(_) if e.proxy_p95_connections.is_none() => Classification::NotAssessed(
                        NotAssessedReason::MissingProxyP95Connections,
                    ),
                    Some(_) if e.proxy_p95_connections.unwrap() > 25 => {
                        Classification::BelowThreshold { delta: 0 }
                    }
                    Some(_) => {
                        match capacity.checked_sub(needed) {
                            None => Classification::NotAssessed(
                                NotAssessedReason::ArithmeticOverflow,
                            ),
                            Some(excess_units) => match excess_units.checked_mul(cost) {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::ArithmeticOverflow,
                                ),
                                Some(product) => threshold_classification_spec((product as int / 10_000int) as i128),
                            },
                        }
                    }
                },
            },
        }
    }
}

pub open spec fn classify_idle_spec(e: RdsEvidence, _cost: i128) -> Classification {
    if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if excluded_by_protection_spec(e) {
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    } else if _cost < 0 {
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
    } else if e.kind != EligibleKind::AuroraCluster {
        Classification::NotEligible
    } else {
        match e.connection_count {
            None => Classification::NotAssessed(NotAssessedReason::MissingConnectionCount),
            Some(connections) => match e.lookback_hours {
                None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                Some(hours) if hours < 720 => Classification::NotAssessed(
                    NotAssessedReason::InsufficientLookbackHours,
                ),
                Some(_) => {
                    if e.cluster_running.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingClusterState)
                    } else if e.cluster_running == Some(false) {
                        Classification::NotAssessed(NotAssessedReason::ClusterNotRunning)
                    } else if e.standby_present.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingStandbyEvidence)
                    } else if e.standby_present == Some(true) {
                        Classification::NotAssessed(NotAssessedReason::StandbyPresent)
                    } else if e.query_count_per_day.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingQueryCount)
                    } else if connections > 0 || e.query_count_per_day.unwrap() > 0 {
                        Classification::BelowThreshold { delta: 0 }
                    } else {
                        Classification::NotAssessed(
                            NotAssessedReason::IncompleteClusterPricingScope,
                        )
                    }
                }
            },
        }
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
) -> Classification {
    if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if excluded_by_protection_spec(e) {
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    } else {
        match resolved_scaled_cost_spec(cost) {
            None => Classification::NotAssessed(NotAssessedReason::MissingComponentCost),
            Some(scaled) => match check {
                CheckId::OverprovisionedProxyCapacity => classify_proxy_spec(e, scaled),
                CheckId::IdleAuroraCluster => classify_idle_spec(e, scaled),
            },
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_bound_spec(check, e, cost, observation_binding_valid),
))]
pub fn classify_bound(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
    observation_binding_valid: bool,
) -> Classification {
    if !observation_binding_valid {
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    } else {
        classify(check, e, cost)
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::OverprovisionedProxyCapacity => "rds.overprovisioned_proxy_capacity",
            CheckId::IdleAuroraCluster => "rds.idle_aurora_cluster",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::OverprovisionedProxyCapacity => b"rds.overprovisioned_proxy_capacity",
            CheckId::IdleAuroraCluster => b"rds.idle_aurora_cluster",
        }
    }

    pub fn policy(&self) -> &'static RdsPolicy {
        rds_policy(*self)
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsPolicy {
    pub check: CheckId,
    pub eligible_kind: EligibleKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub lookback_hours: i128,
    pub proxy_p95_connections_max: Option<i128>,
    pub aurora_queries_per_day_max: Option<i128>,
    pub aurora_connections_max: Option<i128>,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const RDS_POLICY: [RdsPolicy; 2] = [
    RdsPolicy {
        check: CheckId::OverprovisionedProxyCapacity,
        eligible_kind: EligibleKind::RdsProxy,
        aws_source: "rds:DescribeDBProxies+CloudWatch",
        units: "excess-capacity-unit-month",
        signal: "maximum proxy capacity units and p95 connections",
        lookback_hours: 720,
        proxy_p95_connections_max: Some(25),
        aurora_queries_per_day_max: None,
        aurora_connections_max: None,
        exclusions: "connection burst and failover headroom; deletion protection; backup retention of 30 days or more",
        remediation: "Reduce proxy capacity toward observed need after workload validation; never remove a protected resource.",
    },
    RdsPolicy {
        check: CheckId::IdleAuroraCluster,
        eligible_kind: EligibleKind::AuroraCluster,
        aws_source: "rds:DescribeDBClusters+CloudWatch",
        units: "complete cluster-month",
        signal: "running cluster with zero queries/day and zero connections; no standby; complete member-level pricing required",
        lookback_hours: 720,
        proxy_p95_connections_max: None,
        aurora_queries_per_day_max: Some(0),
        aurora_connections_max: Some(0),
        exclusions: "cluster/member double-count and replicas; deletion protection; backup retention of 30 days or more",
        remediation: "Stop or remove the idle Aurora cluster only after owner approval and retention checks.",
    },
];

#[cfg(not(inventory_verus))]
pub fn rds_policy(check: CheckId) -> &'static RdsPolicy {
    let [proxy, aurora] = &RDS_POLICY;
    match check {
        CheckId::OverprovisionedProxyCapacity => proxy,
        CheckId::IdleAuroraCluster => aurora,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == opt_nonneg(value),))]
fn option_nonnegative(value: Option<i128>) -> bool {
    match value {
        Some(v) => flux_core::nonnegative_quantity(v),
        None => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
#[cfg_attr(flux, flux::sig(fn(e: RdsEvidence) -> bool[v: v == (
    (e.proxy_capacity_units == None || e.proxy_capacity_units.get_Some_0() >= 0)
    && (e.observed_needed_capacity_units == None || e.observed_needed_capacity_units.get_Some_0() >= 0)
    && (e.proxy_p95_connections == None || e.proxy_p95_connections.get_Some_0() >= 0)
    && (e.connection_count == None || e.connection_count.get_Some_0() >= 0)
    && (e.query_count_per_day == None || e.query_count_per_day.get_Some_0() >= 0)
    && (e.lookback_hours == None || e.lookback_hours.get_Some_0() >= 0)
    && (e.backup_retention_days == None || e.backup_retention_days.get_Some_0() >= 0)
    && (e.proxy_capacity_units == None || e.observed_needed_capacity_units == None
        || flux_core::proxy_evidence_quantities_valid(e.proxy_capacity_units.get_Some_0(), e.observed_needed_capacity_units.get_Some_0()))
)]))]
pub fn quantities_valid(e: RdsEvidence) -> bool {
    let proxy_observations_valid =
        option_nonnegative(e.proxy_p95_connections) && option_nonnegative(e.query_count_per_day);
    let proxy_valid = match (e.proxy_capacity_units, e.observed_needed_capacity_units) {
        (Some(capacity), Some(needed)) => {
            flux_core::proxy_evidence_quantities_valid(capacity, needed)
        }
        _ => true,
    };
    let result = option_nonnegative(e.proxy_capacity_units)
        && option_nonnegative(e.observed_needed_capacity_units)
        && option_nonnegative(e.proxy_p95_connections)
        && option_nonnegative(e.connection_count)
        && option_nonnegative(e.query_count_per_day)
        && proxy_observations_valid
        && option_nonnegative(e.lookback_hours)
        && option_nonnegative(e.backup_retention_days)
        && proxy_valid;
    #[cfg(inventory_verus)]
    proof! {
        reveal(quantities_valid_spec);
        assert(result == quantities_valid_spec(e));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == excluded_by_protection_spec(e),
))]
pub fn excluded_by_protection(e: RdsEvidence) -> bool {
    e.deletion_protection != Some(false)
        || match e.backup_retention_days {
            Some(days) => days >= 30,
            None => true,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_scaled_cost_spec(cost),
))]
#[cfg_attr(flux, flux::sig(fn(cost: ComponentCost) -> Option<i128{v: v >= 0}>))]
pub fn resolved_scaled_cost(cost: ComponentCost) -> Option<i128> {
    match cost.scaled_units_per_month {
        Some(c) if flux_core::admissible_monthly_cost(true, c) => Some(c),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(delta: i128) -> Classification{v:
    (delta > 0 && v == Classification::Priced { monthly_savings: delta })
    || (delta <= 0 && v == Classification::BelowThreshold { delta })
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta),
))]
pub fn threshold_classification(delta: i128) -> Classification {
    let meets = flux_core::has_positive_savings(delta);
    let result = if meets {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(meets == (delta > 0));
        assert(result == threshold_classification_spec(delta)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(e: RdsEvidence, cost: i128) -> Classification{v:
    if e.kind != EligibleKind::RdsProxy { v == Classification::NotEligible }
    else if e.proxy_capacity_units == None { v == Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity) }
    else if e.observed_needed_capacity_units == None { v == Classification::NotAssessed(NotAssessedReason::MissingObservedNeed) }
    else if e.lookback_hours == None { v == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours) }
    else if e.lookback_hours.unwrap() < 720 { v == Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours) }
    else if e.proxy_capacity_units.unwrap() != 100 { v == Classification::NotAssessed(NotAssessedReason::ProxyCapacityNotAtContractMaximum) }
    else if e.proxy_p95_connections == None { v == Classification::NotAssessed(NotAssessedReason::MissingProxyP95Connections) }
    else if e.proxy_p95_connections.unwrap() > 25 { v == Classification::BelowThreshold { delta: 0 } }
    else if i128::MIN > e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()
        || e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap() > i128::MAX
        || i128::MIN > (e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost
        || (e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost > i128::MAX { v == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow) }
    else if flux_core::has_positive_savings(((e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost) / 10_000) { v == Classification::Priced { monthly_savings: ((e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost) / 10_000 } }
    else { v == Classification::BelowThreshold { delta: ((e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost) / 10_000 } }
}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_proxy_spec(e, cost),
))]
fn classify_proxy(e: RdsEvidence, cost: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(threshold_classification_spec);
        reveal(classify_proxy_spec);
        reveal(quantities_valid_spec);
        reveal(excluded_by_protection_spec);
    }
    if !quantities_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if excluded_by_protection(e) {
        return Classification::NotAssessed(NotAssessedReason::ExcludedProtected);
    }
    if cost < 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingComponentCost);
    }
    match e.kind {
        EligibleKind::AuroraCluster => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_proxy_spec);
                assert(classify_proxy_spec(e, cost) == Classification::NotEligible);
            }
            return Classification::NotEligible;
        }
        EligibleKind::RdsProxy => {}
    }
    let capacity = match e.proxy_capacity_units {
        Some(v) => v,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_proxy_spec);
                assert(classify_proxy_spec(e, cost) == Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity);
        }
    };
    let needed = match e.observed_needed_capacity_units {
        Some(v) => v,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_proxy_spec);
                assert(e.proxy_capacity_units == Some(capacity));
                assert(e.observed_needed_capacity_units == None);
                assert(classify_proxy_spec(e, cost) == Classification::NotAssessed(NotAssessedReason::MissingObservedNeed));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingObservedNeed);
        }
    };
    match e.lookback_hours {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_proxy_spec);
                assert(e.proxy_capacity_units == Some(capacity));
                assert(e.observed_needed_capacity_units == Some(needed));
                assert(classify_proxy_spec(e, cost) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
        }
        Some(hours) => {
            if !flux_core::sufficient_lookback(true, hours) {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_proxy_spec);
                    assert(e.proxy_capacity_units == Some(capacity));
                    assert(e.observed_needed_capacity_units == Some(needed));
                    assert(classify_proxy_spec(e, cost) == Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours));
                }
                return Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours);
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(hours >= 720);
            }
        }
    }
    if capacity != 100 {
        return Classification::NotAssessed(NotAssessedReason::ProxyCapacityNotAtContractMaximum);
    }
    let p95_connections = match e.proxy_p95_connections {
        Some(value) => value,
        None => return Classification::NotAssessed(NotAssessedReason::MissingProxyP95Connections),
    };
    if p95_connections > 25 {
        return Classification::BelowThreshold { delta: 0 };
    }
    let capacity_savings = capacity.checked_sub(needed);
    #[cfg(inventory_verus)]
    proof! {
        assert(e.proxy_capacity_units == Some(capacity));
        assert(e.observed_needed_capacity_units == Some(needed));
    }
    match capacity_savings {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_proxy_spec);
                assert(Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow) == classify_proxy_spec(e, cost));
            }
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        }
        Some(units) => {
            #[cfg(inventory_verus)]
            proof! {
                assert(units == capacity - needed);
            }
            match units.checked_mul(cost) {
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_proxy_spec);
                        assert(Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow) == classify_proxy_spec(e, cost));
                    }
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                }
                Some(product) => {
                    let delta = product / 10_000;
                    let classification = threshold_classification(delta);
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_proxy_spec);
                        assert(classification == threshold_classification_spec(delta));
                        assert(classification == classify_proxy_spec(e, cost));
                    }
                    classification
                }
            }
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(e: RdsEvidence, cost: i128) -> Classification{v:
    if e.kind != EligibleKind::AuroraCluster { v == Classification::NotEligible }
    else if e.connection_count == None { v == Classification::NotAssessed(NotAssessedReason::MissingConnectionCount) }
    else if e.lookback_hours == None { v == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours) }
    else if e.lookback_hours != None && e.lookback_hours.unwrap() < 720 { v == Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours) }
    else if e.cluster_running == None { v == Classification::NotAssessed(NotAssessedReason::MissingClusterState) }
    else if e.cluster_running == Some(false) { v == Classification::NotAssessed(NotAssessedReason::ClusterNotRunning) }
    else if e.standby_present == None { v == Classification::NotAssessed(NotAssessedReason::MissingStandbyEvidence) }
    else if e.standby_present == Some(true) { v == Classification::NotAssessed(NotAssessedReason::StandbyPresent) }
    else if e.query_count_per_day == None { v == Classification::NotAssessed(NotAssessedReason::MissingQueryCount) }
    else if e.connection_count.unwrap() > 0 || e.query_count_per_day.unwrap() > 0 { v == Classification::BelowThreshold { delta: 0 } }
    else { v == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope) }
}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_idle_spec(e, _cost),
))]
fn classify_idle(e: RdsEvidence, _cost: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_idle_spec);
        reveal(quantities_valid_spec);
        reveal(excluded_by_protection_spec);
    }
    if !quantities_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if excluded_by_protection(e) {
        return Classification::NotAssessed(NotAssessedReason::ExcludedProtected);
    }
    if _cost < 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingComponentCost);
    }
    match e.kind {
        EligibleKind::RdsProxy => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_idle_spec);
                assert(classify_idle_spec(e, _cost) == Classification::NotEligible);
            }
            return Classification::NotEligible;
        }
        EligibleKind::AuroraCluster => {}
    }
    let connections = match e.connection_count {
        Some(v) => v,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_idle_spec);
                assert(e.connection_count == None);
                assert(classify_idle_spec(e, _cost) == Classification::NotAssessed(NotAssessedReason::MissingConnectionCount));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingConnectionCount);
        }
    };
    let lookback_hours = match e.lookback_hours {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_idle_spec);
                assert(e.connection_count == Some(connections));
                assert(classify_idle_spec(e, _cost) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
        }
        Some(hours) if !flux_core::sufficient_lookback(true, hours) => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_idle_spec);
                assert(e.connection_count == Some(connections));
                assert(classify_idle_spec(e, _cost) == Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours));
            }
            return Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours);
        }
        Some(hours) => hours,
    };
    match e.cluster_running {
        Some(true) => {}
        Some(false) => return Classification::NotAssessed(NotAssessedReason::ClusterNotRunning),
        None => return Classification::NotAssessed(NotAssessedReason::MissingClusterState),
    }
    match e.standby_present {
        Some(false) => {}
        Some(true) => return Classification::NotAssessed(NotAssessedReason::StandbyPresent),
        None => return Classification::NotAssessed(NotAssessedReason::MissingStandbyEvidence),
    }
    let queries = match e.query_count_per_day {
        Some(value) => value,
        None => return Classification::NotAssessed(NotAssessedReason::MissingQueryCount),
    };
    if connections > 0 || queries > 0 {
        return Classification::BelowThreshold { delta: 0 };
    }
    let idle_candidate = flux_core::idle_aurora_candidate(
        e.kind == EligibleKind::AuroraCluster,
        e.connection_count.is_some(),
        connections,
        true,
        lookback_hours,
    );
    let activity_observed = !flux_core::no_observed_activity(connections);
    if idle_candidate {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_idle_spec);
            assert(e.connection_count == Some(connections));
            assert(connections == 0);
            assert(classify_idle_spec(e, _cost) == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope);
    }
    if activity_observed && connections > 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_idle_spec);
            assert(e.connection_count == Some(connections));
            assert(classify_idle_spec(e, _cost) == Classification::BelowThreshold { delta: 0 });
        }
        return Classification::BelowThreshold { delta: 0 };
    }
    Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, cost),
))]
pub fn classify(check: CheckId, e: RdsEvidence, cost: ComponentCost) -> Classification {
    if !quantities_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if excluded_by_protection(e) {
        return Classification::NotAssessed(NotAssessedReason::ExcludedProtected);
    }
    match resolved_scaled_cost(cost) {
        None => Classification::NotAssessed(NotAssessedReason::MissingComponentCost),
        Some(scaled) => match check {
            CheckId::OverprovisionedProxyCapacity => classify_proxy(e, scaled),
            CheckId::IdleAuroraCluster => classify_idle(e, scaled),
        },
    }
}

#[cfg(not(inventory_verus))]
mod consumer;
#[cfg(not(inventory_verus))]
pub use consumer::*;

#[cfg(all(test, not(inventory_verus)))]
mod consumer_tests;

#[cfg(test)]
mod tests;

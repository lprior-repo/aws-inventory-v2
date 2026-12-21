//! wrds03 — RDS waste checks: overprovisioned proxy capacity and idle Aurora
//! cluster. Pure, deterministic, table-driven; no I/O. Pricing is joined only
//! through validated AWS price quotes bound to the exact current finding and
//! eligible component. Missing or unbound prices and required evidence yield
//! [`Classification::NotAssessed`], never a zero, a negative,
//! or a savings claim. Proxy savings use the proven monthly cost of excess
//! capacity. An Aurora instance-level rate alone cannot establish a cluster-month.
//!
//! Each check ID is isolated: a cluster only ever matches the check whose
//! eligible kind it actually is, and only its own evidence and priced
//! component are emitted.
//!
//! Exclusions: clusters under protection (deletion protection, backup
//! retention) cannot receive cleanup guidance, so they are excluded before any
//! classification; the check reports [`NotAssessedReason::ExcludedProtected`]
//! rather than pricing a removal that AWS would refuse.

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod flux_core;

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
    pub connection_count: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub backup_retention_days: Option<i128>,
    pub deletion_protection: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentCost {
    usd_micros_per_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    pricing_binding: Option<consumer::PricingBinding>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl ComponentCost {
    /// No price is available. Public assessment callers cannot supply an
    /// amount without validated pricing provenance.
    pub const fn unpriced() -> Self {
        Self {
            usd_micros_per_month: None,
            #[cfg(not(inventory_verus))]
            pricing_binding: None,
        }
    }

    #[cfg(any(test, kani, inventory_verus))]
    pub const fn unbound(usd_micros_per_month: Option<i128>) -> Self {
        Self {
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
    MissingConnectionCount,
    MissingLookbackHours,
    InsufficientLookbackHours,
    InvalidQuantity,
    MissingComponentCost,
    ArithmeticOverflow,
    ExcludedProtected,
    /// The supplied deployed identity or observation does not match the
    /// authoritative current view.
    InvalidBinding,
    /// One instance-hour rate is insufficient to price every member of a cluster.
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

/// `None` or a non-negative quantity.
pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// Mirrors cargo `quantities_valid`: every observed quantity non-negative and
/// the observed need never exceeds the provisioned proxy capacity.
pub open spec fn quantities_valid_spec(e: RdsEvidence) -> bool {
    opt_nonneg(e.proxy_capacity_units)
        && opt_nonneg(e.observed_needed_capacity_units)
        && opt_nonneg(e.connection_count)
        && opt_nonneg(e.lookback_hours)
        && opt_nonneg(e.backup_retention_days)
        && match (e.proxy_capacity_units, e.observed_needed_capacity_units) {
            (Some(capacity), Some(needed)) => {
                flux_core::proxy_evidence_quantities_valid(capacity, needed)
            }
            _ => true,
        }
}

/// Protection observed as active excludes cleanup guidance; absence of the
/// protection observation is not an exclusion (unknown ≠ excluded).
pub open spec fn excluded_by_protection_spec(e: RdsEvidence) -> bool {
    e.deletion_protection == Some(true)
        || match e.backup_retention_days {
            Some(days) => days >= 30,
            None => false,
        }
}

/// Observation identity is accepted only when the complete measurement
/// fingerprint has been selected by the finding; otherwise no classification
/// or price can be published from caller-controlled values.
pub open spec fn classify_bound_spec(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
    threshold: i128,
    observation_binding_valid: bool,
) -> Classification {
    if observation_binding_valid {
        classify_spec(check, e, cost, threshold)
    } else {
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    }
}
/// The resolved, non-negative component cost, if proven.
pub open spec fn resolved_cost_spec(cost: ComponentCost) -> Option<i128> {
    match cost.usd_micros_per_month {
        Some(c) if c >= 0 => Some(c),
        _ => None,
    }
}

/// Proxy savings = (provisioned − observed needed) capacity units × monthly
/// cost per unit.
pub open spec fn proxy_delta_spec(capacity: i128, needed: i128, cost: i128) -> int {
    (capacity - needed) * cost
}

/// There is no Aurora scalar delta: complete member-by-member cluster pricing
/// scope is required before a cluster-month can be reported.

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else does not.
pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Core either-side invariant for every delta/threshold pair.
pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

/// Overprovisioned proxy classification for a resolved cost.
pub open spec fn classify_proxy_spec(e: RdsEvidence, cost: i128, threshold: i128) -> Classification {
    if e.kind != EligibleKind::RdsProxy {
        Classification::NotEligible
    } else if cost < 0 {
        Classification::NotAssessed(NotAssessedReason::MissingComponentCost)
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
                    Some(_) => {
                        match capacity.checked_sub(needed) {
                            None => Classification::NotAssessed(
                                NotAssessedReason::ArithmeticOverflow,
                            ),
                            Some(excess_units) => match excess_units.checked_mul(cost) {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::ArithmeticOverflow,
                                ),
                                Some(delta) => threshold_classification_spec(delta, threshold),
                            },
                        }
                    }
                },
            },
        }
    }
}

/// Idle Aurora classification; scalar component costs cannot establish the
/// complete member-by-member pricing scope required for a cluster-month.
pub open spec fn classify_idle_spec(e: RdsEvidence, _cost: i128, _threshold: i128) -> Classification {
    if e.kind != EligibleKind::AuroraCluster {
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
                    if connections > 0 {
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

/// One (check, resource) classification, mirroring cargo `classify` ordering
/// exactly: deployed identity, quantities, protection exclusion, resolved cost,
/// eligibility, then per-check evidence and the delta+threshold.
pub open spec fn classify_spec(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
    threshold: i128,
) -> Classification {
    if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if excluded_by_protection_spec(e) {
        Classification::NotAssessed(NotAssessedReason::ExcludedProtected)
    } else {
        match resolved_cost_spec(cost) {
            None => Classification::NotAssessed(NotAssessedReason::MissingComponentCost),
            Some(monthly) => match check {
                CheckId::OverprovisionedProxyCapacity => {
                    classify_proxy_spec(e, monthly, threshold)
                }
                CheckId::IdleAuroraCluster => classify_idle_spec(e, monthly, threshold),
            },
        }
    }
}

} // verus!

/// Classify evidence only after the consuming boundary has authenticated the
/// observation against its selected current finding.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_bound_spec(check, e, cost, threshold, observation_binding_valid),
))]
pub fn classify_bound(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
    threshold: i128,
    observation_binding_valid: bool,
) -> Classification {
    if !observation_binding_valid {
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    } else {
        classify(check, e, cost, threshold)
    }
}
// =====================================================================
// Production decision implementation.
// =====================================================================

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::OverprovisionedProxyCapacity => "wrds03.overprovisioned_proxy_capacity",
            CheckId::IdleAuroraCluster => "wrds03.idle_aurora_cluster",
        }
    }

    /// Rule identifier the evidence finding must carry for this check.
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::OverprovisionedProxyCapacity => b"wrds03.overprovisioned_proxy_capacity",
            CheckId::IdleAuroraCluster => b"wrds03.idle_aurora_cluster",
        }
    }

    /// The policy row for this stable check ID.
    pub fn policy(&self) -> &'static RdsPolicy {
        rds_policy(*self)
    }
}

/// Public policy metadata for one RDS waste signal. Pricing is joined only to
/// the proven quantity and resolved component cost; these flags alone never
/// establish a billing claim.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsPolicy {
    pub check: CheckId,
    pub eligible_kind: EligibleKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold_usd_micros_per_month: i128,
    pub lookback_hours: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// Table-driven policy registration. The two IDs deliberately have separate
/// evidence signals, units, thresholds and remediation guidance.
#[cfg(not(inventory_verus))]
pub const RDS_POLICY: [RdsPolicy; 2] = [
    RdsPolicy {
        check: CheckId::OverprovisionedProxyCapacity,
        eligible_kind: EligibleKind::RdsProxy,
        aws_source: "rds:DescribeDBProxies+CloudWatch",
        units: "excess-capacity-unit-month",
        signal: "provisioned proxy capacity units minus observed needed capacity units",
        threshold_usd_micros_per_month: 100,
        lookback_hours: 720,
        exclusions: "deletion protection; backup retention of 30 days or more",
        remediation: "Reduce proxy capacity toward observed need after workload validation; never remove a protected resource.",
    },
    RdsPolicy {
        check: CheckId::IdleAuroraCluster,
        eligible_kind: EligibleKind::AuroraCluster,
        aws_source: "rds:DescribeDBClusters+CloudWatch",
        units: "complete cluster-month",
        signal: "zero observed connections throughout the required lookback interval; complete member-level pricing required",
        threshold_usd_micros_per_month: 100,
        lookback_hours: 720,
        exclusions: "deletion protection; backup retention of 30 days or more",
        remediation: "Stop or remove the idle Aurora cluster only after owner approval and retention checks.",
    },
];

/// Look up the authoritative public policy row for a check ID.
#[cfg(not(inventory_verus))]
pub fn rds_policy(check: CheckId) -> &'static RdsPolicy {
    RDS_POLICY
        .iter()
        .find(|policy| policy.check == check)
        .expect("every RDS check has a policy row")
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
#[cfg_attr(flux, flux::sig(fn(e: RdsEvidence) -> bool[v: v == (
    (e.proxy_capacity_units == None || e.proxy_capacity_units.get_Some_0() >= 0)
    && (e.observed_needed_capacity_units == None || e.observed_needed_capacity_units.get_Some_0() >= 0)
    && (e.connection_count == None || e.connection_count.get_Some_0() >= 0)
    && (e.lookback_hours == None || e.lookback_hours.get_Some_0() >= 0)
    && (e.backup_retention_days == None || e.backup_retention_days.get_Some_0() >= 0)
    && (e.proxy_capacity_units == None || e.observed_needed_capacity_units == None
        || flux_core::proxy_evidence_quantities_valid(e.proxy_capacity_units.get_Some_0(), e.observed_needed_capacity_units.get_Some_0()))
)]))]
pub fn quantities_valid(e: RdsEvidence) -> bool {
    let nonneg = |value: Option<i128>| match value {
        Some(v) => flux_core::nonnegative_quantity(v),
        None => true,
    };
    nonneg(e.proxy_capacity_units)
        && nonneg(e.observed_needed_capacity_units)
        && nonneg(e.connection_count)
        && nonneg(e.lookback_hours)
        && nonneg(e.backup_retention_days)
        && match (e.proxy_capacity_units, e.observed_needed_capacity_units) {
            (Some(capacity), Some(needed)) => {
                flux_core::proxy_evidence_quantities_valid(capacity, needed)
            }
            _ => true,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn excluded_by_protection(e: RdsEvidence) -> bool {
    e.deletion_protection == Some(true)
        || match e.backup_retention_days {
            Some(days) => days >= 30,
            None => false,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(cost: ComponentCost) -> Option<i128{v: v >= 0}>))]
pub fn resolved_cost(cost: ComponentCost) -> Option<i128> {
    match cost.usd_micros_per_month {
        Some(c) if flux_core::admissible_monthly_cost(true, c) => Some(c),
        _ => None,
    }
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> Classification{v:
    (delta > 0 && delta >= threshold && v == Classification::Priced { monthly_savings: delta })
    || (!(delta > 0 && delta >= threshold) && v == Classification::BelowThreshold { delta })
}))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    let result = if flux_core::meets_monthly_threshold(delta, threshold) {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(delta, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(e: RdsEvidence, cost: i128, threshold: i128) -> Classification{v:
    if e.kind != EligibleKind::RdsProxy { v == Classification::NotEligible }
    else if cost < 0 { v == Classification::NotAssessed(NotAssessedReason::MissingComponentCost) }
    else if e.proxy_capacity_units == None { v == Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity) }
    else if e.observed_needed_capacity_units == None { v == Classification::NotAssessed(NotAssessedReason::MissingObservedNeed) }
    else if !flux_core::proxy_evidence_quantities_valid(e.proxy_capacity_units.unwrap(), e.observed_needed_capacity_units.unwrap()) { v == Classification::NotAssessed(NotAssessedReason::InvalidQuantity) }
    else if e.lookback_hours == None { v == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours) }
    else if e.lookback_hours.unwrap() < 720 { v == Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours) }
    else if cost > 0 && e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap() > i128::MAX / cost { v == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow) }
    else if flux_core::meets_monthly_threshold((e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost, threshold) { v == Classification::Priced { monthly_savings: (e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost } }
    else { v == Classification::BelowThreshold { delta: (e.proxy_capacity_units.unwrap() - e.observed_needed_capacity_units.unwrap()) * cost } }
}))]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn classify_proxy(e: RdsEvidence, cost: i128, threshold: i128) -> Classification {
    if e.kind != EligibleKind::RdsProxy {
        return Classification::NotEligible;
    }
    if !flux_core::admissible_monthly_cost(true, cost) {
        return Classification::NotAssessed(NotAssessedReason::MissingComponentCost);
    }
    let capacity = match e.proxy_capacity_units {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingProxyCapacity),
    };
    let needed = match e.observed_needed_capacity_units {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservedNeed),
    };
    if !flux_core::proxy_evidence_quantities_valid(capacity, needed) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let (lookback_present, lookback_hours) = match e.lookback_hours {
        Some(hours) => (true, hours),
        None => (false, 0),
    };
    if !flux_core::sufficient_lookback(lookback_present, lookback_hours) {
        return Classification::NotAssessed(match e.lookback_hours {
            Some(_) => NotAssessedReason::InsufficientLookbackHours,
            None => NotAssessedReason::MissingLookbackHours,
        });
    }
    match flux_core::proxy_candidate_savings(true, capacity, true, needed, true, cost) {
        Some(delta) => threshold_classification(delta, threshold),
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(flux, flux::sig(fn(e: RdsEvidence, cost: i128, threshold: i128) -> Classification{v:
    if e.kind != EligibleKind::AuroraCluster { v == Classification::NotEligible }
    else if e.connection_count == None { v == Classification::NotAssessed(NotAssessedReason::MissingConnectionCount) }
    else if e.connection_count != None && e.connection_count.unwrap() < 0 { v == Classification::NotAssessed(NotAssessedReason::InvalidQuantity) }
    else if e.lookback_hours == None { v == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours) }
    else if e.lookback_hours != None && e.lookback_hours.unwrap() < 720 { v == Classification::NotAssessed(NotAssessedReason::InsufficientLookbackHours) }
    else if e.connection_count == Some(0) { v == Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope) }
    else { v == Classification::BelowThreshold { delta: 0 } }
}))]
pub fn classify_idle(e: RdsEvidence, _cost: i128, _threshold: i128) -> Classification {
    if e.kind != EligibleKind::AuroraCluster {
        return Classification::NotEligible;
    }
    let connections = match e.connection_count {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingConnectionCount),
    };
    if !flux_core::nonnegative_quantity(connections) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let (lookback_present, lookback_hours) = match e.lookback_hours {
        Some(hours) => (true, hours),
        None => (false, 0),
    };
    if !flux_core::sufficient_lookback(lookback_present, lookback_hours) {
        return Classification::NotAssessed(match e.lookback_hours {
            Some(_) => NotAssessedReason::InsufficientLookbackHours,
            None => NotAssessedReason::MissingLookbackHours,
        });
    }
    if !flux_core::idle_aurora_candidate(
        e.kind == EligibleKind::AuroraCluster,
        true,
        connections,
        lookback_present,
        lookback_hours,
    ) {
        // Observed activity over the lookback: the cluster is not idle, no claim.
        return Classification::BelowThreshold { delta: 0 };
    }
    Classification::NotAssessed(NotAssessedReason::IncompleteClusterPricingScope)
}

/// Classify one resource against one check. Returns `NotEligible` when the
/// kind does not match the check's eligible kind, `NotAssessed` when required
/// evidence is missing or protection excludes the resource, otherwise the
/// threshold comparison decides `Priced` vs `BelowThreshold`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, cost, threshold),
))]
pub fn classify(
    check: CheckId,
    e: RdsEvidence,
    cost: ComponentCost,
    threshold: i128,
) -> Classification {
    if !quantities_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if excluded_by_protection(e) {
        return Classification::NotAssessed(NotAssessedReason::ExcludedProtected);
    }
    match resolved_cost(cost) {
        None => Classification::NotAssessed(NotAssessedReason::MissingComponentCost),
        Some(monthly) => match check {
            CheckId::OverprovisionedProxyCapacity => classify_proxy(e, monthly, threshold),
            CheckId::IdleAuroraCluster => classify_idle(e, monthly, threshold),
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

#[cfg(kani)]
mod kani_proofs;

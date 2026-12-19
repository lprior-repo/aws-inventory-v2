//! wcontainers01 — Containers waste checks: `idle-eks-node-group` and
//! `low-requested-cpu`.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: resolved per-unit monthly rates are supplied as evidence. Missing
//! required evidence — including the observation interval — yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. A hygiene flag alone never produces a billing claim: the priced
//! component is the computed monthly quantity itself (node count × node rate,
//! or excess millicores × per-millicore rate).
//!
//! Each check ID is isolated: a subject only ever matches the check whose
//! subject kind it actually is, and only its own evidence and priced component
//! are emitted. Proven protection/retention blocks cleanup guidance via
//! [`Classification::Protected`].

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleEksNodeGroup,
    LowRequestedCpu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    EksNodeGroup,
    WorkloadPod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersEvidence {
    pub subject_kind: SubjectKind,
    pub provisioned_nodes: Option<i128>,
    pub node_monthly_cost: Option<i128>,
    pub observed_utilization_pct: Option<i128>,
    pub requested_cpu_millicores: Option<i128>,
    pub observed_avg_cpu_millicores: Option<i128>,
    pub cpu_rate_per_millicore_month: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub cleanup_blocked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingLookback,
    MissingUtilization,
    MissingNodeCount,
    MissingNodeCost,
    MissingRequestedCpu,
    MissingObservedCpu,
    MissingCpuRate,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int },
    BelowThreshold { monthly_savings: int },
    NoWaste,
    Protected,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn lookback_valid(hours: Option<i128>) -> bool {
    match hours {
        Some(h) => h >= 1 && h <= 744,
        None => true,
    }
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// The single threshold decision: a strictly positive savings at or above the
/// threshold flags; anything else does not, so a non-positive threshold can
/// never turn a zero or a loss into a savings claim.
pub open spec fn threshold_classification(savings: int, threshold: int) -> Classification {
    if savings > 0 && savings >= threshold {
        Classification::Priced { monthly_savings: savings }
    } else {
        Classification::BelowThreshold { monthly_savings: savings }
    }
}

/// Idle-node-group savings = provisioned nodes × proven per-node monthly cost.
pub open spec fn idle_savings(nodes: i128, rate: i128) -> int {
    nodes * rate
}

/// Low-requested-cpu savings = (requested − observed average) millicores ×
/// proven per-millicore monthly rate; the excess is clamped at zero because a
/// pod using more than it requests is not over-provisioned waste.
pub open spec fn low_cpu_savings(requested: i128, observed: i128, rate: i128) -> int {
    let excess = requested - observed;
    if excess > 0 { excess * rate } else { 0 }
}

/// One (check, subject) classification, mirroring cargo `classify` ordering
/// exactly: eligibility gate, observation interval, per-check evidence,
/// signal, then savings + threshold with the protection gate.
pub open spec fn classify(
    check: CheckId,
    ev: ContainersEvidence,
    threshold: int,
) -> Classification {
    let eligible = match check {
        CheckId::IdleEksNodeGroup => ev.subject_kind == SubjectKind::EksNodeGroup,
        CheckId::LowRequestedCpu => ev.subject_kind == SubjectKind::WorkloadPod,
    };
    if !eligible {
        return Classification::NotEligible;
    }
    match ev.lookback_hours {
        None => Classification::NotAssessed(NotAssessedReason::MissingLookback),
        Some(h) => {
            if h < 1 || h > 744 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else {
                match check {
                    CheckId::IdleEksNodeGroup => {
                        match ev.observed_utilization_pct {
                            None => Classification::NotAssessed(NotAssessedReason::MissingUtilization),
                            Some(u) => {
                                if u < 0 || u > 100 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else {
                                    match ev.provisioned_nodes {
                                        None => Classification::NotAssessed(NotAssessedReason::MissingNodeCount),
                                        Some(n) => {
                                            if n < 0 {
                                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                            } else {
                                                match ev.node_monthly_cost {
                                                    None => Classification::NotAssessed(NotAssessedReason::MissingNodeCost),
                                                    Some(r) => {
                                                        if r < 0 {
                                                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                        } else if u > 5 {
                                                            Classification::NoWaste
                                                        } else {
                                                            let savings = idle_savings(n, r);
                                                            if savings > 0 && savings >= threshold {
                                                                if ev.cleanup_blocked {
                                                                    Classification::Protected
                                                                } else {
                                                                    Classification::Priced { monthly_savings: savings }
                                                                }
                                                            } else {
                                                                Classification::BelowThreshold { monthly_savings: savings }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    CheckId::LowRequestedCpu => {
                        match ev.requested_cpu_millicores {
                            None => Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu),
                            Some(req) => {
                                if req < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else {
                                    match ev.observed_avg_cpu_millicores {
                                        None => Classification::NotAssessed(NotAssessedReason::MissingObservedCpu),
                                        Some(obs) => {
                                            if obs < 0 {
                                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                            } else {
                                                match ev.cpu_rate_per_millicore_month {
                                                    None => Classification::NotAssessed(NotAssessedReason::MissingCpuRate),
                                                    Some(rate) => {
                                                        if rate < 0 {
                                                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                        } else {
                                                            let excess = req - obs;
                                                            if excess <= 0 {
                                                                Classification::NoWaste
                                                            } else {
                                                                let savings = excess * rate;
                                                                if savings > 0 && savings >= threshold {
                                                                    if ev.cleanup_blocked {
                                                                        Classification::Protected
                                                                    } else {
                                                                        Classification::Priced { monthly_savings: savings }
                                                                    }
                                                                } else {
                                                                    Classification::BelowThreshold { monthly_savings: savings }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The either-side invariant holds for every savings/threshold pair: a Priced
/// result always has positive savings >= threshold equal to the computed
/// savings; a BelowThreshold result always has savings <= 0 or savings < threshold.
pub open spec fn either_side(savings: int, threshold: int) -> bool {
    match threshold_classification(savings, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == savings && savings > 0 && savings >= threshold
        }
        Classification::BelowThreshold { monthly_savings } => {
            monthly_savings == savings && (savings <= 0 || savings < threshold)
        }
        _ => false,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per Containers waste signal.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Node group whose proven lookback utilization is at or below the idle
    /// ceiling; the whole group is reclaimable.
    IdleEksNodeGroup,
    /// Workload pod whose proven requested CPU exceeds its proven observed
    /// average over the lookback; the excess is right-sizeable.
    LowRequestedCpu,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleEksNodeGroup => "wcontainers01.idle_eks_node_group",
            CheckId::LowRequestedCpu => "wcontainers01.low_requested_cpu",
        }
    }
}

/// Subject kinds this slice distinguishes.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    EksNodeGroup,
    WorkloadPod,
}

/// Proven per-subject evidence. All quantities are proven; absent means
/// unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersEvidence {
    pub subject_kind: SubjectKind,
    /// Node count in the group when proven.
    pub provisioned_nodes: Option<i128>,
    /// Resolved per-node monthly cost for the group's instance type/region.
    pub node_monthly_cost: Option<i128>,
    /// Observed average utilization percent over the lookback, 0..=100.
    pub observed_utilization_pct: Option<i128>,
    /// Requested CPU in millicores when proven.
    pub requested_cpu_millicores: Option<i128>,
    /// Observed average CPU in millicores over the lookback when proven.
    pub observed_avg_cpu_millicores: Option<i128>,
    /// Resolved per-millicore monthly rate.
    pub cpu_rate_per_millicore_month: Option<i128>,
    /// Proven observation interval length in hours; `None` when the window
    /// was never established.
    pub lookback_hours: Option<i128>,
    /// Proven protection/retention state: when true, cleanup guidance is
    /// blocked regardless of the waste signal.
    pub cleanup_blocked: bool,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity (nodes, utilization, millicores, lookback hours) is
    /// out of range.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// The observation interval was never established.
    MissingLookback,
    /// Lookback utilization was not observed.
    MissingUtilization,
    /// Node count was not proven.
    MissingNodeCount,
    /// Per-node monthly cost was not resolved.
    MissingNodeCost,
    /// Requested CPU was not proven.
    MissingRequestedCpu,
    /// Observed average CPU was not observed.
    MissingObservedCpu,
    /// Per-millicore monthly rate was not resolved.
    MissingCpuRate,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from reclaiming the proven quantity.
    Priced { monthly_savings: i128 },
    /// Savings computed but strictly below the flag threshold.
    BelowThreshold { monthly_savings: i128 },
    /// Eligible with complete evidence, but the signal does not fire.
    NoWaste,
    /// Waste proven, but protection/retention blocks cleanup guidance.
    Protected,
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Subject kind does not match this check.
    NotEligible,
}

/// Utilization ceiling (inclusive percent) above which a node group is not
/// idle over the lookback.
#[cfg(not(inventory_verus))]
pub const IDLE_UTILIZATION_PCT_MAX: i128 = 5;

/// Observation interval bounds in hours: at least one hour, at most one
/// month's worth.
#[cfg(not(inventory_verus))]
pub const LOOKBACK_HOURS_MIN: i128 = 1;
#[cfg(not(inventory_verus))]
pub const LOOKBACK_HOURS_MAX: i128 = 744;

/// Idle-node-group savings = provisioned nodes × proven per-node monthly cost.
#[cfg(not(inventory_verus))]
pub fn idle_node_group_savings(nodes: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    nodes
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Low-requested-cpu savings = (requested − observed average) millicores ×
/// proven per-millicore monthly rate. Excess at or below zero yields zero: a
/// pod using more than it requests is not over-provisioned waste.
#[cfg(not(inventory_verus))]
pub fn low_requested_cpu_savings(
    requested_millicores: i128,
    observed_avg_millicores: i128,
    rate_per_millicore_month: i128,
) -> Result<i128, NotAssessedReason> {
    let excess = requested_millicores
        .checked_sub(observed_avg_millicores)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    if excess <= 0 {
        return Ok(0);
    }
    excess
        .checked_mul(rate_per_millicore_month)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Classify one subject against one check. Returns `NotEligible` when the
/// subject kind does not match the check, `NotAssessed` when required evidence
/// or the observation interval is missing, `NoWaste` when the signal does not
/// fire, otherwise the threshold decision with the protection gate.
#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: ContainersEvidence, threshold: i128) -> Classification {
    let eligible = match check {
        CheckId::IdleEksNodeGroup => ev.subject_kind == SubjectKind::EksNodeGroup,
        CheckId::LowRequestedCpu => ev.subject_kind == SubjectKind::WorkloadPod,
    };
    if !eligible {
        return Classification::NotEligible;
    }
    let hours = match ev.lookback_hours {
        Some(h) => h,
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookback),
    };
    if !(LOOKBACK_HOURS_MIN..=LOOKBACK_HOURS_MAX).contains(&hours) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match check {
        CheckId::IdleEksNodeGroup => classify_idle_node_group(ev, threshold),
        CheckId::LowRequestedCpu => classify_low_requested_cpu(ev, threshold),
    }
}

#[cfg(not(inventory_verus))]
fn classify_idle_node_group(ev: ContainersEvidence, threshold: i128) -> Classification {
    let utilization = match ev.observed_utilization_pct {
        Some(u) => u,
        None => return Classification::NotAssessed(NotAssessedReason::MissingUtilization),
    };
    if !(0..=100).contains(&utilization) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let nodes = match ev.provisioned_nodes {
        Some(n) => n,
        None => return Classification::NotAssessed(NotAssessedReason::MissingNodeCount),
    };
    if nodes < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let rate = match ev.node_monthly_cost {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingNodeCost),
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if utilization > IDLE_UTILIZATION_PCT_MAX {
        return Classification::NoWaste;
    }
    match idle_node_group_savings(nodes, rate) {
        Ok(savings) => threshold_with_protection(savings, threshold, ev.cleanup_blocked),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
fn classify_low_requested_cpu(ev: ContainersEvidence, threshold: i128) -> Classification {
    let requested = match ev.requested_cpu_millicores {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu),
    };
    if requested < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let observed = match ev.observed_avg_cpu_millicores {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservedCpu),
    };
    if observed < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let rate = match ev.cpu_rate_per_millicore_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingCpuRate),
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    match low_requested_cpu_savings(requested, observed, rate) {
        Ok(0) => Classification::NoWaste,
        Ok(savings) => threshold_with_protection(savings, threshold, ev.cleanup_blocked),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

/// The threshold decision plus the protection gate: a strictly positive savings
/// at or above the threshold flags, but proven protection/retention converts
/// the flag into `Protected`, which blocks cleanup guidance instead of
/// presenting a savings claim.
#[cfg(not(inventory_verus))]
fn threshold_with_protection(
    savings: i128,
    threshold: i128,
    cleanup_blocked: bool,
) -> Classification {
    match threshold_classification(savings, threshold) {
        Classification::Priced { monthly_savings } => {
            if cleanup_blocked {
                Classification::Protected
            } else {
                Classification::Priced { monthly_savings }
            }
        }
        other => other,
    }
}

/// The single threshold decision: a strictly positive savings at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(savings: i128, threshold: i128) -> Classification {
    if savings > 0 && savings >= threshold {
        Classification::Priced {
            monthly_savings: savings,
        }
    } else {
        Classification::BelowThreshold {
            monthly_savings: savings,
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod kani_proofs;

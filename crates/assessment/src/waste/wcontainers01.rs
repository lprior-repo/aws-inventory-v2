//! Containers waste policy: idle EKS node groups and low requested CPU.
//!
//! The executable core is shared by Cargo and Verus. Evidence is deliberately
//! typed by catalog subject: EKS node utilization uses average CPU percent;
//! ECS service requested CPU uses the sum of task-definition CPU units for
//! desired tasks (1,024 = 1 vCPU), and CloudWatch `AWS/ECS CPUUtilization`
//! Average is percent of service CPU reservation, represented in basis points
//! (10,000 = 100%). Scalar monetary fixture inputs are USD micros, not
//! published offers. Missing evidence is unknown, never zero.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleEksNodeGroup,
    LowRequestedCpu,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleEksNodeGroup => "wcontainers01.idle_eks_node_group",
            CheckId::LowRequestedCpu => "wcontainers01.low_requested_cpu",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    EksNodeGroup,
    EcsService,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceProvenance {
    /// EKS worker-node utilization measured by CloudWatch Container Insights.
    CloudWatch,
    /// ECS task-definition requested CPU plus measured AWS/ECS CPUUtilization.
    TaskDefinitionAndCloudWatch,
    Unverified,
}

/// Provenance for the monetary quantity, kept separate from measurement
/// provenance so a valid observation can never acquire an unproven price.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceProvenance {
    /// Caller-supplied node-month dimension label; not a catalog quote.
    NodeMonthlyCost,
    /// Caller-supplied ECS CPU-unit-month dimension label; not a catalog quote.
    CpuUnitMonth,
    Unverified,
}

/// All measurements are optional because absence is unknown.  `subject_kind`
/// is optional at the trust boundary so a removed dependency scope cannot be
/// mistaken for an eligible subject.  Intake always supplies a real catalog
/// kind, measurement provenance, and price provenance.
/// Price authority is intentionally distinct from factual observations.
/// A caller-provided scalar can exercise policy arithmetic but cannot be
/// treated as an AWS quote: it lacks offer, region, currency/date, and scope.
/// Consumer publication additionally requires a supported catalog offer.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersEvidence {
    pub subject_kind: Option<SubjectKind>,
    pub provenance: Option<EvidenceProvenance>,
    pub price_provenance: Option<PriceProvenance>,
    pub provisioned_nodes: Option<i128>,
    /// Caller-supplied USD micros per node per month, never quote authority.
    pub node_monthly_cost: Option<i128>,
    /// Percent, in 0..=100.
    pub observed_utilization_pct: Option<i128>,
    /// Aggregate task-definition CPU units for the ECS service's desired tasks
    /// (1,024 units = 1 vCPU), aligned with the metric interval.
    pub requested_cpu_units: Option<i128>,
    /// AWS/ECS CPUUtilization Average in basis points of service CPU reservation
    /// (10,000 = 100%). Service reservation must match requested CPU above.
    pub observed_avg_cpu_utilization_bp: Option<i128>,
    /// Caller-supplied USD micros per ECS CPU unit per month, never quote authority.
    pub cpu_rate_per_cpu_unit_month: Option<i128>,
    /// Hours in the proven observation interval.
    pub lookback_hours: Option<i128>,
    pub cleanup_blocked: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    MissingSubjectKind,
    MissingProvenance,
    InvalidProvenance,
    MissingPriceProvenance,
    InvalidPriceProvenance,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_savings: i128 },
    NoWaste,
    Protected,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const IDLE_UTILIZATION_PCT_MAX: i128 = 5;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_UTILIZATION_BP_FULL: i128 = 10_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_HOURS_MIN: i128 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_HOURS_MAX: i128 = 744;

/// Whether the published price catalog supports an exact, scoped monthly
/// offer for these container savings quantities. The current catalog has no
/// EKS node-group or ECS service offer, so scalar caller rates are not pricing
/// authority. Keep this decision in the production policy core so both the
/// intake boundary and its Verus witness share the same fact.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    !result,
))]
pub const fn has_supported_monthly_offer(_check: CheckId) -> bool {
    false
}

/// Whether a classification depends on the scalar monthly rate rather than
/// measured utilization alone. Without a matching catalog offer, no amount
/// or threshold-derived zero can be published as assessed savings.
#[cfg_attr(inventory_verus, verus_verify)]
pub const fn classification_requires_monthly_offer(classification: Classification) -> bool {
    match classification {
        Classification::Priced { .. }
        | Classification::BelowThreshold { .. }
        | Classification::Protected => true,
        Classification::NoWaste
        | Classification::NotAssessed(_)
        | Classification::NotEligible => false,
    }
}

/// Whether this result must stay unpriced because the published catalog lacks
/// an exact monthly offer for its service and savings quantity. Intake uses
/// this same policy boundary before placing any amount in the consumer ledger.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (classification_requires_monthly_offer(classification)
        && !has_supported_monthly_offer(check)),
))]
pub const fn requires_unavailable_monthly_offer(
    check: CheckId,
    classification: Classification,
) -> bool {
    classification_requires_monthly_offer(classification)
        && !has_supported_monthly_offer(check)
}



#[cfg(inventory_verus)]
verus! {
    // Mathematical input predicates and quantities, not a second classifier.
    pub open spec fn lookback_valid(hours: Option<i128>) -> bool {
        match hours {
            Some(h) => h >= 1 && h <= 744,
            None => false,
        }
    }

    pub open spec fn scope_matches(check: CheckId, ev: ContainersEvidence) -> bool {
        match (check, ev.subject_kind) {
            (CheckId::IdleEksNodeGroup, Some(SubjectKind::EksNodeGroup)) => true,
            (CheckId::LowRequestedCpu, Some(SubjectKind::EcsService)) => true,
            _ => false,
        }
    }

    pub open spec fn provenance_matches(check: CheckId, ev: ContainersEvidence) -> bool {
        match (check, ev.provenance) {
            (CheckId::IdleEksNodeGroup, Some(EvidenceProvenance::CloudWatch)) => true,
            (CheckId::LowRequestedCpu, Some(EvidenceProvenance::TaskDefinitionAndCloudWatch)) => true,
            _ => false,
        }
    }

    pub open spec fn price_provenance_matches(check: CheckId, ev: ContainersEvidence) -> bool {
        match (check, ev.price_provenance) {
            (CheckId::IdleEksNodeGroup, Some(PriceProvenance::NodeMonthlyCost)) => true,
            (CheckId::LowRequestedCpu, Some(PriceProvenance::CpuUnitMonth)) => true,
            _ => false,
        }
    }

    pub open spec fn common_ready(check: CheckId, ev: ContainersEvidence) -> bool {
        scope_matches(check, ev)
            && provenance_matches(check, ev)
            && lookback_valid(ev.lookback_hours)
    }

    pub open spec fn idle_ready(check: CheckId, ev: ContainersEvidence) -> bool {
        check == CheckId::IdleEksNodeGroup
            && common_ready(check, ev)
            && price_provenance_matches(check, ev)
    }

    pub open spec fn low_cpu_ready(check: CheckId, ev: ContainersEvidence) -> bool {
        check == CheckId::LowRequestedCpu
            && common_ready(check, ev)
            && price_provenance_matches(check, ev)
    }

    pub open spec fn idle_utilization_valid(ev: ContainersEvidence) -> bool {
        match ev.observed_utilization_pct {
            Some(u) => u >= 0 && u <= 100,
            None => false,
        }
    }

    pub open spec fn idle_nodes_valid(ev: ContainersEvidence) -> bool {
        match ev.provisioned_nodes {
            Some(n) => n >= 0,
            None => false,
        }
    }

    pub open spec fn idle_rate_valid(ev: ContainersEvidence) -> bool {
        match ev.node_monthly_cost {
            Some(r) => r >= 0,
            None => false,
        }
    }

    pub open spec fn idle_fields_valid(ev: ContainersEvidence) -> bool {
        idle_utilization_valid(ev) && idle_nodes_valid(ev) && idle_rate_valid(ev)
    }

    pub open spec fn low_requested_valid(ev: ContainersEvidence) -> bool {
        match ev.requested_cpu_units {
            Some(v) => v >= 0,
            None => false,
        }
    }

    pub open spec fn low_observed_valid(ev: ContainersEvidence) -> bool {
        match ev.observed_avg_cpu_utilization_bp {
            Some(v) => v >= 0,
            None => false,
        }
    }

    pub open spec fn low_rate_valid(ev: ContainersEvidence) -> bool {
        match ev.cpu_rate_per_cpu_unit_month {
            Some(v) => v >= 0,
            None => false,
        }
    }

    pub open spec fn low_fields_valid(ev: ContainersEvidence) -> bool {
        low_requested_valid(ev) && low_observed_valid(ev) && low_rate_valid(ev)
    }

    pub open spec fn idle_signal(ev: ContainersEvidence) -> bool {
        idle_fields_valid(ev) && match ev.observed_utilization_pct {
            Some(u) => u <= 5,
            None => false,
        }
    }

    pub open spec fn idle_active(ev: ContainersEvidence) -> bool {
        idle_fields_valid(ev) && match ev.observed_utilization_pct {
            Some(u) => u > 5,
            None => false,
        }
    }

    pub open spec fn low_cpu_signal(ev: ContainersEvidence) -> bool {
        low_fields_valid(ev) && match (ev.requested_cpu_units, ev.observed_avg_cpu_utilization_bp) {
            (Some(requested), Some(observed)) => {
                requested > 0 && observed < CPU_UTILIZATION_BP_FULL
            }
            _ => false,
        }
    }

    pub open spec fn low_cpu_active(ev: ContainersEvidence) -> bool {
        low_fields_valid(ev) && match (ev.requested_cpu_units, ev.observed_avg_cpu_utilization_bp) {
            (Some(requested), Some(observed)) => {
                requested == 0 || observed >= CPU_UTILIZATION_BP_FULL
            }
            _ => false,
        }
    }

    pub open spec fn fits_i128(value: int) -> bool {
        value >= -170141183460469231731687303715884105728
            && value <= 170141183460469231731687303715884105727
    }

    pub open spec fn idle_quantity(ev: ContainersEvidence) -> int {
        match (ev.provisioned_nodes, ev.node_monthly_cost) {
            (Some(nodes), Some(rate)) => nodes as int * rate as int,
            _ => 0,
        }
    }

    /// Requested-CPU/basis-point product before pricing and conversion to
    /// USD micros. Inactive inputs have zero excess, including utilization >100%.
    pub open spec fn low_cpu_excess_numerator_values(requested: i128, observed: i128) -> int {
        if requested <= 0 || observed >= CPU_UTILIZATION_BP_FULL {
            0
        } else {
            requested as int * (CPU_UTILIZATION_BP_FULL as int - observed as int)
        }
    }

    pub open spec fn low_cpu_cost_numerator_values(requested: i128, observed: i128, rate: i128) -> int {
        low_cpu_excess_numerator_values(requested, observed) * rate as int
    }

    /// Conservative whole-USD-micros result; fractional micros round down.
    pub open spec fn low_cpu_quantity_values(requested: i128, observed: i128, rate: i128) -> int {
        low_cpu_cost_numerator_values(requested, observed, rate) / CPU_UTILIZATION_BP_FULL as int
    }

    /// Both checked intermediate products must fit, even when a zero rate
    /// would make the final mathematical quotient small.
    pub open spec fn low_cpu_calculation_fits_values(requested: i128, observed: i128, rate: i128) -> bool {
        fits_i128(low_cpu_excess_numerator_values(requested, observed))
            && fits_i128(low_cpu_cost_numerator_values(requested, observed, rate))
    }

    pub open spec fn low_cpu_quantity(ev: ContainersEvidence) -> int {
        match (ev.requested_cpu_units, ev.observed_avg_cpu_utilization_bp, ev.cpu_rate_per_cpu_unit_month) {
            (Some(requested), Some(observed), Some(rate)) => {
                low_cpu_quantity_values(requested, observed, rate)
            }
            _ => 0,
        }
    }

    pub open spec fn low_cpu_calculation_fits(ev: ContainersEvidence) -> bool {
        match (ev.requested_cpu_units, ev.observed_avg_cpu_utilization_bp, ev.cpu_rate_per_cpu_unit_month) {
            (Some(requested), Some(observed), Some(rate)) => {
                low_cpu_calculation_fits_values(requested, observed, rate)
            }
            _ => false,
        }
    }

    pub open spec fn idle_below(check: CheckId, ev: ContainersEvidence, threshold: i128) -> bool {
        idle_ready(check, ev) && idle_signal(ev) && fits_i128(idle_quantity(ev))
            && (idle_quantity(ev) <= 0 || idle_quantity(ev) < threshold as int)
    }

    pub open spec fn idle_flag(check: CheckId, ev: ContainersEvidence, threshold: i128) -> bool {
        idle_ready(check, ev) && idle_signal(ev) && fits_i128(idle_quantity(ev))
            && idle_quantity(ev) > 0 && idle_quantity(ev) >= threshold as int
    }

    pub open spec fn low_cpu_below(check: CheckId, ev: ContainersEvidence, threshold: i128) -> bool {
        low_cpu_ready(check, ev) && low_cpu_signal(ev) && low_cpu_calculation_fits(ev)
            && (low_cpu_quantity(ev) <= 0 || low_cpu_quantity(ev) < threshold as int)
    }

    pub open spec fn low_cpu_flag(check: CheckId, ev: ContainersEvidence, threshold: i128) -> bool {
        low_cpu_ready(check, ev) && low_cpu_signal(ev) && low_cpu_calculation_fits(ev)
            && low_cpu_quantity(ev) > 0 && low_cpu_quantity(ev) >= threshold as int
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(value) => value as int == nodes as int * rate as int && fits_i128(value as int),
        Err(reason) => reason == NotAssessedReason::ArithmeticOverflow
            && !fits_i128(nodes as int * rate as int),
    },
))]
pub fn idle_node_group_savings(nodes: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    nodes
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// For active evidence, returns floor(requested units * remaining basis points
/// * USD micros per CPU-unit-month / 10,000). Both products are checked.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        requested_cpu_units >= 0
            && observed_avg_cpu_utilization_bp >= 0
            && rate_per_cpu_unit_month >= 0,
    ensures
        match result {
            Ok(value) => {
                value as int == low_cpu_quantity_values(
                    requested_cpu_units,
                    observed_avg_cpu_utilization_bp,
                    rate_per_cpu_unit_month,
                ) && fits_i128(value as int)
            },
            Err(reason) => {
                reason == NotAssessedReason::ArithmeticOverflow
                    && !low_cpu_calculation_fits_values(
                        requested_cpu_units,
                        observed_avg_cpu_utilization_bp,
                        rate_per_cpu_unit_month,
                    )
            },
        },
))]
pub fn low_requested_cpu_savings(
    requested_cpu_units: i128,
    observed_avg_cpu_utilization_bp: i128,
    rate_per_cpu_unit_month: i128,
) -> Result<i128, NotAssessedReason> {
    if requested_cpu_units == 0 || observed_avg_cpu_utilization_bp >= CPU_UTILIZATION_BP_FULL {
        return Ok(0);
    }
    let remaining_bp = CPU_UTILIZATION_BP_FULL
        .checked_sub(observed_avg_cpu_utilization_bp)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    let excess_numerator = requested_cpu_units
        .checked_mul(remaining_bp)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    let cost_numerator = excess_numerator
        .checked_mul(rate_per_cpu_unit_month)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    Ok(cost_numerator / CPU_UTILIZATION_BP_FULL)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::Priced { monthly_savings } => {
            monthly_savings == savings && savings > 0 && savings >= threshold
        },
        Classification::BelowThreshold { monthly_savings } => {
            monthly_savings == savings && (savings <= 0 || savings < threshold)
        },
        _ => false,
    },
))]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::Protected => savings > 0 && savings >= threshold && cleanup_blocked,
        Classification::Priced { monthly_savings } => {
            monthly_savings == savings && savings > 0 && savings >= threshold && !cleanup_blocked
        },
        Classification::BelowThreshold { monthly_savings } => {
            monthly_savings == savings && (savings <= 0 || savings < threshold)
        },
        _ => false,
    },
))]
fn threshold_with_protection(
    savings: i128,
    threshold: i128,
    cleanup_blocked: bool,
) -> Classification {
    match threshold_classification(savings, threshold) {
        Classification::Priced { monthly_savings } if cleanup_blocked => Classification::Protected,
        other => other,
    }
}

/// Classify one subject against one check.  The postconditions are attached to
/// this executable function; there is no spec-side copy of its decision tree.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    ev.subject_kind.is_none() ==> result == Classification::NotAssessed(NotAssessedReason::MissingSubjectKind),
    ev.subject_kind.is_some() && !scope_matches(check, ev) ==> result == Classification::NotEligible,
    scope_matches(check, ev) && ev.provenance.is_none() ==> result == Classification::NotAssessed(NotAssessedReason::MissingProvenance),
    scope_matches(check, ev) && ev.provenance.is_some() && !provenance_matches(check, ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidProvenance),
    scope_matches(check, ev) && provenance_matches(check, ev) && ev.lookback_hours.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingLookback),
    scope_matches(check, ev) && provenance_matches(check, ev)
        && ev.lookback_hours.is_some() && !lookback_valid(ev.lookback_hours)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    scope_matches(check, ev) && provenance_matches(check, ev) && lookback_valid(ev.lookback_hours)
        && ev.price_provenance.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingPriceProvenance),
    scope_matches(check, ev) && provenance_matches(check, ev) && lookback_valid(ev.lookback_hours)
        && ev.price_provenance.is_some() && !price_provenance_matches(check, ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPriceProvenance),
    idle_ready(check, ev) && ev.observed_utilization_pct.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingUtilization),
    idle_ready(check, ev) && ev.observed_utilization_pct.is_some() && !idle_utilization_valid(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    idle_ready(check, ev) && idle_utilization_valid(ev) && ev.provisioned_nodes.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingNodeCount),
    idle_ready(check, ev) && idle_utilization_valid(ev) && ev.provisioned_nodes.is_some() && !idle_nodes_valid(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    idle_ready(check, ev) && idle_utilization_valid(ev) && idle_nodes_valid(ev) && ev.node_monthly_cost.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingNodeCost),
    idle_ready(check, ev) && idle_utilization_valid(ev) && idle_nodes_valid(ev)
        && ev.node_monthly_cost.is_some() && !idle_rate_valid(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
    idle_ready(check, ev) && idle_active(ev) ==> result == Classification::NoWaste,
    idle_ready(check, ev) && idle_signal(ev) && !fits_i128(idle_quantity(ev))
        ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    idle_below(check, ev, threshold) ==> result == (Classification::BelowThreshold { monthly_savings: idle_quantity(ev) as i128 }),
    idle_flag(check, ev, threshold) && ev.cleanup_blocked ==> result == Classification::Protected,
    idle_flag(check, ev, threshold) && !ev.cleanup_blocked
        ==> result == (Classification::Priced { monthly_savings: idle_quantity(ev) as i128 }),
    low_cpu_ready(check, ev) && ev.requested_cpu_units.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu),
    low_cpu_ready(check, ev) && ev.requested_cpu_units.is_some() && !low_requested_valid(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    low_cpu_ready(check, ev) && low_requested_valid(ev) && ev.observed_avg_cpu_utilization_bp.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservedCpu),
    low_cpu_ready(check, ev) && low_requested_valid(ev) && ev.observed_avg_cpu_utilization_bp.is_some() && !low_observed_valid(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    low_cpu_ready(check, ev) && low_requested_valid(ev) && low_observed_valid(ev) && ev.cpu_rate_per_cpu_unit_month.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingCpuRate),
    low_cpu_ready(check, ev) && low_requested_valid(ev) && low_observed_valid(ev)
        && ev.cpu_rate_per_cpu_unit_month.is_some() && !low_rate_valid(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
    low_cpu_ready(check, ev) && low_cpu_active(ev) ==> result == Classification::NoWaste,
    low_cpu_ready(check, ev) && low_cpu_signal(ev) && !low_cpu_calculation_fits(ev)
        ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    low_cpu_below(check, ev, threshold) ==> result == (Classification::BelowThreshold { monthly_savings: low_cpu_quantity(ev) as i128 }),
    low_cpu_flag(check, ev, threshold) && ev.cleanup_blocked ==> result == Classification::Protected,
    low_cpu_flag(check, ev, threshold) && !ev.cleanup_blocked
        ==> result == (Classification::Priced { monthly_savings: low_cpu_quantity(ev) as i128 }),
))]
pub fn classify(check: CheckId, ev: ContainersEvidence, threshold: i128) -> Classification {
    let Some(subject_kind) = ev.subject_kind else {
        return Classification::NotAssessed(NotAssessedReason::MissingSubjectKind);
    };
    let eligible = match (check, subject_kind) {
        (CheckId::IdleEksNodeGroup, SubjectKind::EksNodeGroup)
        | (CheckId::LowRequestedCpu, SubjectKind::EcsService) => true,
        _ => false,
    };
    if !eligible {
        return Classification::NotEligible;
    }
    let Some(provenance) = ev.provenance else {
        return Classification::NotAssessed(NotAssessedReason::MissingProvenance);
    };
    let provenance_valid = match (check, provenance) {
        (CheckId::IdleEksNodeGroup, EvidenceProvenance::CloudWatch)
        | (CheckId::LowRequestedCpu, EvidenceProvenance::TaskDefinitionAndCloudWatch) => true,
        _ => false,
    };
    if !provenance_valid {
        return Classification::NotAssessed(NotAssessedReason::InvalidProvenance);
    }
    let Some(hours) = ev.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    };
    if hours < LOOKBACK_HOURS_MIN || hours > LOOKBACK_HOURS_MAX {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(price_provenance) = ev.price_provenance else {
        return Classification::NotAssessed(NotAssessedReason::MissingPriceProvenance);
    };
    let price_provenance_valid = match (check, price_provenance) {
        (CheckId::IdleEksNodeGroup, PriceProvenance::NodeMonthlyCost)
        | (CheckId::LowRequestedCpu, PriceProvenance::CpuUnitMonth) => true,
        _ => false,
    };
    if !price_provenance_valid {
        return Classification::NotAssessed(NotAssessedReason::InvalidPriceProvenance);
    }
    match check {
        CheckId::IdleEksNodeGroup => classify_idle(ev, threshold),
        CheckId::LowRequestedCpu => classify_low_cpu(ev, threshold),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires idle_ready(CheckId::IdleEksNodeGroup, ev),
    ensures
        ev.observed_utilization_pct.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingUtilization),
        ev.observed_utilization_pct.is_some() && !idle_utilization_valid(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        idle_utilization_valid(ev) && ev.provisioned_nodes.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingNodeCount),
        idle_utilization_valid(ev) && ev.provisioned_nodes.is_some() && !idle_nodes_valid(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        idle_utilization_valid(ev) && idle_nodes_valid(ev) && ev.node_monthly_cost.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingNodeCost),
        idle_utilization_valid(ev) && idle_nodes_valid(ev)
            && ev.node_monthly_cost.is_some() && !idle_rate_valid(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
        idle_active(ev) ==> result == Classification::NoWaste,
        idle_signal(ev) && !fits_i128(idle_quantity(ev))
            ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        idle_signal(ev) && fits_i128(idle_quantity(ev))
            && (idle_quantity(ev) <= 0 || idle_quantity(ev) < threshold as int)
            ==> result == (Classification::BelowThreshold { monthly_savings: idle_quantity(ev) as i128 }),
        idle_signal(ev) && fits_i128(idle_quantity(ev))
            && idle_quantity(ev) > 0 && idle_quantity(ev) >= threshold as int && ev.cleanup_blocked
            ==> result == Classification::Protected,
        idle_signal(ev) && fits_i128(idle_quantity(ev))
            && idle_quantity(ev) > 0 && idle_quantity(ev) >= threshold as int && !ev.cleanup_blocked
            ==> result == (Classification::Priced { monthly_savings: idle_quantity(ev) as i128 }),
))]
fn classify_idle(ev: ContainersEvidence, threshold: i128) -> Classification {
    let Some(utilization) = ev.observed_utilization_pct else {
        return Classification::NotAssessed(NotAssessedReason::MissingUtilization);
    };
    if utilization < 0 || utilization > 100 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(nodes) = ev.provisioned_nodes else {
        return Classification::NotAssessed(NotAssessedReason::MissingNodeCount);
    };
    if nodes < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(rate) = ev.node_monthly_cost else {
        return Classification::NotAssessed(NotAssessedReason::MissingNodeCost);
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires low_cpu_ready(CheckId::LowRequestedCpu, ev),
    ensures
        ev.requested_cpu_units.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu),
        ev.requested_cpu_units.is_some() && !low_requested_valid(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        low_requested_valid(ev) && ev.observed_avg_cpu_utilization_bp.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservedCpu),
        low_requested_valid(ev) && ev.observed_avg_cpu_utilization_bp.is_some() && !low_observed_valid(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        low_requested_valid(ev) && low_observed_valid(ev) && ev.cpu_rate_per_cpu_unit_month.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingCpuRate),
        low_requested_valid(ev) && low_observed_valid(ev)
            && ev.cpu_rate_per_cpu_unit_month.is_some() && !low_rate_valid(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
        low_cpu_active(ev) ==> result == Classification::NoWaste,
        low_cpu_signal(ev) && !low_cpu_calculation_fits(ev)
            ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        low_cpu_signal(ev) && low_cpu_calculation_fits(ev)
            && (low_cpu_quantity(ev) <= 0 || low_cpu_quantity(ev) < threshold as int)
            ==> result == (Classification::BelowThreshold { monthly_savings: low_cpu_quantity(ev) as i128 }),
        low_cpu_signal(ev) && low_cpu_calculation_fits(ev)
            && low_cpu_quantity(ev) > 0 && low_cpu_quantity(ev) >= threshold as int && ev.cleanup_blocked
            ==> result == Classification::Protected,
        low_cpu_signal(ev) && low_cpu_calculation_fits(ev)
            && low_cpu_quantity(ev) > 0 && low_cpu_quantity(ev) >= threshold as int && !ev.cleanup_blocked
            ==> result == (Classification::Priced { monthly_savings: low_cpu_quantity(ev) as i128 }),
))]
fn classify_low_cpu(ev: ContainersEvidence, threshold: i128) -> Classification {
    let Some(requested) = ev.requested_cpu_units else {
        return Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu);
    };
    if requested < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(observed) = ev.observed_avg_cpu_utilization_bp else {
        return Classification::NotAssessed(NotAssessedReason::MissingObservedCpu);
    };
    if observed < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(rate) = ev.cpu_rate_per_cpu_unit_month else {
        return Classification::NotAssessed(NotAssessedReason::MissingCpuRate);
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if requested == 0 || observed >= CPU_UTILIZATION_BP_FULL {
        return Classification::NoWaste;
    }
    match low_requested_cpu_savings(requested, observed, rate) {
        Ok(savings) => threshold_with_protection(savings, threshold, ev.cleanup_blocked),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

/// Table-driven policy metadata consumed by the local intake and reviewers.
/// The pure core accepts an explicit threshold so either-side boundary tests
/// can exercise the same production decision without changing the table.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct ContainersPolicy {
    pub id: &'static str,
    pub subject: SubjectKind,
    pub catalog_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold_usd_micros: i128,
    pub lookback_hours: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const CONTAINERS_POLICIES: [ContainersPolicy; 2] = [
    ContainersPolicy {
        id: "wcontainers01.idle_eks_node_group",
        subject: SubjectKind::EksNodeGroup,
        catalog_kind: "AWS::EKS::Nodegroup",
        aws_source: "CloudWatch Container Insights node_cpu_utilization aggregated over the EKS node group's member nodes; no supported EKS node-group price offer",
        units: "average percent CPU utilization; provisioned node count; caller-provided USD micros/node/month is unpriced evidence only",
        signal: "average node_cpu_utilization <= 5% over the complete 1..=744-hour interval",
        threshold_usd_micros: 100,
        lookback_hours: "1..=744 hours; complete same node-group telemetry window",
        exclusions: "average node utilization > 5%, missing/invalid evidence, protection or retention",
        remediation: "reclaim the proven idle node-group capacity after ownership review",
    },
    ContainersPolicy {
        id: "wcontainers01.low_requested_cpu",
        subject: SubjectKind::EcsService,
        catalog_kind: "AWS::ECS::Service",
        aws_source: "ECS task definition requested CPU units; CloudWatch AWS/ECS CPUUtilization Average with ClusterName and ServiceName dimensions; no supported ECS service price offer",
        units: "ECS CPU units (1024/vCPU); metric average percent of reserved CPU represented as basis points (10000=100%); caller-provided USD micros/CPU-unit/month is unpriced evidence only",
        signal: "aggregate desired-task CPU requests > 0 and CloudWatch average < 100% over the complete 1..=744-hour interval",
        threshold_usd_micros: 100,
        lookback_hours: "1..=744 hours, aligned service metric and request evidence",
        exclusions: "zero desired-task requests, utilization >= 100%, missing/invalid evidence, protection or retention",
        remediation: "right-size service desired task CPU reservations after workload review; retain task count and per-task limits",
    },
];

#[cfg(not(inventory_verus))]
pub const fn policy(check: CheckId) -> &'static ContainersPolicy {
    match check {
        CheckId::IdleEksNodeGroup => &CONTAINERS_POLICIES[0],
        CheckId::LowRequestedCpu => &CONTAINERS_POLICIES[1],
    }
}

#[cfg(not(inventory_verus))]
pub fn assess(check: CheckId, ev: ContainersEvidence) -> Classification {
    classify(check, ev, policy(check).threshold_usd_micros)
}

#[cfg(not(inventory_verus))]
pub mod intake;

#[cfg(test)]
mod tests {
    use super::*;
    include!("wcontainers01/tests.rs");
}

#[cfg(kani)]
mod kani_proofs;

#[cfg(all(test, not(inventory_verus)))]
mod intake_tests {
    use super::intake::tests_plain::*;
    use super::*;
    include!("wcontainers01/intake_tests.rs");
}

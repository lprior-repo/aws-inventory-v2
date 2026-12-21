#![allow(unexpected_cfgs)]
//! Containers waste policy: idle EKS node groups and low requested CPU.
//!
//! The executable core is shared by Cargo and Verus. Evidence is deliberately
//! typed by catalog subject: node-group utilization is measured in percent;
//! ECS workload requests use ECS CPU units and CloudWatch service utilization
//! uses basis points of requested CPU (10,000 = 100%). Monetary inputs and
//! outputs are USD micros. Missing evidence is unknown, never zero or negative.

#[cfg(any(inventory_verus, verus_only))]
use vstd::prelude::*;

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    IdleEksNodeGroup,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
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

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    #[cfg_attr(flux, flux::variant(SubjectKind[0]))]
    EksNodeGroup,
    #[cfg_attr(flux, flux::variant(SubjectKind[1]))]
    EcsService,
}

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceProvenance {
    /// Node-group utilization measured by CloudWatch.
    #[cfg_attr(flux, flux::variant(EvidenceProvenance[0]))]
    CloudWatch,
    /// Requested CPU from the ECS task definition plus measured CloudWatch CPU.
    #[cfg_attr(flux, flux::variant(EvidenceProvenance[1]))]
    TaskDefinitionAndCloudWatch,
    #[cfg_attr(flux, flux::variant(EvidenceProvenance[2]))]
    Unverified,
}

/// Label for the expected unit family of the caller-supplied arithmetic
/// fixture. This is not quote authority: the published catalog currently has
/// no exact monthly offer for either check, and intake never publishes these
/// scalar rates as savings.
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceProvenance {
    /// Caller-supplied USD-micros/node-month arithmetic fixture only.
    #[cfg_attr(flux, flux::variant(PriceProvenance[0]))]
    NodeMonthlyCost,
    /// Caller-supplied USD-micros/CPU-unit-month arithmetic fixture only.
    #[cfg_attr(flux, flux::variant(PriceProvenance[1]))]
    CpuUnitMonth,
    #[cfg_attr(flux, flux::variant(PriceProvenance[2]))]
    Unverified,
}

/// All measurements are optional because absence is unknown.  `subject_kind`
/// is optional at the trust boundary so a removed dependency scope cannot be
/// mistaken for an eligible subject.  Intake always supplies a real catalog
/// kind, measurement provenance, and price provenance.
/// Price authority is intentionally distinct from factual observations.
/// Caller-provided scalars can exercise policy arithmetic but cannot be
/// treated as AWS quotes: the pricing catalog has no supported EKS node-group
/// or ECS service offer, and there is no offer/region/currency/effective-date
/// binding here. Consumer publication therefore fails closed for priced
/// classifications.
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::refined_by(
    subject_present: bool,
    subject_code: int,
    provenance_present: bool,
    provenance_code: int,
    price_present: bool,
    price_code: int,
    nodes_present: bool,
    nodes: int,
    node_cost_present: bool,
    node_cost: int,
    utilization_present: bool,
    utilization: int,
    requested_present: bool,
    requested: int,
    observed_present: bool,
    observed: int,
    cpu_rate_present: bool,
    cpu_rate: int,
    lookback_present: bool,
    lookback: int,
    cleanup_blocked: bool,
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersEvidence {
    #[cfg_attr(flux, flux::field(Option<SubjectKind[subject_code]>[subject_present]))]
    pub subject_kind: Option<SubjectKind>,
    #[cfg_attr(flux, flux::field(Option<EvidenceProvenance[provenance_code]>[provenance_present]))]
    pub provenance: Option<EvidenceProvenance>,
    #[cfg_attr(flux, flux::field(Option<PriceProvenance[price_code]>[price_present]))]
    pub price_provenance: Option<PriceProvenance>,
    #[cfg_attr(flux, flux::field(Option<i128[nodes]>[nodes_present]))]
    pub provisioned_nodes: Option<i128>,
    /// USD micros per node per month.
    #[cfg_attr(flux, flux::field(Option<i128[node_cost]>[node_cost_present]))]
    pub node_monthly_cost: Option<i128>,
    /// Percent, in 0..=100.
    #[cfg_attr(flux, flux::field(Option<i128[utilization]>[utilization_present]))]
    pub observed_utilization_pct: Option<i128>,
    /// CPU units requested by the ECS task definition (1,024 units = 1 vCPU).
    #[cfg_attr(flux, flux::field(Option<i128[requested]>[requested_present]))]
    pub requested_cpu_units: Option<i128>,
    /// CloudWatch AWS/ECS service CPUUtilization Average in basis points of
    /// requested CPU (10,000 = 100%). Values above 10,000 are valid on EC2.
    #[cfg_attr(flux, flux::field(Option<i128[observed]>[observed_present]))]
    pub observed_avg_cpu_utilization_bp: Option<i128>,
    /// USD micros per ECS CPU unit per month.
    #[cfg_attr(flux, flux::field(Option<i128[cpu_rate]>[cpu_rate_present]))]
    pub cpu_rate_per_cpu_unit_month: Option<i128>,
    /// Hours in the proven observation interval.
    #[cfg_attr(flux, flux::field(Option<i128[lookback]>[lookback_present]))]
    pub lookback_hours: Option<i128>,
    #[cfg_attr(flux, flux::field(bool[cleanup_blocked]))]
    pub cleanup_blocked: bool,
}

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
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

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
    Priced { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant(Classification[2, 0]))]
    NoWaste,
    #[cfg_attr(flux, flux::variant(Classification[3, 0]))]
    Protected,
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[4, 0]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[5, 0]))]
    NotEligible,
}

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
pub const IDLE_UTILIZATION_PCT_MAX: i128 = 5;
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
pub const CPU_UTILIZATION_BP_FULL: i128 = 10_000;
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
pub const LOOKBACK_HOURS_MIN: i128 = 1;
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
pub const LOOKBACK_HOURS_MAX: i128 = 744;

/// Whether the published price catalog supports an exact, scoped monthly
/// offer for these container savings quantities. The current catalog has no
/// EKS node-group or ECS service offer, so scalar caller rates are not pricing
/// authority. Keep this decision in the production policy core so both the
/// intake boundary and its Verus witness share the same fact.
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(flux, flux::sig(fn(_check: CheckId) -> bool[false]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
    !result,
))]
pub const fn has_supported_monthly_offer(_check: CheckId) -> bool {
    false
}

/// Whether a numeric observation interval is within the policy's admitted
/// lookback. Missing and out-of-range windows are both unavailable evidence.
#[cfg_attr(flux, flux::sig(fn(hours: Option<i128[@value]>[@present]) -> bool[present && value >= LOOKBACK_HOURS_MIN && value <= LOOKBACK_HOURS_MAX]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
    result == lookback_valid(hours),
))]
pub fn lookback_hours_valid(hours: Option<i128>) -> bool {
    match hours {
        Some(value) => value >= LOOKBACK_HOURS_MIN && value <= LOOKBACK_HOURS_MAX,
        None => false,
    }
}

/// Whether measured EKS node-group utilization crosses the idle signal.
/// Classification separately rejects missing values and invalid percentages.
#[cfg_attr(flux, flux::sig(fn(utilization_pct: i128) -> bool[utilization_pct >= 0 && utilization_pct <= IDLE_UTILIZATION_PCT_MAX]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
    result == (utilization_pct >= 0 && utilization_pct <= IDLE_UTILIZATION_PCT_MAX),
))]
pub fn idle_utilization_is_idle(utilization_pct: i128) -> bool {
    utilization_pct >= 0 && utilization_pct <= IDLE_UTILIZATION_PCT_MAX
}

/// Whether positive requested ECS CPU is below observed average utilization.
/// Classification separately rejects missing and negative measurements.
#[cfg_attr(flux, flux::sig(fn(requested_cpu_units: i128, observed_avg_cpu_utilization_bp: i128) -> bool[requested_cpu_units > 0 && observed_avg_cpu_utilization_bp >= 0 && observed_avg_cpu_utilization_bp < CPU_UTILIZATION_BP_FULL]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
    result == (requested_cpu_units > 0
        && observed_avg_cpu_utilization_bp >= 0
        && observed_avg_cpu_utilization_bp < CPU_UTILIZATION_BP_FULL),
))]
pub fn requested_cpu_is_underutilized(
    requested_cpu_units: i128,
    observed_avg_cpu_utilization_bp: i128,
) -> bool {
    requested_cpu_units > 0
        && observed_avg_cpu_utilization_bp >= 0
        && observed_avg_cpu_utilization_bp < CPU_UTILIZATION_BP_FULL
}

#[cfg(any(inventory_verus, verus_only))]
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

#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
    match result {
        Ok(value) => value as int == nodes as int * rate as int && fits_i128(value as int),
        Err(reason) => reason == NotAssessedReason::ArithmeticOverflow
            && !fits_i128(nodes as int * rate as int),
    },
))]
#[cfg_attr(flux, flux::sig(fn(nodes: i128{nodes >= 0}, rate: i128{rate >= 0}) -> Result<i128{v: v as int == nodes as int * rate as int}, NotAssessedReason>[nodes as int * rate as int <= 170141183460469231731687303715884105727]))]
pub fn idle_node_group_savings(nodes: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    nodes
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// For active evidence, returns floor(requested units * remaining basis points
/// * USD micros per CPU-unit-month / 10,000). Both products are checked.
#[cfg_attr(flux, flux::sig(fn(requested_cpu_units: i128{requested_cpu_units >= 0}, observed_avg_cpu_utilization_bp: i128{observed_avg_cpu_utilization_bp >= 0}, rate_per_cpu_unit_month: i128{rate_per_cpu_unit_month >= 0}) -> Result<i128{v: v as int == (if requested_cpu_units == 0 || observed_avg_cpu_utilization_bp >= 10000 { 0 } else { requested_cpu_units as int * (10000 - observed_avg_cpu_utilization_bp as int) * rate_per_cpu_unit_month as int / 10000 })}, NotAssessedReason>[if requested_cpu_units == 0 || observed_avg_cpu_utilization_bp >= 10000 { true } else { requested_cpu_units as int * (10000 - observed_avg_cpu_utilization_bp as int) <= 170141183460469231731687303715884105727 && requested_cpu_units as int * (10000 - observed_avg_cpu_utilization_bp as int) * rate_per_cpu_unit_month as int <= 170141183460469231731687303715884105727 }]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result =>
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

#[cfg_attr(flux, flux::sig(fn(savings: i128, threshold: i128) -> Classification[if savings > 0 && savings >= threshold { 0 } else { 1 }, savings]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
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

#[cfg_attr(flux, flux::sig(fn(savings: i128, threshold: i128, cleanup_blocked: bool) -> Classification[
    if savings > 0 && savings >= threshold {
        if cleanup_blocked { 3 } else { 0 }
    } else { 1 },
    if savings > 0 && savings >= threshold && cleanup_blocked { 0 } else { savings }
]))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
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

#[cfg_attr(flux, flux::sig(
    fn(
        check: CheckId[@check],
        ev: ContainersEvidence[
            @subject_present, @subject_code,
            @provenance_present, @provenance_code,
            @price_present, @price_code,
            @nodes_present, @nodes,
            @node_cost_present, @node_cost,
            @utilization_present, @utilization,
            @requested_present, @requested,
            @observed_present, @observed,
            @cpu_rate_present, @cpu_rate,
            @lookback_present, @lookback,
            @cleanup_blocked
        ],
        threshold: i128
    ) -> Classification{v:
        (
            !lookback_present
            && (
                (check == 0 && subject_present && subject_code == 0
                    && provenance_present && provenance_code == 0)
                || (check == 1 && subject_present && subject_code == 1
                    && provenance_present && provenance_code == 1)
            )
        ) ==> (v.code == 4 && v.amount == 0)
        && (
            (check == 0
                && subject_present && subject_code == 0
                && provenance_present && provenance_code == 0
                && price_present && price_code == 0
                && lookback_present && lookback >= LOOKBACK_HOURS_MIN
                && lookback <= LOOKBACK_HOURS_MAX
                && utilization_present && utilization >= 0 && utilization <= 100
                && utilization > IDLE_UTILIZATION_PCT_MAX
                && nodes_present && nodes >= 0
                && node_cost_present && node_cost >= 0)
            || (check == 1
                && subject_present && subject_code == 1
                && provenance_present && provenance_code == 1
                && price_present && price_code == 1
                && lookback_present && lookback >= LOOKBACK_HOURS_MIN
                && lookback <= LOOKBACK_HOURS_MAX
                && requested_present && requested >= 0
                && observed_present && observed >= 0
                && cpu_rate_present && cpu_rate >= 0
                && (requested == 0 || observed >= CPU_UTILIZATION_BP_FULL))
        ) ==> (v.code == 2 && v.amount == 0)
    }
))]
/// Classify one subject against one check.  The postconditions are attached to
/// this executable function; there is no spec-side copy of its decision tree.
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result => ensures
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
    if !lookback_hours_valid(Some(hours)) {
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

#[cfg_attr(flux, flux::sig(
    fn(
        ev: ContainersEvidence[
            @subject_present, @subject_code,
            @provenance_present, @provenance_code,
            @price_present, @price_code,
            @nodes_present, @nodes,
            @node_cost_present, @node_cost,
            @utilization_present, @utilization,
            @requested_present, @requested,
            @observed_present, @observed,
            @cpu_rate_present, @cpu_rate,
            @lookback_present, @lookback,
            @cleanup_blocked
        ],
        threshold: i128
    ) -> Classification{v:
        (subject_present && subject_code == 0
            && provenance_present && provenance_code == 0
            && price_present && price_code == 0
            && lookback_present && lookback >= LOOKBACK_HOURS_MIN
            && lookback <= LOOKBACK_HOURS_MAX
            && utilization_present && utilization >= 0 && utilization <= 100
            && utilization > IDLE_UTILIZATION_PCT_MAX
            && nodes_present && nodes >= 0
            && node_cost_present && node_cost >= 0)
        ==> (v.code == 2 && v.amount == 0)
    }
))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result =>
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
    if !idle_utilization_is_idle(utilization) {
        return Classification::NoWaste;
    }
    match idle_node_group_savings(nodes, rate) {
        Ok(savings) => threshold_with_protection(savings, threshold, ev.cleanup_blocked),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg_attr(flux, flux::sig(
    fn(
        ev: ContainersEvidence[
            @subject_present, @subject_code,
            @provenance_present, @provenance_code,
            @price_present, @price_code,
            @nodes_present, @nodes,
            @node_cost_present, @node_cost,
            @utilization_present, @utilization,
            @requested_present, @requested,
            @observed_present, @observed,
            @cpu_rate_present, @cpu_rate,
            @lookback_present, @lookback,
            @cleanup_blocked
        ],
        threshold: i128
    ) -> Classification{v:
        (subject_present && subject_code == 1
            && provenance_present && provenance_code == 1
            && price_present && price_code == 1
            && lookback_present && lookback >= LOOKBACK_HOURS_MIN
            && lookback <= LOOKBACK_HOURS_MAX
            && requested_present && requested >= 0
            && observed_present && observed >= 0
            && cpu_rate_present && cpu_rate >= 0
            && (requested == 0 || observed >= CPU_UTILIZATION_BP_FULL))
        ==> (v.code == 2 && v.amount == 0)
    }
))]
#[cfg_attr(any(inventory_verus, verus_only), verus_verify)]
#[cfg_attr(any(inventory_verus, verus_only), verus_spec(result =>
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
    if !requested_cpu_is_underutilized(requested, observed) {
        return Classification::NoWaste;
    }
    match low_requested_cpu_savings(requested, observed, rate) {
        Ok(savings) => threshold_with_protection(savings, threshold, ev.cleanup_blocked),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

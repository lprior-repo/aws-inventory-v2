#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicySlot {
    ServerlessMinimum = 0,
    ProvisionedIops = 1,
}

impl PolicySlot {
    pub const fn check(self) -> CheckId {
        match self {
            Self::ServerlessMinimum => CheckId::OversizedServerlessMinimum,
            Self::ProvisionedIops => CheckId::ProvisionedIopsHeadroom,
        }
    }

    pub const fn threshold(self) -> i128 {
        match self {
            Self::ServerlessMinimum => 2,
            Self::ProvisionedIops => 2,
        }
    }
}

/// Stable check IDs — one per policy slice. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OversizedServerlessMinimum,
    ProvisionedIopsHeadroom,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl PolicySlot {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ServerlessMinimum => "wrds04.oversized_serverless_minimum",
            Self::ProvisionedIops => "wrds04.provisioned_iops_headroom",
        }
    }

    pub const fn finding_rule_id(self) -> &'static [u8] {
        match self {
            Self::ServerlessMinimum => b"wrds04.oversized_serverless_minimum",
            Self::ProvisionedIops => b"wrds04.provisioned_iops_headroom",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    pub const fn slot(self) -> PolicySlot {
        match self {
            Self::OversizedServerlessMinimum => PolicySlot::ServerlessMinimum,
            Self::ProvisionedIopsHeadroom => PolicySlot::ProvisionedIops,
        }
    }
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::OversizedServerlessMinimum => "wrds04.oversized_serverless_minimum",
            Self::ProvisionedIopsHeadroom => "wrds04.provisioned_iops_headroom",
        }
    }
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            Self::OversizedServerlessMinimum => b"wrds04.oversized_serverless_minimum",
            Self::ProvisionedIopsHeadroom => b"wrds04.provisioned_iops_headroom",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub struct PolicyRule {
    pub slot: PolicySlot,
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: i128,
    pub lookback_hours: i128,
    pub exclusion: &'static str,
    pub remediation: &'static str,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) const SERVERLESS_POLICY_RULE: PolicyRule = PolicyRule {
    slot: PolicySlot::ServerlessMinimum,
    check: PolicySlot::ServerlessMinimum.check(),
    eligible_kind: "AWS::RDS::DBCluster",
    aws_source: "rds:DescribeDBClusters+cloudwatch:GetMetricData",
    units: "ACU-Hr",
    signal: "configured minimum ACU exceeds twice observed average ACU",
    threshold: PolicySlot::ServerlessMinimum.threshold(),
    lookback_hours: 744,
    exclusion: "protection or retention duty observed for the cluster",
    remediation: "lower the Aurora Serverless minimum ACU capacity toward twice observed utilization",
};

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) const PROVISIONED_IOPS_POLICY_RULE: PolicyRule = PolicyRule {
    slot: PolicySlot::ProvisionedIops,
    check: PolicySlot::ProvisionedIops.check(),
    eligible_kind: "AWS::RDS::DBInstance",
    aws_source: "rds:DescribeDBInstances+cloudwatch:GetMetricData",
    units: "IOPS-Mo",
    signal: "provisioned IOPS exceeds twice observed peak IOPS",
    threshold: PolicySlot::ProvisionedIops.threshold(),
    lookback_hours: 744,
    exclusion: "protection or retention duty observed for the instance",
    remediation: "reduce provisioned IOPS toward twice observed peak utilization",
};

/// Eligible deployed kind per check. The serverless minimum applies to Aurora
/// Serverless clusters; provisioned IOPS headroom applies to instances on
/// provisioned storage.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadKind {
    ServerlessCluster,
    ProvisionedInstance,
}

impl WorkloadKind {
    pub const fn indexed(self) -> &'static str {
        match self {
            Self::ServerlessCluster => "AWS::RDS::DBCluster",
            Self::ProvisionedInstance => "AWS::RDS::DBInstance",
        }
    }
}

/// Per-workload evidence. Absence means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkloadEvidence {
    pub workload_kind: WorkloadKind,
    /// Serverless: observed average ACU over the lookback.
    /// IOPS: observed peak provisioned-IOPS utilization over the lookback.
    pub observed_utilization: Option<i128>,
    pub lookback_hours: Option<i128>,
    /// Serverless: configured minimum ACU capacity.
    /// IOPS: provisioned IOPS the resource is charged for.
    pub configured_capacity: Option<i128>,
    /// Protection or retention duty observed for the subject.
    pub protected_duty: bool,
    /// Deployed-identity digest binding the priced component to the subject.
    pub deployed_resource_digest: Option<[u8; 32]>,
    /// Identity of the exact observation that supplied these metrics. This is
    /// checked at the consuming boundary against the current finding; the pure
    /// classifier deliberately remains independent of report provenance.
    #[cfg(not(inventory_verus))]
    pub observation_evidence_reference: Option<[u8; 32]>,
    /// Observation timestamp paired with `observation_evidence_reference`.
    #[cfg(not(inventory_verus))]
    pub observed_at_ms: Option<u64>,
}

/// Resolved USD microdollars per usage unit. A consumer must retain its exact
/// quote binding; an unbound rate remains useful only to the pure classifier.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsRate {
    pub usd_micros_per_unit: Option<i128>,
    #[cfg(not(inventory_verus))]
    pub(crate) binding: Option<RateBinding>,
}

/// Price evidence and identities that authorized a rate for one live finding.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RateBinding {
    pub(crate) check: CheckId,
    pub(crate) resource_digest: [u8; 32],
    pub(crate) stable_id: [u8; 32],
    pub(crate) evidence_reference: [u8; 32],
    pub(crate) period: u64,
    pub(crate) region_digest: [u8; 32],
    pub(crate) sku_digest: [u8; 32],
    pub(crate) dimension_digest: [u8; 32],
    pub(crate) effective_date: crate::prices::p01::PriceDate,
    pub(crate) source_date: crate::prices::p01::PriceDate,
    pub(crate) currency: crate::prices::p01::Currency,
    pub(crate) source_region_digest: [u8; 32],
    pub(crate) source_partition: inventory_fleet_core::Partition,
    pub(crate) source_sha256: [u8; 32],
    pub(crate) exact_amount_scaled: i128,
    pub(crate) unit_price: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl SavingsRate {
    /// Construct an unbound rate for pure classification only.
    pub const fn unbound(usd_micros_per_unit: Option<i128>) -> Self {
        Self {
            usd_micros_per_unit,
            #[cfg(not(inventory_verus))]
            binding: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingUtilization,
    MissingLookbackHours,
    MissingConfiguredCapacity,
    InvalidQuantity,
    MissingSavingsRate,
    ArithmeticOverflow,
    MissingDeployedIdentity,
    MissingRateBinding,
    MissingAwsSource,
    MissingDependencyScope,
    MissingObservationBinding,
    StaleObservationBinding,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Hygiene finding with a proven priced excess component.
    Priced {
        excess_units: i128,
        monthly_savings: i128,
    },
    /// Configured capacity does not exceed the threshold-adjusted utilization.
    BelowThreshold {
        headroom_units: i128,
    },
    /// Protection or retention duty blocks cleanup guidance.
    Protected,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// Utilization is a nonnegative observed quantity over the exact policy lookback; the check
/// requires positive lookback duration but does not invent a physical capacity bound.

#[cfg(inventory_verus)]
verus! {

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid_spec(e: WorkloadEvidence) -> bool {
    opt_nonneg_spec(e.observed_utilization)
        && opt_nonneg_spec(e.lookback_hours)
        && opt_nonneg_spec(e.configured_capacity)
}

pub open spec fn eligible_spec(kind: WorkloadKind, check: CheckId) -> bool {
    match check {
        CheckId::OversizedServerlessMinimum => kind == WorkloadKind::ServerlessCluster,
        CheckId::ProvisionedIopsHeadroom => kind == WorkloadKind::ProvisionedInstance,
    }
}

pub open spec fn resolved_rate_spec(rate: SavingsRate) -> Option<i128> {
    match rate.usd_micros_per_unit {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

pub open spec fn utilization_within_interval_spec(_observed: i128, lookback_hours: i128) -> bool {
    lookback_hours > 0
}

/// Reducible units are configured capacity beyond the threshold-adjusted
/// observed requirement; high utilization is never priced as savings.
pub open spec fn excess_units_spec(observed: i128, configured: i128, threshold: i128) -> Option<i128> {
    configured.checked_sub(observed.checked_mul(threshold)?)
}

/// Split capacity headroom at zero, modeling overflow as not assessed.
pub open spec fn threshold_split_spec(
    observed: i128,
    configured: i128,
    threshold: i128,
) -> (units: (i128, Classification)) {
    match observed.checked_mul(threshold) {
        None => (0, Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)),
        Some(required) => match configured.checked_sub(required) {
            None => (0, Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)),
            Some(headroom) => if headroom > 0 {
                (headroom, Classification::Priced {
                    excess_units: headroom,
                    monthly_savings: headroom,
                })
            } else {
                (headroom, Classification::BelowThreshold { headroom_units: headroom })
            }
        }
    }
}

pub open spec fn either_side_spec(observed: i128, configured: i128, threshold: i128) -> bool {
    let (units, classification) = threshold_split_spec(observed, configured, threshold);
    match classification {
        Classification::Priced { excess_units, .. } => {
            excess_units > 0 && units == excess_units
        }
        Classification::BelowThreshold { headroom_units } => {
            headroom_units <= 0 && units == headroom_units
        }
        _ => false,
    }
}

#[verifier::opaque]
pub open spec fn checked_excess_spec(observed: i128, configured: i128, threshold: i128) -> Option<i128> {
    excess_units_spec(observed, configured, threshold)
}

#[verifier::opaque]
pub open spec fn checked_savings_spec(units: i128, rate: i128) -> Option<i128> {
    units.checked_mul(rate)
}

pub open spec fn classify_spec(
    check: CheckId,
    e: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !eligible_spec(e.workload_kind, check) {
        Classification::NotEligible
    } else if e.protected_duty {
        Classification::Protected
    } else if threshold <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match e.lookback_hours {
            None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
            Some(lookback) => match e.configured_capacity {
                None => {
                    Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity)
                }
                Some(configured) => match e.observed_utilization {
                    None => Classification::NotAssessed(NotAssessedReason::MissingUtilization),
                    Some(observed) => {
                        if configured == 0
                            || !utilization_within_interval_spec(observed, lookback)
                        {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else {
                            match checked_excess_spec(observed, configured, threshold) {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::ArithmeticOverflow,
                                ),
                                Some(units) => {
                                    if units <= 0 {
                                        Classification::BelowThreshold {
                                            headroom_units: units,
                                        }
                                    } else {
                                        match resolved_rate_spec(rate) {
                                            None => Classification::NotAssessed(
                                                NotAssessedReason::MissingSavingsRate,
                                            ),
                                            Some(pricing) => {
                                                match checked_savings_spec(units, pricing) {
                                                    None => Classification::NotAssessed(
                                                        NotAssessedReason::ArithmeticOverflow,
                                                    ),
                                                    Some(savings) => {
                                                        Classification::Priced {
                                                            excess_units: units,
                                                            monthly_savings: savings,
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
                },
            },
        }
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
pub(super) fn quantities_are_invalid(e: WorkloadEvidence) -> bool {
    matches!(e.observed_utilization, Some(value) if value < 0)
        || matches!(e.lookback_hours, Some(value) if value < 0)
        || matches!(e.configured_capacity, Some(value) if value < 0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(rate),
))]
fn resolved_rate(rate: SavingsRate) -> Option<i128> {
    match rate.usd_micros_per_unit {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (lookback_hours > 0),
))]
fn utilization_within_interval(_observed: i128, lookback_hours: i128) -> bool {
    lookback_hours > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == excess_units_spec(observed, configured, threshold),
))]
fn checked_excess(observed: i128, configured: i128, threshold: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_excess_spec); }
    let required = observed.checked_mul(threshold)?;
    configured.checked_sub(required)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_savings_spec(units, rate),
))]
fn checked_savings(units: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_savings_spec); }
    units.checked_mul(rate)
}

fn eligible(kind: WorkloadKind, check: CheckId) -> bool {
    match check {
        CheckId::OversizedServerlessMinimum => kind == WorkloadKind::ServerlessCluster,
        CheckId::ProvisionedIopsHeadroom => kind == WorkloadKind::ProvisionedInstance,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rate, threshold),
))]
pub fn classify(
    check: CheckId,
    e: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    if quantities_are_invalid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !eligible(e.workload_kind, check) {
        return Classification::NotEligible;
    }
    if e.protected_duty {
        return Classification::Protected;
    }
    if threshold <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(lookback) = e.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    };
    let Some(configured) = e.configured_capacity else {
        return Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity);
    };
    let Some(observed) = e.observed_utilization else {
        return Classification::NotAssessed(NotAssessedReason::MissingUtilization);
    };
    if configured == 0 || !utilization_within_interval(observed, lookback) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(units) = checked_excess(observed, configured, threshold) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if units <= 0 {
        return Classification::BelowThreshold {
            headroom_units: units,
        };
    }
    let Some(pricing) = resolved_rate(rate) else {
        return Classification::NotAssessed(NotAssessedReason::MissingSavingsRate);
    };
    let Some(savings) = checked_savings(units, pricing) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    Classification::Priced {
        excess_units: units,
        monthly_savings: savings,
    }
}

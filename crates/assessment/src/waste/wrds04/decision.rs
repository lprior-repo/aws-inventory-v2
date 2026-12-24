#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "flux_core.rs"]
pub(super) mod flux_core;

#[cfg(not(inventory_verus))]
pub(crate) use flux_core::monthly_micros_unit_price;
pub use flux_core::{CheckId, WorkloadKind};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicySlot {
    #[cfg_attr(flux, flux::variant(PolicySlot[0]))]
    ServerlessMinimum = 0,
    #[cfg_attr(flux, flux::variant(PolicySlot[1]))]
    ProvisionedIops = 1,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationAggregation {
    Average,
    Peak,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkloadEvidence {
    pub workload_kind: WorkloadKind,
    pub observed_utilization: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub configured_capacity: Option<i128>,
    pub protected_duty: bool,
    pub deployed_resource_digest: Option<[u8; 32]>,
    #[cfg(not(inventory_verus))]
    pub observation_evidence_reference: Option<[u8; 32]>,
    #[cfg(not(inventory_verus))]
    pub observed_at_ms: Option<u64>,
    #[cfg(not(inventory_verus))]
    pub observation_interval_start_ms: Option<u64>,
    #[cfg(not(inventory_verus))]
    pub observation_interval_end_ms: Option<u64>,
    #[cfg(not(inventory_verus))]
    pub observation_aggregation: Option<ObservationAggregation>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsRate {
    pub usd_micros_per_unit: Option<i128>,
    #[cfg(not(inventory_verus))]
    pub(crate) binding: Option<RateBinding>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl SavingsRate {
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
    UnboundWorkloadEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced {
        excess_units: i128,
        monthly_savings: i128,
    },
    BelowThreshold {
        headroom_units: i128,
    },
    Protected,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl PolicySlot {
    pub const fn check(self) -> CheckId {
        match self {
            Self::ServerlessMinimum => CheckId::OversizedServerlessMinimum,
            Self::ProvisionedIops => CheckId::ProvisionedIopsHeadroom,
        }
    }

    pub const fn threshold(self) -> i128 {
        match self {
            Self::ServerlessMinimum => {
                flux_core::policy_threshold(CheckId::OversizedServerlessMinimum)
            }
            Self::ProvisionedIops => flux_core::policy_threshold(CheckId::ProvisionedIopsHeadroom),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ServerlessMinimum => "rds.oversized_serverless_minimum",
            Self::ProvisionedIops => "rds.provisioned_iops_headroom",
        }
    }

    pub const fn finding_rule_id(self) -> &'static [u8] {
        match self {
            Self::ServerlessMinimum => b"rds.oversized_serverless_minimum",
            Self::ProvisionedIops => b"rds.provisioned_iops_headroom",
        }
    }
}

#[cfg(not(inventory_verus))]
impl PolicySlot {
    pub const fn policy_rule(self) -> &'static PolicyRule {
        match self {
            Self::ServerlessMinimum => &SERVERLESS_POLICY_RULE,
            Self::ProvisionedIops => &PROVISIONED_IOPS_POLICY_RULE,
        }
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn slot(self) -> PolicySlot {
        match self {
            Self::OversizedServerlessMinimum => PolicySlot::ServerlessMinimum,
            Self::ProvisionedIopsHeadroom => PolicySlot::ProvisionedIops,
        }
    }
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::OversizedServerlessMinimum => "rds.oversized_serverless_minimum",
            Self::ProvisionedIopsHeadroom => "rds.provisioned_iops_headroom",
        }
    }
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            Self::OversizedServerlessMinimum => b"rds.oversized_serverless_minimum",
            Self::ProvisionedIopsHeadroom => b"rds.provisioned_iops_headroom",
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
pub const SERVERLESS_POLICY_RULE: PolicyRule = PolicyRule {
    slot: PolicySlot::ServerlessMinimum,
    check: CheckId::OversizedServerlessMinimum,
    eligible_kind: "AWS::RDS::DBCluster",
    aws_source: "rds:DescribeDBClusters+cloudwatch:GetMetricData",
    units: "ACU-Hr",
    signal: "configured minimum 16 ACU exceeds max(4 ACU, ceil(1.25 times 30-day p95 ACU-tenths / 10))",
    threshold: 16,
    lookback_hours: 720,
    exclusion: "configured ACU floor, failover and burst headroom",
    remediation: "owner load-tests the proposed Aurora Serverless minimum change",
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const PROVISIONED_IOPS_POLICY_RULE: PolicyRule = PolicyRule {
    slot: PolicySlot::ProvisionedIops,
    check: CheckId::ProvisionedIopsHeadroom,
    eligible_kind: "AWS::RDS::DBInstance",
    aws_source: "rds:DescribeDBInstances+cloudwatch:GetMetricData",
    units: "IOPS-Mo",
    signal: "provisioned 10,000 IOPS exceeds ceil(1.25 times 30-day p95 IOPS)",
    threshold: 10_000,
    lookback_hours: 720,
    exclusion: "latency and IOPS floor",
    remediation: "owner tests the workload after provisioned IOPS adjustment",
};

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

pub open spec fn observation_binding_error_spec(
    expected_reference: [u8; 32],
    evidence_reference: Option<[u8; 32]>,
    provenance_observed_at_ms: u64,
    envelope_observed_at_ms: u64,
    evidence_observed_at_ms: Option<u64>,
) -> Option<NotAssessedReason> {
    match (evidence_reference, evidence_observed_at_ms) {
        (None, _) | (_, None) => Some(NotAssessedReason::MissingObservationBinding),
        (Some(reference), Some(timestamp))
            if reference != expected_reference
                || timestamp != provenance_observed_at_ms
                || timestamp != envelope_observed_at_ms =>
        {
            Some(NotAssessedReason::StaleObservationBinding)
        }
        _ => None,
    }
}
pub open spec fn observation_window_error_spec(
    check: CheckId,
    lookback_hours: Option<i128>,
    start_ms: Option<u64>,
    end_ms: Option<u64>,
    observed_at_ms: Option<u64>,
    aggregation: Option<ObservationAggregation>,
) -> Option<NotAssessedReason> {
    let required_aggregation = match check {
        CheckId::OversizedServerlessMinimum => ObservationAggregation::Peak,
        CheckId::ProvisionedIopsHeadroom => ObservationAggregation::Peak,
    };
    match (lookback_hours, start_ms, end_ms, observed_at_ms, aggregation) {
        (None, _, _, _, _) => Some(NotAssessedReason::MissingLookbackHours),
        (_, None, _, _, _) | (_, _, None, _, _) | (_, _, _, None, _) | (_, _, _, _, None) => {
            Some(NotAssessedReason::MissingObservationBinding)
        }
        (Some(hours), Some(start), Some(end), Some(observed_at), Some(actual_aggregation))
            if hours != 720 || start >= end || end != observed_at
                || end as int - start as int != 2_592_000_000
                || actual_aggregation != required_aggregation =>
        {
            Some(NotAssessedReason::StaleObservationBinding)
        }
        _ => None,
    }
}
pub open spec fn classify_with_observation_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
    expected_reference: [u8; 32],
    evidence_reference: Option<[u8; 32]>,
    provenance_observed_at_ms: u64,
    envelope_observed_at_ms: u64,
    evidence_observed_at_ms: Option<u64>,
    start_ms: Option<u64>,
    end_ms: Option<u64>,
    aggregation: Option<ObservationAggregation>,
) -> Classification {
    match observation_binding_error_spec(
        expected_reference,
        evidence_reference,
        provenance_observed_at_ms,
        envelope_observed_at_ms,
        evidence_observed_at_ms,
    ) {
        Some(reason) => Classification::NotAssessed(reason),
        None => match observation_window_error_spec(
            check,
            evidence.lookback_hours,
            start_ms,
            end_ms,
            evidence_observed_at_ms,
            aggregation,
        ) {
            Some(reason) => Classification::NotAssessed(reason),
            None => policy_classify_spec(check, evidence, rate),
        },
    }
}

pub open spec fn eligible_spec(kind: WorkloadKind, check: CheckId) -> bool {
    match check {
        CheckId::OversizedServerlessMinimum => kind == WorkloadKind::ServerlessCluster,
        CheckId::ProvisionedIopsHeadroom => kind == WorkloadKind::ProvisionedInstance,
    }
}

pub open spec fn resolved_rate_spec(rate: SavingsRate) -> Option<i128> {
    match rate.usd_micros_per_unit {
        Some(r) if r > 0 => Some(r),
        _ => None,
    }
}

pub open spec fn utilization_within_interval_spec(_observed: i128, lookback_hours: i128) -> bool {
    lookback_hours > 0
}

pub open spec fn lookback_error_spec(
    lookback_hours: Option<i128>,
    required_hours: i128,
) -> Option<NotAssessedReason> {
    match lookback_hours {
        None => Some(NotAssessedReason::MissingLookbackHours),
        Some(hours) if hours != required_hours => Some(NotAssessedReason::InvalidQuantity),
        Some(_) => None,
    }
}
pub open spec fn policy_classify_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
) -> Classification {
    let (lookback, threshold) = match check {
        CheckId::OversizedServerlessMinimum => (
            SERVERLESS_POLICY_RULE.lookback_hours,
            SERVERLESS_POLICY_RULE.threshold,
        ),
        CheckId::ProvisionedIopsHeadroom => (
            PROVISIONED_IOPS_POLICY_RULE.lookback_hours,
            PROVISIONED_IOPS_POLICY_RULE.threshold,
        ),
    };
    match lookback_error_spec(evidence.lookback_hours, lookback) {
        Some(reason) => Classification::NotAssessed(reason),
        None => classify_spec(check, evidence, rate, threshold),
    }
}

pub open spec fn excess_units_spec(check: CheckId, observed: i128, configured: i128, threshold: i128) -> Option<i128> {
    checked_excess_spec(check, observed, configured, threshold)
}

pub open spec fn checked_product_spec(left: i128, right: i128) -> Option<i128> {
    if i128::MIN as int <= left as int * right as int && left as int * right as int <= i128::MAX as int {
        Some((left as int * right as int) as i128)
    } else {
        None
    }
}

pub open spec fn checked_difference_spec(left: i128, right: i128) -> Option<i128> {
    if i128::MIN as int <= left as int - right as int && left as int - right as int <= i128::MAX as int {
        Some((left as int - right as int) as i128)
    } else {
        None
    }
}

pub open spec fn threshold_split_spec(
    check: CheckId,
    observed: i128,
    configured: i128,
    threshold: i128,
) -> (units: (i128, Classification)) {
    match checked_excess_spec(check, observed, configured, threshold) {
        None => (0, Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)),
        Some(headroom) => if headroom > 0 {
            (headroom, Classification::Priced { excess_units: headroom, monthly_savings: headroom })
        } else {
            (headroom, Classification::BelowThreshold { headroom_units: headroom })
        }
    }
}

pub open spec fn either_side_spec(check: CheckId, observed: i128, configured: i128, threshold: i128) -> bool {
    let (units, classification) = threshold_split_spec(check, observed, configured, threshold);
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

pub open spec fn policy_threshold_spec(check: CheckId) -> i128 {
    match check {
        CheckId::OversizedServerlessMinimum => 16,
        CheckId::ProvisionedIopsHeadroom => 10_000,
    }
}

pub open spec fn checked_excess_spec(check: CheckId, observed: i128, configured: i128, target: i128) -> Option<i128> {
    if observed < 0 || target != policy_threshold_spec(check) || configured != target {
        None
    } else {
        match check {
            CheckId::OversizedServerlessMinimum => {
                let rounded = if observed % 8 == 0 { observed / 8 } else { observed / 8 + 1 };
                let required = if rounded < 4 { 4 } else { rounded };
                match checked_difference_spec(target, required as i128) {
                    None => None,
                    Some(value) => Some(if value > 0 { value } else { 0 }),
                }
            }
            CheckId::ProvisionedIopsHeadroom => match checked_product_spec(observed, 5) {
                None => None,
                Some(scaled) => {
                    let required = if scaled % 4 == 0 { scaled / 4 } else { scaled / 4 + 1 };
                    match checked_difference_spec(target, required as i128) {
                        None => None,
                        Some(value) => Some(if value > 0 { value } else { 0 }),
                    }
                }
            },
        }
    }
}

pub open spec fn checked_savings_spec(units: i128, rate: i128) -> Option<i128> {
    checked_product_spec(units, rate)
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
    } else if threshold != policy_threshold_spec(check) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match e.lookback_hours {
            None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
            Some(lookback) => match e.configured_capacity {
                None => Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity),
                Some(configured) => match e.observed_utilization {
                    None => Classification::NotAssessed(NotAssessedReason::MissingUtilization),
                    Some(observed) => {
                        if configured != threshold
                            || !utilization_within_interval_spec(observed, lookback)
                        {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else {
                            match checked_excess_spec(check, observed, configured, threshold) {
                                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                Some(units) => {
                                    if units <= 0 {
                                        Classification::BelowThreshold { headroom_units: units }
                                    } else {
                                        match resolved_rate_spec(rate) {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
                                            Some(pricing) => match checked_savings_spec(units, pricing) {
                                                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                                Some(savings) => Classification::Priced {
                                                    excess_units: units,
                                                    monthly_savings: savings,
                                                },
                                            },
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

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_binding_error_spec(
        expected_reference,
        evidence_reference,
        provenance_observed_at_ms,
        envelope_observed_at_ms,
        evidence_observed_at_ms,
    ),
))]
pub(crate) fn observation_binding_error(
    expected_reference: [u8; 32],
    evidence_reference: Option<[u8; 32]>,
    provenance_observed_at_ms: u64,
    envelope_observed_at_ms: u64,
    evidence_observed_at_ms: Option<u64>,
) -> Option<NotAssessedReason> {
    match (evidence_reference, evidence_observed_at_ms) {
        (None, _) | (_, None) => Some(NotAssessedReason::MissingObservationBinding),
        (Some(reference), Some(timestamp))
            if reference != expected_reference
                || timestamp != provenance_observed_at_ms
                || timestamp != envelope_observed_at_ms =>
        {
            Some(NotAssessedReason::StaleObservationBinding)
        }
        _ => None,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_window_error_spec(
        check,
        lookback_hours,
        start_ms,
        end_ms,
        observed_at_ms,
        aggregation,
    ),
))]
pub(crate) fn observation_window_error(
    check: CheckId,
    lookback_hours: Option<i128>,
    start_ms: Option<u64>,
    end_ms: Option<u64>,
    observed_at_ms: Option<u64>,
    aggregation: Option<ObservationAggregation>,
) -> Option<NotAssessedReason> {
    let required_aggregation = match check {
        CheckId::OversizedServerlessMinimum => ObservationAggregation::Peak,
        CheckId::ProvisionedIopsHeadroom => ObservationAggregation::Peak,
    };
    let (Some(hours), Some(start), Some(end), Some(observed), Some(actual_aggregation)) = (
        lookback_hours,
        start_ms,
        end_ms,
        observed_at_ms,
        aggregation,
    ) else {
        return if lookback_hours.is_none() {
            Some(NotAssessedReason::MissingLookbackHours)
        } else {
            Some(NotAssessedReason::MissingObservationBinding)
        };
    };
    if hours != 720
        || start >= end
        || end != observed
        || end.checked_sub(start) != Some(2_592_000_000)
        || actual_aggregation != required_aggregation
    {
        return Some(NotAssessedReason::StaleObservationBinding);
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct ObservationBinding {
    pub expected_reference: [u8; 32],
    pub evidence_reference: Option<[u8; 32]>,
    pub provenance_observed_at_ms: u64,
    pub envelope_observed_at_ms: u64,
    pub evidence_observed_at_ms: Option<u64>,
    pub start_ms: Option<u64>,
    pub end_ms: Option<u64>,
    pub aggregation: Option<ObservationAggregation>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_with_observation_spec(
        check,
        evidence,
        rate,
        binding.expected_reference,
        binding.evidence_reference,
        binding.provenance_observed_at_ms,
        binding.envelope_observed_at_ms,
        binding.evidence_observed_at_ms,
        binding.start_ms,
        binding.end_ms,
        binding.aggregation,
    ),
))]
pub(crate) fn classify_with_observation(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
    binding: ObservationBinding,
) -> Classification {
    let ObservationBinding {
        expected_reference,
        evidence_reference,
        provenance_observed_at_ms,
        envelope_observed_at_ms,
        evidence_observed_at_ms,
        start_ms,
        end_ms,
        aggregation,
    } = binding;
    if let Some(reason) = observation_binding_error(
        expected_reference,
        evidence_reference,
        provenance_observed_at_ms,
        envelope_observed_at_ms,
        evidence_observed_at_ms,
    ) {
        return Classification::NotAssessed(reason);
    }
    if let Some(reason) = observation_window_error(
        check,
        evidence.lookback_hours,
        start_ms,
        end_ms,
        evidence_observed_at_ms,
        aggregation,
    ) {
        return Classification::NotAssessed(reason);
    }
    classify_with_policy_lookback(check, evidence, rate)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: WorkloadEvidence) -> bool {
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
        Some(r) if r > 0 => Some(r),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (lookback_hours > 0),
))]
pub fn utilization_within_interval(_observed: i128, lookback_hours: i128) -> bool {
    lookback_hours > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == lookback_error_spec(lookback_hours, required_hours),
))]
pub(crate) fn lookback_error(
    lookback_hours: Option<i128>,
    required_hours: i128,
) -> Option<NotAssessedReason> {
    match lookback_hours {
        None => Some(NotAssessedReason::MissingLookbackHours),
        Some(hours) if hours != required_hours => Some(NotAssessedReason::InvalidQuantity),
        Some(_) => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == policy_classify_spec(check, evidence, rate),
))]
pub(super) fn classify_with_policy_lookback(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
) -> Classification {
    let rule = match check {
        CheckId::OversizedServerlessMinimum => SERVERLESS_POLICY_RULE,
        CheckId::ProvisionedIopsHeadroom => PROVISIONED_IOPS_POLICY_RULE,
    };
    if let Some(reason) = lookback_error(evidence.lookback_hours, rule.lookback_hours) {
        return Classification::NotAssessed(reason);
    }
    classify(check, evidence, rate, rule.threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == excess_units_spec(check, observed, configured, target),
))]
pub fn checked_excess(
    check: CheckId,
    observed: i128,
    configured: i128,
    target: i128,
) -> Option<i128> {
    flux_core::checked_excess(check, observed, configured, target)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_savings_spec(units, rate),
))]
pub fn checked_savings(units: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_savings_spec); }
    flux_core::checked_savings(units, rate)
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
    if !flux_core::eligible(e.workload_kind, check) {
        return Classification::NotEligible;
    }
    if e.protected_duty {
        return Classification::Protected;
    }
    if threshold != flux_core::policy_threshold(check) {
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
    if configured <= 0
        || configured != threshold
        || !utilization_within_interval(observed, lookback)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(units) = flux_core::checked_excess(check, observed, configured, threshold) else {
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

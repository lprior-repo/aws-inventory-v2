#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per policy slice. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    GpuInferenceHeadroom,
    IdleAsyncEndpoint,
}

/// Reviewable, deterministic policy contract for each stable WML04 check.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDescriptor {
    pub id: CheckId,
    pub eligible_kind: WorkloadKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// The sole table for the independent ML waste policies.
pub const POLICY_TABLE: [PolicyDescriptor; 2] = [
    PolicyDescriptor {
        id: CheckId::GpuInferenceHeadroom,
        eligible_kind: WorkloadKind::GpuInference,
        aws_source: "CloudWatch GPU utilization and invocation observations; validated EC2 On-Demand offer",
        units: "utilization percent, requests, instance-hours, USD microdollars per hour",
        signal: "Observed GPU headroom over the evidenced interval, priced only at the identical idle-hour quantity",
        threshold: "Positive idle-hours × bound hourly rate >= caller's USD-microdollar savings threshold",
        lookback: "Required complete lookback_hours shared by utilization observations and quote quantity",
        exclusions: "Missing telemetry, interval, deployed/instance identity or rate binding; invalid quantities and overflow are not assessed",
        remediation: "Review GPU instance sizing or workload placement; hygiene evidence alone is not a billing claim",
    },
    PolicyDescriptor {
        id: CheckId::IdleAsyncEndpoint,
        eligible_kind: WorkloadKind::AsyncEndpoint,
        aws_source: "CloudWatch SageMaker endpoint Invocations and metered endpoint-hours; validated SageMaker rate required",
        units: "invocations, endpoint-hours, USD microdollars per endpoint-hour",
        signal: "Zero observed invocations and positive evidenced endpoint-hours over the same interval",
        threshold: "Positive endpoint-hours × bound hourly rate >= caller's USD-microdollar savings threshold",
        lookback: "Required complete lookback_hours shared by invocation observations and endpoint-hours; endpoint-hours cannot exceed it",
        exclusions: "Active endpoint, retention protection, missing observation window, deployed identity or SageMaker-specific rate binding",
        remediation: "Review endpoint scaling or decommissioning with its owner; never infer billing or delete automatically",
    },
];

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::GpuInferenceHeadroom => "wml04.gpu_inference_headroom"@,
            CheckId::IdleAsyncEndpoint => "wml04.idle_async_endpoint"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::GpuInferenceHeadroom => "wml04.gpu_inference_headroom",
            CheckId::IdleAsyncEndpoint => "wml04.idle_async_endpoint",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::GpuInferenceHeadroom => b"wml04.gpu_inference_headroom",
            CheckId::IdleAsyncEndpoint => b"wml04.idle_async_endpoint",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadKind {
    /// GPU inference workload: eligible only for the headroom check.
    GpuInference,
    /// Async (serverless / provisioned-concurrency) inference workload:
    /// eligible only for the idle-endpoint check.
    AsyncEndpoint,
    /// Anything else: eligible for neither check.
    Other,
}

/// Per-workload evidence. Absence means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkloadEvidence {
    pub workload_kind: WorkloadKind,
    /// Invocations observed over the lookback window (requests).
    pub observed_invocations: Option<i128>,
    /// Lookback window length (hours).
    pub lookback_hours: Option<i128>,
    /// GPU inference only: GPU utilization percent observations present.
    pub gpu_utilization_observed: bool,
    /// GPU inference only: peak observed GPU utilization percent.
    pub peak_gpu_utilization_percent: Option<i128>,
    /// GPU inference only: minimum observed GPU utilization percent.
    pub min_gpu_utilization_percent: Option<i128>,
    /// Async endpoint only: valid CloudWatch invocation count observation
    /// covers the same complete lookback interval as metered endpoint-hours.
    pub endpoint_invocations_observed: bool,
    /// Async endpoint only: metered endpoint-hours over the window.
    pub endpoint_hours: Option<i128>,
    /// Async endpoint only: retention/protection blocks cleanup guidance.
    pub retention_protection: bool,
    /// Bound instance type digest of the deployed resource, when available.
    /// Required for the EC2 GPU quote path; endpoint pricing requires its own
    /// SageMaker rate binding at the consumer boundary.
    pub instance_type_digest: Option<[u8; 32]>,
    /// Deployed resource identity digest.
    pub deployed_resource_digest: Option<[u8; 32]>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RateBinding {
    pub resource_digest: [u8; 32],
    pub stable_id: [u8; 32],
    pub evidence_reference: [u8; 32],
    pub period: u64,
    pub region_digest: [u8; 32],
    pub sku_digest: [u8; 32],
    pub effective_date: crate::prices::p01::PriceDate,
    pub currency: crate::prices::p01::Currency,
    pub source_region_digest: [u8; 32],
    pub source_partition: inventory_fleet_core::Partition,
    pub source_date: crate::prices::p01::PriceDate,
    pub source_sha256: [u8; 32],
    pub quantity_scaled: i128,
    pub instance_type_digest: [u8; 32],
    pub usd_scaled_per_hour: i128,
}

/// Resolved on-demand USD rate in 10^-10 USD per hour. `None` means the quote
/// was not resolved; a hygiene flag never claims billing on its own.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnDemandRate {
    pub usd_scaled_per_hour: Option<i128>,
    #[cfg(not(inventory_verus))]
    pub(super) binding: Option<RateBinding>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl OnDemandRate {
    /// Construct an unbound rate for pure classification only. The consuming
    /// report boundary rejects it for priced publication.
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == unbound_rate_spec(usd_scaled_per_hour),
    ))]
    pub const fn unbound(usd_scaled_per_hour: Option<i128>) -> Self {
        OnDemandRate {
            usd_scaled_per_hour,
            #[cfg(not(inventory_verus))]
            binding: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingInvocations,
    MissingLookbackHours,
    MissingGpuUtilization,
    MissingEndpointObservation,
    MissingEndpointHours,
    MissingRateBinding,
    InvalidQuantity,
    MissingOnDemandRate,
    ArithmeticOverflow,
    MissingInstanceType,
    MissingDeployedIdentity,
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

pub open spec fn unbound_rate_spec(usd_scaled_per_hour: Option<i128>) -> OnDemandRate {
    OnDemandRate { usd_scaled_per_hour }
}

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid_spec(e: WorkloadEvidence) -> bool {
    opt_nonneg_spec(e.observed_invocations) && opt_nonneg_spec(e.lookback_hours) && opt_nonneg_spec(
        e.endpoint_hours,
    ) && opt_nonneg_spec(e.peak_gpu_utilization_percent) && opt_nonneg_spec(
        e.min_gpu_utilization_percent,
    ) && match (e.endpoint_hours, e.lookback_hours) {
        (Some(hours), Some(lookback)) => hours <= lookback,
        (None, _) | (_, None) => true,
    } && match (e.peak_gpu_utilization_percent, e.min_gpu_utilization_percent) {
        (Some(peak), Some(min)) => min <= peak,
        (None, _) | (_, None) => true,
    }
}

pub open spec fn resolved_rate_spec(rate: OnDemandRate) -> Option<i128> {
    match rate.usd_scaled_per_hour {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

pub open spec fn truncated_micros_spec(raw: int) -> int {
    if raw >= 0int {
        raw / 10_000int
    } else {
        0int - ((0int - (raw + 1int)) / 10_000int)
            - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
    }
}

pub open spec fn gpu_delta_spec(idle_hours: int, rate: int) -> int {
    idle_hours * rate
}

pub open spec fn endpoint_delta_spec(hours: int, rate: int) -> int {
    hours * rate
}

pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        },
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        },
        _ => false,
    }
}

#[verifier::opaque]
pub open spec fn checked_idle_hours_spec(peak: i128, min: i128, lookback: i128) -> Option<i128> {
    if peak >= 0 && min >= 0 && min <= peak {
        match peak.checked_sub(min) {
            None => None,
            Some(headroom_percent) => {
                if lookback == 0 {
                    Some(0)
                } else {
                    match headroom_percent.checked_mul(lookback) {
                        None => None,
                        Some(scaled) => scaled.checked_div(100),
                    }
                }
            },
        }
    } else {
        None
    }
}

#[verifier::opaque]
pub open spec fn checked_rate_delta_spec(hours: i128, rate: i128) -> Option<i128> {
    hours.checked_mul(rate)
}

pub open spec fn classify_gpu_spec(
    e: WorkloadEvidence,
    rate: i128,
    threshold: i128,
) -> Classification {
    match e.workload_kind {
        WorkloadKind::GpuInference => match e.observed_invocations {
            None => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
            Some(_) => match e.lookback_hours {
                None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                Some(lookback) => {
                    if e.instance_type_digest.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
                    } else if !e.gpu_utilization_observed {
                        Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)
                    } else {
                        match (e.peak_gpu_utilization_percent, e.min_gpu_utilization_percent) {
                            (None, _) | (_, None) => Classification::NotAssessed(
                                NotAssessedReason::MissingGpuUtilization,
                            ),
                            (Some(peak), Some(min)) => {
                                if min > peak {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else {
                                    match checked_idle_hours_spec(peak, min, lookback) {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::ArithmeticOverflow,
                                        ),
                                        Some(idle_hours) => match checked_rate_delta_spec(
                                            idle_hours,
                                            rate,
                                        ) {
                                            None => Classification::NotAssessed(
                                                NotAssessedReason::ArithmeticOverflow,
                                            ),
                                            Some(delta) => threshold_classification_spec(
                                                truncated_micros_spec(delta as int) as i128,
                                                threshold,
                                            ),
                                        },
                                    }
                                }
                            },
                        }
                    }
                },
            },
        },
        _ => Classification::NotEligible,
    }
}

pub open spec fn classify_endpoint_spec(
    e: WorkloadEvidence,
    rate: i128,
    threshold: i128,
) -> Classification {
    match e.workload_kind {
        WorkloadKind::AsyncEndpoint => {
            match e.observed_invocations {
                None => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
                Some(_) if !e.endpoint_invocations_observed => {
                    Classification::NotAssessed(NotAssessedReason::MissingEndpointObservation)
                },
                Some(invocations) if invocations > 0 => Classification::NotEligible,
                Some(_) if e.retention_protection => Classification::NotEligible,
                Some(_) => match e.endpoint_hours {
                    None => Classification::NotAssessed(NotAssessedReason::MissingEndpointHours),
                    Some(hours) if hours < 0 => Classification::NotAssessed(
                        NotAssessedReason::InvalidQuantity,
                    ),
                    Some(hours) => match e.lookback_hours {
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingLookbackHours,
                        ),
                        Some(lookback) if hours > lookback => Classification::NotAssessed(
                            NotAssessedReason::InvalidQuantity,
                        ),
                        Some(_) => match checked_rate_delta_spec(hours, rate) {
                            None => Classification::NotAssessed(
                                NotAssessedReason::ArithmeticOverflow,
                            ),
                            Some(delta) => threshold_classification_spec(
                                truncated_micros_spec(delta as int) as i128,
                                threshold,
                            ),
                        },
                    },
                },
            }
        },
        _ => Classification::NotEligible,
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    e: WorkloadEvidence,
    rate: OnDemandRate,
    threshold: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match resolved_rate_spec(rate) {
            None => Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
            Some(monthly) => match check {
                CheckId::GpuInferenceHeadroom => classify_gpu_spec(e, monthly, threshold),
                CheckId::IdleAsyncEndpoint => classify_endpoint_spec(e, monthly, threshold),
            },
        }
    }
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: WorkloadEvidence) -> bool {
    matches!(e.observed_invocations, Some(v) if v < 0)
        || matches!(e.lookback_hours, Some(v) if v < 0)
        || matches!(e.endpoint_hours, Some(v) if v < 0)
        || matches!(e.peak_gpu_utilization_percent, Some(v) if v < 0)
        || matches!(
            (e.endpoint_hours, e.lookback_hours),
            (Some(hours), Some(lookback)) if hours > lookback
        )
        || matches!(e.min_gpu_utilization_percent, Some(v) if v < 0)
        || matches!(
            (e.peak_gpu_utilization_percent, e.min_gpu_utilization_percent),
            (Some(peak), Some(min)) if min > peak
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(rate),
))]
fn resolved_rate(rate: OnDemandRate) -> Option<i128> {
    match rate.usd_scaled_per_hour {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rate, threshold),
))]
pub fn classify(
    check: CheckId,
    e: WorkloadEvidence,
    rate: OnDemandRate,
    threshold: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if quantities_are_invalid(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match resolved_rate(rate) {
            None => Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
            Some(monthly) => match check {
                CheckId::GpuInferenceHeadroom => classify_gpu(e, monthly, threshold),
                CheckId::IdleAsyncEndpoint => classify_endpoint(e, monthly, threshold),
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_idle_hours_spec(peak, min, lookback),
))]
pub(super) fn checked_idle_hours(peak: i128, min: i128, lookback: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_idle_hours_spec); }
    if peak >= 0 && min >= 0 && min <= peak {
        let headroom_percent = peak.checked_sub(min)?;
        if lookback == 0 {
            Some(0)
        } else {
            headroom_percent.checked_mul(lookback)?.checked_div(100)
        }
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_rate_delta_spec(hours, rate),
))]
fn checked_rate_delta(hours: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    hours.checked_mul(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_gpu_spec(e, rate, threshold),
))]
fn classify_gpu(e: WorkloadEvidence, rate: i128, threshold: i128) -> Classification {
    match e.workload_kind {
        WorkloadKind::GpuInference => match e.observed_invocations {
            None => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
            Some(_) => match e.lookback_hours {
                None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                Some(lookback) => {
                    if e.instance_type_digest.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
                    } else if !e.gpu_utilization_observed {
                        Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)
                    } else {
                        match (
                            e.peak_gpu_utilization_percent,
                            e.min_gpu_utilization_percent,
                        ) {
                            (None, _) | (_, None) => Classification::NotAssessed(
                                NotAssessedReason::MissingGpuUtilization,
                            ),
                            (Some(peak), Some(min)) => {
                                if min > peak {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else {
                                    match checked_idle_hours(peak, min, lookback) {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::ArithmeticOverflow,
                                        ),
                                        Some(idle_hours) => {
                                            match checked_rate_delta(idle_hours, rate) {
                                                None => Classification::NotAssessed(
                                                    NotAssessedReason::ArithmeticOverflow,
                                                ),
                                                Some(delta) => threshold_classification(
                                                    truncated_micros(delta),
                                                    threshold,
                                                ),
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
        _ => Classification::NotEligible,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_endpoint_spec(e, rate, threshold),
))]
fn classify_endpoint(e: WorkloadEvidence, rate: i128, threshold: i128) -> Classification {
    match e.workload_kind {
        WorkloadKind::AsyncEndpoint => match e.observed_invocations {
            None => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
            Some(_) if !e.endpoint_invocations_observed => {
                Classification::NotAssessed(NotAssessedReason::MissingEndpointObservation)
            }
            Some(invocations) if invocations > 0 => Classification::NotEligible,
            Some(_) if e.retention_protection => Classification::NotEligible,
            Some(_) => match e.endpoint_hours {
                None => Classification::NotAssessed(NotAssessedReason::MissingEndpointHours),
                Some(hours) if hours < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(hours) => match e.lookback_hours {
                    None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                    Some(lookback) if hours > lookback => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(_) => match checked_rate_delta(hours, rate) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(delta) => threshold_classification(truncated_micros(delta), threshold),
                    },
                },
            },
        },
        _ => Classification::NotEligible,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == truncated_micros_spec(raw as int)))]
#[allow(clippy::arithmetic_side_effects)]
fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 10_000;
        let round_up = if magnitude_minus_one % 10_000 == 9_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 10_000
    }
}

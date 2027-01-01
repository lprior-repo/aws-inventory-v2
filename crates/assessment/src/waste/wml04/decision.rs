use super::hourly::{HourlyRate, SavingsDelta, SavingsThreshold};
#[cfg(inventory_verus)]
pub(crate) use super::micros::truncated_micros_spec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    GpuInferenceHeadroom,
    IdleAsyncEndpoint,
}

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
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::GpuInferenceHeadroom => "wml04.gpu_inference_headroom",
            CheckId::IdleAsyncEndpoint => "wml04.idle_async_endpoint",
        }
    }

    #[must_use]
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        self.as_str().as_bytes()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadKind {
    GpuInference,
    AsyncEndpoint,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkloadEvidence {
    pub workload_kind: WorkloadKind,
    pub observed_invocations: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub gpu_utilization_observed: bool,
    pub peak_gpu_utilization_percent: Option<i128>,
    pub min_gpu_utilization_percent: Option<i128>,
    pub endpoint_invocations_observed: bool,
    pub endpoint_hours: Option<i128>,
    pub retention_protection: bool,
    pub instance_type_digest: Option<[u8; 32]>,
    pub deployed_resource_digest: Option<[u8; 32]>,
}

#[cfg(not(inventory_verus))]
use super::RateBinding;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnDemandRate {
    pub usd_scaled_per_hour: Option<i128>,
    #[cfg(not(inventory_verus))]
    pub(super) binding: Option<RateBinding>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl OnDemandRate {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == unbound_rate_spec(usd_scaled_per_hour),
    ))]
    #[must_use]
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

}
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
    result == threshold_classification_spec(delta, threshold),
))]
#[must_use]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    match SavingsDelta(delta).priced(SavingsThreshold(threshold)) {
        Some(amount) => Classification::Priced {
            monthly_savings: amount.get(),
        },
        None => Classification::BelowThreshold { delta },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rate, threshold),
))]
#[must_use]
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
        match HourlyRate::resolve(rate.usd_scaled_per_hour) {
            None => Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
            Some(hourly) => match check {
                CheckId::GpuInferenceHeadroom => classify_gpu(e, hourly, threshold),
                CheckId::IdleAsyncEndpoint => classify_endpoint(e, hourly, threshold),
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
    result == match hours.checked_mul(rate.scaled()) {
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        Some(raw) => threshold_classification_spec(truncated_micros_spec(raw as int) as i128, threshold),
    },
))]
fn price_hours(hours: i128, rate: HourlyRate, threshold: i128) -> Classification {
    match rate.savings(hours) {
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        Some(delta) => threshold_classification(delta.0, threshold),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_gpu_spec(e, rate.scaled(), threshold),
))]
fn classify_gpu(e: WorkloadEvidence, rate: HourlyRate, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    if !matches!(e.workload_kind, WorkloadKind::GpuInference) {
        return Classification::NotEligible;
    }
    if e.observed_invocations.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInvocations);
    }
    let Some(lookback) = e.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    };
    if e.instance_type_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceType);
    }
    let (true, Some(peak), Some(min)) = (
        e.gpu_utilization_observed,
        e.peak_gpu_utilization_percent,
        e.min_gpu_utilization_percent,
    ) else {
        return Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization);
    };
    if min > peak {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(idle) = checked_idle_hours(peak, min, lookback) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    price_hours(idle, rate, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_endpoint_spec(e, rate.scaled(), threshold),
))]
fn classify_endpoint(e: WorkloadEvidence, rate: HourlyRate, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    if !matches!(e.workload_kind, WorkloadKind::AsyncEndpoint) {
        return Classification::NotEligible;
    }
    let Some(invocations) = e.observed_invocations else {
        return Classification::NotAssessed(NotAssessedReason::MissingInvocations);
    };
    if !e.endpoint_invocations_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingEndpointObservation);
    }
    if invocations > 0 || e.retention_protection {
        return Classification::NotEligible;
    }
    let Some(hours) = e.endpoint_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingEndpointHours);
    };
    if hours < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(lookback) = e.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    };
    if hours > lookback {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    price_hours(hours, rate, threshold)
}

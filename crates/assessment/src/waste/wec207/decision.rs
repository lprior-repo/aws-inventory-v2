use super::hourly::{HourlyRate, SavingsDelta, SavingsThreshold};
#[cfg(inventory_verus)]
pub(crate) use super::micros::truncated_micros_spec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OffHoursNonprodRuntime,
    UnmatchedReservedInstance,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::OffHoursNonprodRuntime => "wec207.off_hours_nonprod_runtime"@,
            CheckId::UnmatchedReservedInstance => "wec207.unmatched_reserved_instance"@,
        },
    ))]
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::OffHoursNonprodRuntime => "wec207.off_hours_nonprod_runtime",
            CheckId::UnmatchedReservedInstance => "wec207.unmatched_reserved_instance",
        }
    }

    #[must_use]
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        self.as_str().as_bytes()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadClass {
    NonProduction,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkloadEvidence {
    pub workload_class: WorkloadClass,
    pub observed_running_hours: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub scheduled_window_hours: Option<i128>,
    pub reservation_scope: Option<u64>,
    pub uncovered_scope: Option<u64>,
    pub instance_type_digest: Option<[u8; 32]>,
    pub on_demand_line_observed: bool,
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
        Self {
            usd_scaled_per_hour,
            #[cfg(not(inventory_verus))]
            binding: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingRunningHours,
    MissingLookbackHours,
    MissingScheduledWindowHours,
    InvalidQuantity,
    MissingOnDemandRate,
    ArithmeticOverflow,
    MissingCoverageObservation,
    MissingOnDemandLine,
    MissingRateBinding,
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
    OnDemandRate {
        usd_scaled_per_hour,
        #[cfg(not(inventory_verus))]
        binding: None,
    }
}

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid_spec(e: WorkloadEvidence) -> bool {
    opt_nonneg_spec(e.observed_running_hours)
        && opt_nonneg_spec(e.lookback_hours)
        && opt_nonneg_spec(e.scheduled_window_hours)
        && match (e.observed_running_hours, e.lookback_hours) {
            (Some(running), Some(lookback)) => running <= lookback,
            (None, _) | (_, None) => true,
        }
        && match (e.lookback_hours, e.scheduled_window_hours) {
            (Some(lookback), Some(window)) => window <= lookback,
            (None, _) | (_, None) => true,
        }
}

pub open spec fn resolved_rate_spec(rate: OnDemandRate) -> Option<i128> {
    match rate.usd_scaled_per_hour {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

pub open spec fn off_hours_delta_spec(hours: int, window: int, rate: int) -> int {
    (hours - window) * rate
}

pub open spec fn unmatched_delta_spec(hours: int, rate: int) -> int {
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
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

#[verifier::opaque]
pub open spec fn checked_excess_hours_spec(hours: i128, window: i128) -> Option<i128> {
    hours.checked_sub(window)
}

#[verifier::opaque]
pub open spec fn checked_rate_delta_spec(excess_hours: i128, rate: i128) -> Option<i128> {
    excess_hours.checked_mul(rate)
}

pub open spec fn classify_off_hours_spec(
    e: WorkloadEvidence,
    rate: i128,
    threshold: i128,
) -> Classification {
    match e.workload_class {
        WorkloadClass::NonProduction => match e.observed_running_hours {
            None => Classification::NotAssessed(NotAssessedReason::MissingRunningHours),
            Some(hours) => match e.lookback_hours {
                None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                Some(lookback) => {
                    if e.instance_type_digest.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
                    } else if hours > lookback {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else {
                        match e.scheduled_window_hours {
                            None => Classification::NotAssessed(
                                NotAssessedReason::MissingScheduledWindowHours,
                            ),
                            Some(window) => {
                                if window > lookback {
                                    Classification::NotAssessed(
                                        NotAssessedReason::InvalidQuantity,
                                    )
                                } else {
                                    match checked_excess_hours_spec(hours, window) {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::ArithmeticOverflow,
                                        ),
                                        Some(excess_hours) => match checked_rate_delta_spec(
                                            excess_hours,
                                            rate,
                                        ) {
                                            None => Classification::NotAssessed(
                                                NotAssessedReason::ArithmeticOverflow,
                                            ),
                                            Some(delta) => threshold_classification_spec(
                                                truncated_micros_spec(delta as int) as i128,
                                                threshold,
                                            )
                                        },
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

pub open spec fn classify_unmatched_spec(
    e: WorkloadEvidence,
    rate: i128,
    threshold: i128,
) -> Classification {
    if e.reservation_scope.is_none() || e.uncovered_scope.is_none()
        || e.reservation_scope != e.uncovered_scope
    {
        Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    } else if !e.on_demand_line_observed {
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandLine)
    } else {
        match (e.observed_running_hours, e.lookback_hours) {
            (None, _) => {
                Classification::NotAssessed(NotAssessedReason::MissingRunningHours)
            }
            (Some(_), None) => {
                Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
            }
            (Some(_), Some(_)) if e.instance_type_digest.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
            }
            (Some(hours), Some(lookback)) if hours > lookback => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            (Some(hours), Some(_)) => match hours.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification_spec(
                    truncated_micros_spec(delta as int) as i128,
                    threshold,
                ),
            },
        }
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
                CheckId::OffHoursNonprodRuntime => {
                    classify_off_hours_spec(e, monthly, threshold)
                }
                CheckId::UnmatchedReservedInstance => {
                    classify_unmatched_spec(e, monthly, threshold)
                }
            },
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(*e),
))]
fn quantities_are_invalid(e: &WorkloadEvidence) -> bool {
    matches!(e.observed_running_hours, Some(hours) if hours < 0)
        || matches!(e.lookback_hours, Some(hours) if hours < 0)
        || matches!(e.scheduled_window_hours, Some(hours) if hours < 0)
        || matches!(
            (e.observed_running_hours, e.lookback_hours),
            (Some(running), Some(lookback)) if running > lookback
        )
        || matches!(
            (e.lookback_hours, e.scheduled_window_hours),
            (Some(lookback), Some(window)) if window > lookback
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
    } else if quantities_are_invalid(&e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match HourlyRate::resolve(rate.usd_scaled_per_hour) {
            None => Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
            Some(hourly) => match check {
                CheckId::OffHoursNonprodRuntime => classify_off_hours(&e, hourly, threshold),
                CheckId::UnmatchedReservedInstance => classify_unmatched(&e, hourly, threshold),
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_excess_hours_spec(hours, window),
))]
fn checked_excess_hours(hours: i128, window: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_excess_hours_spec); }
    hours.checked_sub(window)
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
    result == classify_off_hours_spec(*e, rate.scaled(), threshold),
))]
fn classify_off_hours(e: &WorkloadEvidence, rate: HourlyRate, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    if !matches!(e.workload_class, WorkloadClass::NonProduction) {
        return Classification::NotEligible;
    }
    let Some(hours) = e.observed_running_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingRunningHours);
    };
    let Some(lookback) = e.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    };
    if e.instance_type_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceType);
    }
    if hours > lookback {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(window) = e.scheduled_window_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingScheduledWindowHours);
    };
    if window > lookback {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(excess) = checked_excess_hours(hours, window) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    price_hours(excess, rate, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_unmatched_spec(*e, rate.scaled(), threshold),
))]
fn classify_unmatched(e: &WorkloadEvidence, rate: HourlyRate, threshold: i128) -> Classification {
    if e.reservation_scope.is_none()
        || e.uncovered_scope.is_none()
        || e.reservation_scope != e.uncovered_scope
    {
        Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    } else if !e.on_demand_line_observed {
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandLine)
    } else {
        match (e.observed_running_hours, e.lookback_hours) {
            (None, _) => Classification::NotAssessed(NotAssessedReason::MissingRunningHours),
            (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
            (Some(_), Some(_)) if e.instance_type_digest.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
            }
            (Some(hours), Some(lookback)) if hours > lookback => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            (Some(hours), Some(_)) => price_hours(hours, rate, threshold),
        }
    }
}

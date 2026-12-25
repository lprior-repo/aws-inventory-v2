#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per policy slice. Never renumbered.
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
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::OffHoursNonprodRuntime => "wec207.off_hours_nonprod_runtime",
            CheckId::UnmatchedReservedInstance => "wec207.unmatched_reserved_instance",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::OffHoursNonprodRuntime => b"wec207.off_hours_nonprod_runtime",
            CheckId::UnmatchedReservedInstance => b"wec207.unmatched_reserved_instance",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadClass {
    NonProduction,
    Other,
}

/// Per-workload evidence. Absence means unknown, never zero.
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

/// Resolved on-demand USD rate in 10^-10 USD per hour. `None` means not resolved.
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

pub open spec fn truncated_micros_spec(raw: int) -> int {
    if raw >= 0int {
        raw / 10_000int
    } else {
        0int - ((0int - (raw + 1int)) / 10_000int)
            - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
    }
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

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: WorkloadEvidence) -> bool {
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
                CheckId::OffHoursNonprodRuntime => classify_off_hours(e, monthly, threshold),
                CheckId::UnmatchedReservedInstance => classify_unmatched(e, monthly, threshold),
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
    result == checked_rate_delta_spec(excess_hours, rate),
))]
fn checked_rate_delta(excess_hours: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    excess_hours.checked_mul(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_off_hours_spec(e, rate, threshold),
))]
fn classify_off_hours(e: WorkloadEvidence, rate: i128, threshold: i128) -> Classification {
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
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else {
                                    match checked_excess_hours(hours, window) {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::ArithmeticOverflow,
                                        ),
                                        Some(excess_hours) => {
                                            match checked_rate_delta(excess_hours, rate) {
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
    result == classify_unmatched_spec(e, rate, threshold),
))]
fn classify_unmatched(e: WorkloadEvidence, rate: i128, threshold: i128) -> Classification {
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
            (Some(hours), Some(_)) => match hours.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification(truncated_micros(delta), threshold),
            },
        }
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

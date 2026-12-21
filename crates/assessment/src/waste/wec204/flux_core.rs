//! Pure EC2 decision kernels shared by production and Flux witnesses.
//!
//! These functions model evidence gates only. They do not invent a price:
//! both policies remain unpriced until an authoritative quote is bound.

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const SIGNAL_MISSING: u8 = 0;
pub const SIGNAL_INVALID_QUANTITY: u8 = 1;
pub const SIGNAL_MISMATCHED_WINDOW: u8 = 2;
pub const SIGNAL_NOT_ELIGIBLE: u8 = 3;
pub const SIGNAL_UNPRICED_COST: u8 = 4;

/// Reserve-capacity signal decisions, including missing and invalid evidence.
#[cfg_attr(flux, flux::sig(fn(end_days_away: Option<i128>, expiry_horizon_days: i128) -> u8[v <= 4]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match end_days_away {
        None => 0,
        Some(days) => if days < 0 { 1 } else if days > expiry_horizon_days { 3 } else { 4 },
    }
))]
pub fn reserved_capacity_signal_gate(end_days_away: Option<i128>, expiry_horizon_days: i128) -> u8 {
    match end_days_away {
        None => SIGNAL_MISSING,
        Some(days) if days < 0 => SIGNAL_INVALID_QUANTITY,
        Some(days) if days > expiry_horizon_days => SIGNAL_NOT_ELIGIBLE,
        Some(_) => SIGNAL_UNPRICED_COST,
    }
}

/// Dedicated-host signal decisions over the exact observation window.
#[cfg_attr(flux, flux::sig(fn(
    hours_used_over_lookback: Option<i128>,
    utilization_percent: Option<i128>,
    utilization_lookback_days: Option<i128>,
    observation_lookback: i128,
    idle_utilization_threshold_percent: i128
) -> u8[v <= 4]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (
        hours_used_over_lookback,
        utilization_percent,
        utilization_lookback_days,
    ) {
        (Some(hours), Some(utilization), Some(window)) =>
            if hours < 0 || utilization < 0 || utilization > 100 || window < 0 {
                1
            } else if window != observation_lookback {
                2
            } else if hours != 0 || utilization > idle_utilization_threshold_percent {
                3
            } else {
                4
            },
        _ => 0,
    }
))]
pub fn idle_dedicated_host_signal_gate(
    hours_used_over_lookback: Option<i128>,
    utilization_percent: Option<i128>,
    utilization_lookback_days: Option<i128>,
    observation_lookback: i128,
    idle_utilization_threshold_percent: i128,
) -> u8 {
    let (Some(hours), Some(utilization), Some(window)) = (
        hours_used_over_lookback,
        utilization_percent,
        utilization_lookback_days,
    ) else {
        return SIGNAL_MISSING;
    };
    if hours < 0 || utilization < 0 || utilization > 100 || window < 0 {
        return SIGNAL_INVALID_QUANTITY;
    }
    if window != observation_lookback {
        return SIGNAL_MISMATCHED_WINDOW;
    }
    if hours != 0 || utilization > idle_utilization_threshold_percent {
        return SIGNAL_NOT_ELIGIBLE;
    }
    SIGNAL_UNPRICED_COST
}

/// The existing positive-amount guard shared by recommendation and rendering.
#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(monthly_savings: i128) -> bool{v: v == (monthly_savings > 0)}))]
pub fn positive_savings_amount(monthly_savings: i128) -> bool {
    monthly_savings > 0
}

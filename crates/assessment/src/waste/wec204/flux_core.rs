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
#[cfg_attr(flux, flux::sig(fn(end_days_away_present: bool, end_days_away: i128, expiry_horizon_days: i128) -> u8[v == if !end_days_away_present { 0 } else if end_days_away < 0 { 1 } else if end_days_away > expiry_horizon_days { 3 } else { 4 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
// Each total gate returns the exact reason code for every presence/value combination.
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !end_days_away_present {
        0
    } else if end_days_away < 0 {
        1
    } else if end_days_away > expiry_horizon_days {
        3
    } else {
        4
    },
))]
pub fn reserved_capacity_signal_gate(
    end_days_away_present: bool,
    end_days_away: i128,
    expiry_horizon_days: i128,
) -> u8 {
    if !end_days_away_present {
        return SIGNAL_MISSING;
    }
    if end_days_away < 0 {
        return SIGNAL_INVALID_QUANTITY;
    }
    if end_days_away > expiry_horizon_days {
        return SIGNAL_NOT_ELIGIBLE;
    }
    SIGNAL_UNPRICED_COST
}

/// Dedicated-host signal decisions over the exact observation window.
#[cfg_attr(flux, flux::sig(fn(hours_used_present: bool, hours_used: i128, utilization_present: bool, utilization: i128, window_present: bool, window: i128, observation_lookback: i128, idle_utilization_threshold_percent: i128) -> u8[v == if !hours_used_present || !utilization_present || !window_present { 0 } else if hours_used < 0 || utilization < 0 || utilization > 100 || window < 0 { 1 } else if window != observation_lookback { 2 } else if hours_used != 0 || utilization > idle_utilization_threshold_percent { 3 } else { 4 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !hours_used_present || !utilization_present || !window_present {
        0
    } else if hours_used < 0 || utilization < 0 || utilization > 100 || window < 0 {
        1
    } else if window != observation_lookback {
        2
    } else if hours_used != 0 || utilization > idle_utilization_threshold_percent {
        3
    } else {
        4
    },
))]
pub fn idle_dedicated_host_signal_gate(
    hours_used_present: bool,
    hours_used: i128,
    utilization_present: bool,
    utilization: i128,
    window_present: bool,
    window: i128,
    observation_lookback: i128,
    idle_utilization_threshold_percent: i128,
) -> u8 {
    if !hours_used_present || !utilization_present || !window_present {
        return SIGNAL_MISSING;
    }
    if hours_used < 0 || utilization < 0 || utilization > 100 || window < 0 {
        return SIGNAL_INVALID_QUANTITY;
    }
    if window != observation_lookback {
        return SIGNAL_MISMATCHED_WINDOW;
    }
    if hours_used != 0 || utilization > idle_utilization_threshold_percent {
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

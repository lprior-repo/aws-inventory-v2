#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(end_days_away_present: bool, end_days_away: i128, expiry_horizon_days: i128) -> u8{v: v == (if !end_days_away_present { 0 } else if end_days_away < 0 { 1 } else if end_days_away > expiry_horizon_days { 3 } else { 4 })}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !end_days_away_present {
        0u8
    } else if end_days_away < 0 {
        1u8
    } else if end_days_away > expiry_horizon_days {
        3u8
    } else {
        4u8
    },
))]
pub fn reserved_capacity_signal_gate(
    end_days_away_present: bool,
    end_days_away: i128,
    expiry_horizon_days: i128,
) -> u8 {
    if !end_days_away_present {
        return 0;
    }
    if end_days_away < 0 {
        return 1;
    }
    if end_days_away > expiry_horizon_days {
        return 3;
    }
    4
}

#[cfg_attr(flux, flux::sig(fn(signals_present: bool, hours_used: i128, utilization: i128, window: i128, observation_lookback: i128, idle_utilization_threshold_percent: i128) -> u8{v: v == (if !signals_present { 0 } else if hours_used < 0 || utilization < 0 || utilization > 100 || window < 0 { 1 } else if window != observation_lookback { 2 } else if hours_used != 0 || utilization > idle_utilization_threshold_percent { 3 } else { 4 })}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !signals_present {
        0u8
    } else if hours_used < 0 || utilization < 0 || utilization > 100 || window < 0 {
        1u8
    } else if window != observation_lookback {
        2u8
    } else if hours_used != 0 || utilization > idle_utilization_threshold_percent {
        3u8
    } else {
        4u8
    },
))]
pub fn idle_dedicated_host_signal_gate(
    signals_present: bool,
    hours_used: i128,
    utilization: i128,
    window: i128,
    observation_lookback: i128,
    idle_utilization_threshold_percent: i128,
) -> u8 {
    if !signals_present {
        return 0;
    }
    if hours_used < 0 || window < 0 {
        return 1;
    }
    #[cfg(not(any(inventory_verus, flux)))]
    if !(0..=100).contains(&utilization) {
        return 1;
    }
    #[cfg(any(inventory_verus, flux))]
    if utilization < 0 || utilization > 100 {
        return 1;
    }
    if window != observation_lookback {
        return 2;
    }
    if hours_used != 0 || utilization > idle_utilization_threshold_percent {
        return 3;
    }
    4
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(monthly_savings: i128) -> bool{v: v == (monthly_savings > 0)}))]
pub fn positive_savings_amount(monthly_savings: i128) -> bool {
    monthly_savings > 0
}

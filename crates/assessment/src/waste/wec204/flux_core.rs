#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[cfg(any(flux, inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(end_present: bool, days: i128, horizon: i128, count: i128, term_present: bool, term: i128, coverage_present: bool, coverage: bool, forecast_present: bool, forecast: i128, renewal_present: bool, renewal: bool) -> u8{v: v == (if !end_present || !term_present || !coverage_present || !coverage || !forecast_present || !renewal_present { 0 } else if days < 0 || count < 0 || term <= 0 || forecast < 0 { 1 } else if days > horizon { 3 } else if count != 1 || forecast != 0 || renewal { 9 } else { 4 })}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !end_present || !term_present || !coverage_present || !coverage || !forecast_present || !renewal_present { 0u8 }
    else if days < 0 || count < 0 || term <= 0 || forecast < 0 { 1u8 }
    else if days > horizon { 3u8 }
    else if count != 1 || forecast != 0 || renewal { 9u8 }
    else { 4u8 },
))]
pub fn reserved_capacity_signal_gate(
    end_present: bool,
    days: i128,
    horizon: i128,
    count: i128,
    term_present: bool,
    term: i128,
    coverage_present: bool,
    coverage: bool,
    forecast_present: bool,
    forecast: i128,
    renewal_present: bool,
    renewal: bool,
) -> u8 {
    if !end_present
        || !term_present
        || !coverage_present
        || !coverage
        || !forecast_present
        || !renewal_present
    {
        return 0;
    }
    if days < 0 || count < 0 || term <= 0 || forecast < 0 {
        return 1;
    }
    if days > horizon {
        return 3;
    }
    if count != 1 || forecast != 0 || renewal {
        return 9;
    }
    4
}

#[cfg(flux)]
#[cfg(any(flux, inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(signals_present: bool, compliance_present: bool, dr_present: bool, allocated: bool, running_present: bool, running: i128, history_present: bool, history_days: i128, required_days: i128) -> u8{v: v == (if !signals_present || !compliance_present || !dr_present || !running_present || !history_present { 0 } else if running < 0 || history_days < 0 { 1 } else if history_days < required_days { 2 } else if !allocated { 3 } else if running != 0 { 9 } else { 4 })}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !signals_present || !compliance_present || !dr_present || !running_present || !history_present { 0u8 }
    else if running < 0 || history_days < 0 { 1u8 }
    else if history_days < required_days { 2u8 }
    else if !allocated { 3u8 }
    else if running != 0 { 9u8 }
    else { 4u8 },
))]
pub fn idle_dedicated_host_signal_gate(
    signals_present: bool,
    compliance_present: bool,
    dr_present: bool,
    allocated: bool,
    running_present: bool,
    running: i128,
    history_present: bool,
    history_days: i128,
    required_days: i128,
) -> u8 {
    if !signals_present
        || !compliance_present
        || !dr_present
        || !running_present
        || !history_present
    {
        return 0;
    }
    if running < 0 || history_days < 0 {
        return 1;
    }
    if history_days < required_days {
        return 2;
    }
    if !allocated {
        return 3;
    }
    if running != 0 {
        return 9;
    }
    4
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(monthly_savings: i128) -> bool{v: v == (monthly_savings > 0)}))]
pub fn positive_savings_amount(monthly_savings: i128) -> bool {
    monthly_savings > 0
}

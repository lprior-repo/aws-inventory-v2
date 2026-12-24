#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(end_present: bool, days: i128, horizon: i128, count: i128, term_present: bool, term: i128, coverage_present: bool, coverage: bool, forecast_present: bool, forecast: i128, renewal_present: bool, renewal: bool) -> u8{v: v == (if !end_present { 0 } else if !term_present { 10 } else if !coverage_present || !coverage { 11 } else if !forecast_present { 12 } else if !renewal_present { 13 } else if days < 0 || count < 0 || term <= 0 || forecast < 0 { 1 } else if days > horizon { 3 } else if count != 1 || forecast != 0 || renewal { 9 } else { 4 })}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !end_present { 0u8 }
    else if !term_present { 10u8 }
    else if !coverage_present || !coverage { 11u8 }
    else if !forecast_present { 12u8 }
    else if !renewal_present { 13u8 }
    else if days < 0 || count < 0 || term <= 0 || forecast < 0 { 1u8 }
    else if days > horizon { 3u8 }
    else if count != 1 || forecast != 0 || renewal { 9u8 }
    else { 4u8 },
))]
#[allow(clippy::too_many_arguments)]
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
    if !end_present {
        return 0;
    }
    if !term_present {
        return 10;
    }
    if !coverage_present || !coverage {
        return 11;
    }
    if !forecast_present {
        return 12;
    }
    if !renewal_present {
        return 13;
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(signals_present: bool, compliance_present: bool, dr_present: bool, allocated: bool, running_present: bool, running: i128, history_present: bool, history_days: i128, required_days: i128) -> u8{v: v == (if !signals_present { 0 } else if !compliance_present { 20 } else if !dr_present { 21 } else if !running_present || !history_present { 5 } else if running < 0 || history_days < 0 { 1 } else if history_days < required_days { 2 } else if !allocated || running != 0 { 9 } else { 4 })}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !signals_present { 0u8 }
    else if !compliance_present { 20u8 }
    else if !dr_present { 21u8 }
    else if !running_present || !history_present { 5u8 }
    else if running < 0 || history_days < 0 { 1u8 }
    else if history_days < required_days { 2u8 }
    else if !allocated || running != 0 { 9u8 }
    else { 4u8 },
))]
#[allow(clippy::too_many_arguments)]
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
    if !signals_present {
        return 0;
    }
    if !compliance_present {
        return 20;
    }
    if !dr_present {
        return 21;
    }
    if !running_present || !history_present {
        return 5;
    }
    if running < 0 || history_days < 0 {
        return 1;
    }
    if history_days < required_days {
        return 2;
    }
    if !allocated || running != 0 {
        return 9;
    }
    4
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(monthly_savings: i128) -> bool{v: v == (monthly_savings > 0)}))]
pub fn positive_savings_amount(monthly_savings: i128) -> bool {
    monthly_savings > 0
}

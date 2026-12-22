#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(observed: bool, actual_days: i128, required_days: i128) -> bool[observed && actual_days >= required_days]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed && actual_days >= required_days),))]
pub(crate) fn zero_connection_window_observed(
    observed: bool,
    actual_days: i128,
    required_days: i128,
) -> bool {
    observed && actual_days >= required_days
}

#[cfg_attr(flux, flux::sig(fn(observed: bool, actual_days: i128, required_days: i128) -> bool[observed && actual_days >= required_days]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed && actual_days >= required_days),))]
pub(crate) fn low_cpu_memory_window_observed(
    observed: bool,
    actual_days: i128,
    required_days: i128,
) -> bool {
    observed && actual_days >= required_days
}

#[cfg_attr(flux, flux::sig(fn(connections: i128) -> bool[connections != 0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (connections != 0),))]
pub(crate) fn connections_nonzero(connections: i128) -> bool {
    connections != 0
}

#[cfg_attr(flux, flux::sig(fn(cpu_pct: i128, memory_pct: i128) -> bool[0 <= cpu_pct && cpu_pct <= 100 && 0 <= memory_pct && memory_pct <= 100]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (0 <= cpu_pct && cpu_pct <= 100 && 0 <= memory_pct && memory_pct <= 100),))]
pub(crate) fn cpu_memory_percentages_valid(cpu_pct: i128, memory_pct: i128) -> bool {
    if cpu_pct < 0 {
        return false;
    }
    if cpu_pct > 100 {
        return false;
    }
    if memory_pct < 0 {
        return false;
    }
    memory_pct <= 100
}

#[cfg_attr(flux, flux::sig(fn(cpu_pct: i128, memory_pct: i128, cpu_limit: i128, memory_limit: i128) -> bool[cpu_pct >= cpu_limit || memory_pct > memory_limit]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cpu_pct >= cpu_limit || memory_pct > memory_limit),))]
pub(crate) fn cpu_memory_is_active(
    cpu_pct: i128,
    memory_pct: i128,
    cpu_limit: i128,
    memory_limit: i128,
) -> bool {
    cpu_pct >= cpu_limit || memory_pct > memory_limit
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity == 1]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity == 1),))]
pub(crate) fn single_instance_month_quantity(quantity: i128) -> bool {
    quantity == 1
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cost > 0 && cost >= threshold),))]
pub(crate) fn positive_cost_meets_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

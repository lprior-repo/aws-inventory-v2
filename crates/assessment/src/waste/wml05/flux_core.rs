#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) fn priced_at_threshold(cost: i128, threshold: i128) -> (result: bool)
        ensures result == (cost > 0 && cost >= threshold),
    {
        cost > 0 && cost >= threshold
    }

    pub(crate) fn component_is_active(observed: bool, count: i128) -> (result: bool)
        ensures result == (observed && count > 0),
    {
        observed && count > 0
    }

    pub(crate) fn vector_at_or_above_ceiling(
        observed: bool,
        utilization_pct: i128,
        ceiling_pct: i128,
    ) -> (result: bool)
        ensures
            result == (observed && 0 <= utilization_pct && utilization_pct <= 100
                && utilization_pct >= ceiling_pct),
    {
        observed && utilization_pct >= 0 && utilization_pct <= 100 && utilization_pct >= ceiling_pct
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
pub(crate) fn priced_at_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(observed: bool, count: i128) -> bool[observed && count > 0]))]
pub(crate) fn component_is_active(observed: bool, count: i128) -> bool {
    observed && count > 0
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(observed: bool, utilization_pct: i128, ceiling_pct: i128) -> bool[observed && 0 <= utilization_pct && utilization_pct <= 100 && utilization_pct >= ceiling_pct]))]
pub(crate) fn vector_at_or_above_ceiling(
    observed: bool,
    utilization_pct: i128,
    ceiling_pct: i128,
) -> bool {
    let at_least_zero = utilization_pct >= 0;
    let at_most_hundred = utilization_pct <= 100;
    observed && at_least_zero && at_most_hundred && utilization_pct >= ceiling_pct
}

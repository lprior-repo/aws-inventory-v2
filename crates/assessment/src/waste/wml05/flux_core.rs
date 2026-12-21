#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
pub(crate) fn priced_at_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(flux, flux::sig(fn(observed: bool, count: i128) -> bool[observed && count > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (observed && count > 0),
))]
pub(crate) fn component_is_active(observed: bool, count: i128) -> bool {
    observed && count > 0
}

#[cfg_attr(flux, flux::sig(fn(observed: bool, utilization_pct: i128, ceiling_pct: i128) -> bool[observed && 0 <= utilization_pct && utilization_pct <= 100 && utilization_pct >= ceiling_pct]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (observed && 0 <= utilization_pct && utilization_pct <= 100
        && utilization_pct >= ceiling_pct),
))]
pub(crate) fn vector_at_or_above_ceiling(
    observed: bool,
    utilization_pct: i128,
    ceiling_pct: i128,
) -> bool {
    observed && utilization_pct >= 0 && utilization_pct <= 100 && utilization_pct >= ceiling_pct
}

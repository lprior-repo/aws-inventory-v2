#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

pub(crate) open spec fn observation_admissible_spec(days: i128, required_days: i128, complete: bool) -> bool {
    days >= required_days && complete
}

pub(crate) open spec fn reservation_excess_units_spec(reserved: i128, used: i128) -> i128 {
    if used == 0 { reserved } else { 0 }
}

pub(crate) open spec fn asg_excess_units_spec(min_size: i128, peak: i128) -> Option<i128> {
    if i128::MIN as int <= min_size as int - peak as int
        && min_size as int - peak as int <= i128::MAX as int
    {
        Some((min_size as int - peak as int) as i128)
    } else {
        None
    }
}

pub(crate) open spec fn threshold_met_spec(excess: i128, threshold: i128) -> bool {
    excess >= threshold
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(observation_admissible_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_admissible_spec(days, required_days, dependency_scope_complete),
))]
#[cfg_attr(flux, flux::sig(fn(days: i128, required_days: i128, dependency_scope_complete: bool) -> bool{v: v == (days >= required_days && dependency_scope_complete)}))]
pub(crate) fn observation_admissible(
    days: i128,
    required_days: i128,
    dependency_scope_complete: bool,
) -> bool {
    days >= required_days && dependency_scope_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(reservation_excess_units_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    reserved_units > 0 && peak_used_units >= 0 && peak_used_units <= reserved_units,
    ensures result >= 0 && result == reservation_excess_units_spec(reserved_units, peak_used_units),
))]
#[cfg_attr(flux, flux::sig(fn(reserved_units: i128{reserved_units > 0}, peak_used_units: i128{peak_used_units >= 0 && peak_used_units <= reserved_units}) -> i128{v: v == (if peak_used_units == 0 { reserved_units } else { 0 }) && v >= 0 && v <= reserved_units}))]
pub(crate) fn reservation_excess_units(reserved_units: i128, peak_used_units: i128) -> i128 {
    if peak_used_units == 0 {
        reserved_units
    } else {
        0
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(asg_excess_units_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    min_size >= 0 && peak >= 0 && peak < min_size,
    ensures result == asg_excess_units_spec(min_size, peak),
))]
#[cfg_attr(flux, flux::sig(fn(min_size: i128, peak: i128) -> Option<i128{v: v == min_size - peak}>[
    i128::MIN <= min_size - peak && min_size - peak <= i128::MAX
]))]
pub(crate) fn asg_excess_units(min_size: i128, peak: i128) -> Option<i128> {
    min_size.checked_sub(peak)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_met_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(excess, threshold),))]
#[cfg_attr(flux, flux::sig(fn(excess: i128, threshold: i128) -> bool{v: v == (excess >= threshold)}))]
pub(crate) fn threshold_met(excess: i128, threshold: i128) -> bool {
    excess >= threshold
}

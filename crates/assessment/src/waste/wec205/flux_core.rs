#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub const COMPLETE_30_DAY_COVERAGE: u32 = 0x3fff_ffff;

#[cfg(inventory_verus)]
verus! {

pub const COMPLETE_30_DAY_COVERAGE: u32 = 0x3fff_ffff;

pub(crate) open spec fn complete_coverage_spec() -> u32 {
    0x3fff_ffff
}

pub(crate) open spec fn observation_admissible_spec(
    lookback_days: i128,
    covered_days: u32,
    required_days: i128,
    complete: bool,
) -> bool {
    lookback_days == required_days && covered_days == complete_coverage_spec() && complete
}

pub(crate) open spec fn required_lookback_days_spec() -> i128 {
    30
}

pub(crate) open spec fn asg_scheduled_demand_ceiling_spec() -> i128 {
    2
}

pub(crate) open spec fn reservation_excess_units_spec(reserved: i128, used: i128) -> i128 {
    if used == 0 { reserved } else { 0 }
}

pub(crate) open spec fn asg_excess_units_spec(min_size: i128, demand: i128) -> Option<i128> {
    if i128::MIN as int <= min_size as int - demand as int
        && min_size as int - demand as int <= i128::MAX as int
    {
        Some((min_size as int - demand as int) as i128)
    } else {
        None
    }
}

pub(crate) open spec fn scheduled_demand_within_ceiling_spec(demand: i128, ceiling: i128) -> bool {
    demand <= ceiling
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
    result == observation_admissible_spec(
        lookback_days,
        covered_days,
        required_days,
        dependency_scope_complete,
    ),
))]
#[cfg_attr(flux, flux::sig(fn(lookback_days: i128, covered_days: u32, required_days: i128, dependency_scope_complete: bool) -> bool{v: v == (lookback_days == required_days && covered_days == 1073741823 && dependency_scope_complete)}))]
pub(crate) fn observation_admissible(
    lookback_days: i128,
    covered_days: u32,
    required_days: i128,
    dependency_scope_complete: bool,
) -> bool {
    lookback_days == required_days
        && covered_days == COMPLETE_30_DAY_COVERAGE
        && dependency_scope_complete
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
    min_size >= 4 && demand >= 0 && demand <= 2,
    ensures result == asg_excess_units_spec(min_size, demand),
))]
#[cfg_attr(flux, flux::sig(fn(min_size: i128, demand: i128) -> Option<i128{v: v == min_size - demand}>[
    i128::MIN <= min_size - demand && min_size - demand <= i128::MAX
]))]
pub(crate) fn asg_excess_units(min_size: i128, demand: i128) -> Option<i128> {
    min_size.checked_sub(demand)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(scheduled_demand_within_ceiling_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == scheduled_demand_within_ceiling_spec(demand, ceiling),
))]
#[cfg_attr(flux, flux::sig(fn(demand: i128, ceiling: i128) -> bool{v: v == (demand <= ceiling)}))]
pub(crate) fn scheduled_demand_within_ceiling(demand: i128, ceiling: i128) -> bool {
    demand <= ceiling
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_met_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(excess, threshold),))]
#[cfg_attr(flux, flux::sig(fn(excess: i128, threshold: i128) -> bool{v: v == (excess >= threshold)}))]
pub(crate) fn threshold_met(excess: i128, threshold: i128) -> bool {
    excess >= threshold
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(age_days: u32, log_days: u8, accesses: u64) -> bool[age_days >= 30 && log_days >= 90 && accesses == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (age_days >= 30 && log_days >= 90 && accesses == 0),
))]
pub(super) fn cold_ia_predicate(age_days: u32, log_days: u8, accesses: u64) -> bool {
    age_days >= 30 && log_days >= 90 && accesses == 0
}

#[cfg_attr(flux, flux::sig(fn(age_days: u32, minimum_days: u32) -> bool[age_days >= minimum_days]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (age_days >= minimum_days),
))]
pub(super) fn archive_age_predicate(age_days: u32, minimum_days: u32) -> bool {
    age_days >= minimum_days
}

#[cfg_attr(flux, flux::sig(fn(current_cost: u64, alternative_cost: u64) -> bool[current_cost > alternative_cost]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (current_cost > alternative_cost),
))]
pub(super) fn positive_cost_delta(current_cost: u64, alternative_cost: u64) -> bool {
    current_cost > alternative_cost
}

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(hours: i128, rate: i128) -> bool{v: v == (hours >= 0 && rate >= 0)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (hours >= 0 && rate >= 0)))]
pub(crate) fn workspace_rates_admissible(hours: i128, rate: i128) -> bool {
    hours >= 0 && rate >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(has_hours: bool, hours: i128, has_rate: bool, rate: i128) -> u8{v: v == if has_hours { if has_rate { if hours < 0 || rate < 0 { 2 } else { 3 } } else { 1 } } else { 0 }}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if has_hours { if has_rate { if hours < 0 || rate < 0 { 2u8 } else { 3u8 } } else { 1u8 } } else { 0u8 },
))]
pub(crate) fn workspace_rate_state(has_hours: bool, hours: i128, has_rate: bool, rate: i128) -> u8 {
    if !has_hours {
        return 0;
    }
    if !has_rate {
        return 1;
    }
    if !workspace_rates_admissible(hours, rate) {
        return 2;
    }
    3
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(complete_daily_periods: i128) -> bool{v: v == (complete_daily_periods >= 30)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (complete_daily_periods >= 30)))]
pub(crate) fn workspace_observation_complete(complete_daily_periods: i128) -> bool {
    complete_daily_periods >= 30
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(present: bool, dependency_count: i128) -> u8{v: v == if present { if dependency_count < 0 { 1 } else if dependency_count > 0 { 2 } else { 3 } } else { 0 }}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if present { if dependency_count < 0 { 1u8 } else if dependency_count > 0 { 2u8 } else { 3u8 } } else { 0u8 }))]
pub(crate) fn directory_dependency_state(present: bool, dependency_count: i128) -> u8 {
    if !present {
        return 0;
    }
    if dependency_count < 0 {
        return 1;
    }
    if dependency_count > 0 {
        return 2;
    }
    3
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(fee_micros_per_directory_month: i128) -> bool{v: v == (fee_micros_per_directory_month >= 0)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (fee_micros_per_directory_month >= 0)))]
pub(crate) fn directory_fee_admissible(fee_micros_per_directory_month: i128) -> bool {
    fee_micros_per_directory_month >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(fee_micros_per_directory_month: i128, dependencies: i128, edition_matches: bool) -> bool{v: v == (fee_micros_per_directory_month > 0 && dependencies == 0 && edition_matches)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (fee_micros_per_directory_month > 0 && dependencies == 0 && edition_matches)))]
pub(crate) fn directory_priceable(
    fee_micros_per_directory_month: i128,
    dependencies: i128,
    edition_matches: bool,
) -> bool {
    fee_micros_per_directory_month > 0 && dependencies == 0 && edition_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left * right}>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == left as int * right as int,
))]
pub(crate) fn checked_mul(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }
}

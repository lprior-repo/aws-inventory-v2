#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128, included: i128) -> Option<i128{v: v >= 0}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (0 <= included && included < provisioned),
    result is Some ==> result->Some_0 as int == provisioned as int - included as int,
))]
fn positive_excess(provisioned: i128, included: i128) -> Option<i128> {
    if included < 0 || included >= provisioned {
        return None;
    }
    let excess = provisioned.checked_sub(included)?;
    if excess < 0 {
        return None;
    }
    Some(excess)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    outcome.is_some() == (0 <= provisioned && 0 <= included),
    match outcome {
        Some(excess) => excess as int ==
            (if provisioned > included { provisioned as int - included as int } else { 0 }),
        None => true,
    },
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128, included: i128) -> Option<i128{v: v >= 0}>))]
#[must_use]
pub fn excess_units(provisioned: i128, included: i128) -> Option<i128> {
    if provisioned < 0 || included < 0 {
        return None;
    }
    if provisioned <= included {
        return Some(0);
    }
    positive_excess(provisioned, included)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures outcome == (capacity_present && quantities_valid)))]
#[cfg_attr(flux, flux::sig(fn(capacity_present: bool, quantities_valid: bool) -> bool[capacity_present && quantities_valid]))]
#[must_use]
pub fn can_publish_storage_price(capacity_present: bool, quantities_valid: bool) -> bool {
    capacity_present && quantities_valid
}

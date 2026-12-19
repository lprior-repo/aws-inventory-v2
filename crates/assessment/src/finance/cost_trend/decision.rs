#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(is_complete: bool, is_observed: bool, has_amount: bool) -> bool[
    is_observed && (is_complete || has_amount)
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == point_has_value_spec(is_complete, is_observed, has_amount),
))]
pub(super) fn point_has_value(is_complete: bool, is_observed: bool, has_amount: bool) -> bool {
    is_observed && (is_complete || has_amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(current_complete: bool, previous_complete: bool) -> bool[
    current_complete && previous_complete
]))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == drift_allowed_spec(current_complete, previous_complete),
))]
pub(super) fn drift_allowed(current_complete: bool, previous_complete: bool) -> bool {
    current_complete && previous_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub(super) fn checked_add_units(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int - right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
pub(super) fn checked_sub_units(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn point_has_value_spec(is_complete: bool, is_observed: bool, has_amount: bool) -> bool {
        is_observed && (is_complete || has_amount)
    }

    pub closed spec fn drift_allowed_spec(current_complete: bool, previous_complete: bool) -> bool {
        current_complete && previous_complete
    }
}

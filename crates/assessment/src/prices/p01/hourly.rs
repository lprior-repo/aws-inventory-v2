#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn one_hour_amount_spec(rate: i128, quantity: i128) -> Option<i128> {
        if quantity == 10_000_000_000 { Some(rate) } else { None }
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(one_hour_amount_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if quantity == 10_000_000_000 { Some(rate) } else { None },
))]
pub(crate) fn one_hour_amount(rate: i128, quantity: i128) -> Option<i128> {
    if quantity == 10_000_000_000 {
        Some(rate)
    } else {
        None
    }
}

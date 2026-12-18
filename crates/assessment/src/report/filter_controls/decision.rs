#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn selection_state_spec(selected: bool, found: bool) -> u8 {
        if !selected { 0u8 } else if found { 1u8 } else { 2u8 }
    }

    pub open spec fn all_selections_available_spec(
        account_available: bool,
        region_available: bool,
        service_available: bool,
        lifecycle_available: bool,
    ) -> bool {
        account_available && region_available && service_available && lifecycle_available
    }
}

#[cfg_attr(flux, flux::sig(fn(selected: bool, found: bool) -> u8[if !selected { 0 } else if found { 1 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures state == if !selected { 0u8 } else if found { 1u8 } else { 2u8 },))]
pub(crate) fn selection_state(selected: bool, found: bool) -> u8 {
    if !selected {
        0
    } else if found {
        1
    } else {
        2
    }
}

#[cfg_attr(flux, flux::sig(fn(account_available: bool, region_available: bool, service_available: bool, lifecycle_available: bool) -> bool[account_available && region_available && service_available && lifecycle_available]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(available => ensures available == (account_available && region_available && service_available && lifecycle_available),))]
pub(crate) fn all_selections_available(
    account_available: bool,
    region_available: bool,
    service_available: bool,
    lifecycle_available: bool,
) -> bool {
    account_available && region_available && service_available && lifecycle_available
}

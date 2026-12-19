#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn category_mask_spec(
        account_redacted: bool,
        resource_redacted: bool,
        contact_redacted: bool,
    ) -> int {
        if account_redacted {
            if resource_redacted {
                if contact_redacted { 7 } else { 3 }
            } else if contact_redacted {
                5
            } else {
                1
            }
        } else if resource_redacted {
            if contact_redacted { 6 } else { 2 }
        } else if contact_redacted {
            4
        } else {
            0
        }
    }

    pub(crate) proof fn category_mask_is_exact(account: bool, resource: bool, contact: bool)
        ensures
            (category_mask_spec(account, resource, contact) % 2 == 1) == account,
            (category_mask_spec(account, resource, contact) % 4 >= 2) == resource,
            (category_mask_spec(account, resource, contact) % 8 >= 4) == contact,
    {
        reveal(category_mask_spec);
        assert((category_mask_spec(account, resource, contact) % 2 == 1) == account) by(compute);
        assert((category_mask_spec(account, resource, contact) % 4 >= 2) == resource) by(compute);
        assert((category_mask_spec(account, resource, contact) % 8 >= 4) == contact) by(compute);
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(account_redacted: bool, resource_redacted: bool, contact_redacted: bool) -> u8{mask:
        mask == if account_redacted {
            if resource_redacted { if contact_redacted { 7 } else { 3 } } else { if contact_redacted { 5 } else { 1 } }
        } else {
            if resource_redacted { if contact_redacted { 6 } else { 2 } } else { if contact_redacted { 4 } else { 0 } }
        }
    })
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(mask => ensures mask == category_mask_spec(account_redacted, resource_redacted, contact_redacted))
)]
pub(crate) fn category_mask(
    account_redacted: bool,
    resource_redacted: bool,
    contact_redacted: bool,
) -> u8 {
    if account_redacted {
        if resource_redacted {
            if contact_redacted { 7 } else { 3 }
        } else if contact_redacted {
            5
        } else {
            1
        }
    } else if resource_redacted {
        if contact_redacted { 6 } else { 2 }
    } else if contact_redacted {
        4
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(
    account: bool,
    resource: bool,
    contact: bool,
    account_selected: bool,
    resource_selected: bool,
    contact_selected: bool,
) -> bool[
    (account && account_selected)
        || (resource && resource_selected)
        || (contact && contact_selected)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(present => ensures
    present == ((account && account_selected)
        || (resource && resource_selected)
        || (contact && contact_selected)),
))]
pub(crate) fn category_present(
    account: bool,
    resource: bool,
    contact: bool,
    account_selected: bool,
    resource_selected: bool,
    contact_selected: bool,
) -> bool {
    (account && account_selected)
        || (resource && resource_selected)
        || (contact && contact_selected)
}

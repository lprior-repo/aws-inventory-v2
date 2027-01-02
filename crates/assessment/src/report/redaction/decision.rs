#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn policy_permitted_spec(
        remove_coverage: bool,
        remove_severity: bool,
    ) -> bool {
        !remove_coverage && !remove_severity
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(remove_coverage: bool, remove_severity: bool) -> bool[!remove_coverage && !remove_severity])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(permitted => ensures permitted == policy_permitted_spec(remove_coverage, remove_severity))
)]
pub(crate) fn policy_permitted(remove_coverage: bool, remove_severity: bool) -> bool {
    !remove_coverage && !remove_severity
}

macro_rules! redaction_decision {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

redaction_decision! {
    pub(crate) const ACCOUNT_BIT: u8 = 1;
    pub(crate) const RESOURCE_BIT: u8 = 2;
    pub(crate) const CONTACT_BIT: u8 = 4;
    pub(crate) const ALL_CATEGORIES: u8 = ACCOUNT_BIT | RESOURCE_BIT | CONTACT_BIT;
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn category_mask_spec(
        account: bool,
        resource: bool,
        contact: bool,
    ) -> int {
        if account {
            if resource {
                if contact { 7 } else { 3 }
            } else if contact {
                5
            } else {
                1
            }
        } else if resource {
            if contact { 6 } else { 2 }
        } else if contact {
            4
        } else {
            0
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(account: bool, resource: bool, contact: bool) -> u8{mask:
        mask == if account {
            if resource { if contact { 7 } else { 3 } } else { if contact { 5 } else { 1 } }
        } else {
            if resource { if contact { 6 } else { 2 } } else { if contact { 4 } else { 0 } }
        }
    })
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(mask => ensures mask == category_mask_spec(account, resource, contact))
)]
pub(crate) fn category_mask(account: bool, resource: bool, contact: bool) -> u8 {
    if account {
        if resource {
            if contact { 7 } else { 3 }
        } else if contact {
            5
        } else {
            1
        }
    } else if resource {
        if contact { 6 } else { 2 }
    } else if contact {
        4
    } else {
        0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(mask: u8, bit: u8) -> bool[
        (bit == 1 && mask % 2 == 1)
            || (bit == 2 && mask % 4 >= 2)
            || (bit == 4 && mask % 8 >= 4)
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(present => ensures present == ((bit == 1 && mask % 2 == 1) || (bit == 2 && mask % 4 >= 2) || (bit == 4 && mask % 8 >= 4)))
)]
pub(crate) fn contains_category(mask: u8, bit: u8) -> bool {
    match bit {
        ACCOUNT_BIT => mask % 2 == 1,
        RESOURCE_BIT => mask % 4 >= 2,
        CONTACT_BIT => mask % 8 >= 4,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppliedRedactions {
    mask: u8,
}

impl AppliedRedactions {
    pub(crate) const fn from_mask(mask: u8) -> Self {
        Self {
            mask: mask & ALL_CATEGORIES,
        }
    }

    #[must_use]
    pub const fn category_mask(self) -> u8 {
        self.mask
    }

    #[must_use]
    pub fn includes(self, category: RedactionCategory) -> bool {
        contains_category(self.mask, category.bit())
    }

    #[must_use]
    pub const fn categories(self) -> AppliedCategoryIter {
        AppliedCategoryIter {
            mask: self.mask,
            next: ACCOUNT_BIT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RedactionCategory {
    AccountIdentifier,
    ResourceIdentifier,
    ContactInformation,
}

impl RedactionCategory {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AccountIdentifier => "account_identifier",
            Self::ResourceIdentifier => "resource_identifier",
            Self::ContactInformation => "contact_information",
        }
    }

    const fn bit(self) -> u8 {
        match self {
            Self::AccountIdentifier => ACCOUNT_BIT,
            Self::ResourceIdentifier => RESOURCE_BIT,
            Self::ContactInformation => CONTACT_BIT,
        }
    }
}

const CATEGORY_BITS: [u8; 3] = [ACCOUNT_BIT, RESOURCE_BIT, CONTACT_BIT];

#[derive(Clone, Copy, Debug)]
pub struct AppliedCategoryIter {
    mask: u8,
    next: u8,
}

impl Iterator for AppliedCategoryIter {
    type Item = RedactionCategory;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.next;
        let selected = CATEGORY_BITS
            .into_iter()
            .filter(|candidate| *candidate >= start)
            .find(|candidate| contains_category(self.mask, *candidate));
        let Some(bit) = selected else {
            self.next = CONTACT_BIT.checked_add(1)?;
            return None;
        };
        self.next = if bit < CONTACT_BIT {
            bit.checked_mul(2)?
        } else {
            CONTACT_BIT.checked_add(1)?
        };
        match bit {
            ACCOUNT_BIT => Some(RedactionCategory::AccountIdentifier),
            RESOURCE_BIT => Some(RedactionCategory::ResourceIdentifier),
            CONTACT_BIT => Some(RedactionCategory::ContactInformation),
            _ => None,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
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

    pub(crate) proof fn policy_rejects_coverage_removal(remove_coverage: bool, remove_severity: bool)
        requires remove_coverage || remove_severity
        ensures !policy_permitted_spec(remove_coverage, remove_severity)
    {
    }
}

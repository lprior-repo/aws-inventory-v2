#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn disposition_spec(
        owner: &str,
        team: &str,
        unowned: bool,
        unknown: bool,
        conflicting: bool,
    ) -> int {
        if unknown { 2 }
        else if conflicting { 3 }
        else if unowned { 1 }
        else if owner@.len() > 0 && team@.len() > 0 { 0 }
        else { 1 }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i64::MIN as int <= total as int + amount as int <= i64::MAX as int),
    result.is_some() ==> result.unwrap() as int == total as int + amount as int,
))]
pub fn checked_add_cents(total: i64, amount: i64) -> Option<i64> {
    total.checked_add(amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == disposition_spec(owner, team, unowned, unknown, conflicting),
    unknown ==> result == 2,
    !unknown && conflicting ==> result == 3,
    !unknown && !conflicting && unowned ==> result == 1,
    !unknown && !conflicting && !unowned && owner@.len() > 0 && team@.len() > 0 ==> result == 0,
))]
pub fn disposition_code(
    owner: &str,
    team: &str,
    unowned: bool,
    unknown: bool,
    conflicting: bool,
) -> u8 {
    if unknown {
        2
    } else if conflicting {
        3
    } else if unowned || owner.is_empty() || team.is_empty() {
        1
    } else {
        0
    }
}

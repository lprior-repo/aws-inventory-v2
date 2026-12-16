#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(present: bool, expected: u32, observed: u32) -> bool[(present && observed == expected) || (!present && observed == 0)]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures
    fits == if present { observed == expected } else { observed == 0 },
))]
pub(crate) fn count_fits(present: bool, expected: u32, observed: u32) -> bool {
    if present {
        observed == expected
    } else {
        observed == 0
    }
}

#[cfg_attr(flux, flux::sig(fn(base: u32, head: u32) -> i64[head - base]))]
#[cfg_attr(inventory_verus, verus_spec(difference => ensures
    difference == (head as int) - (base as int),
))]
pub(crate) fn count_delta(base: u32, head: u32) -> i64 {
    i64::from(head) - i64::from(base)
}

#[cfg_attr(inventory_verus, verus_spec(counted => ensures
    counted.is_some() == (len as int <= 4294967295),
    counted.is_some() ==> counted.unwrap() as int == len as int,
))]
pub(crate) fn checked_count(len: usize) -> Option<u32> {
    u32::try_from(len).ok()
}

#[cfg_attr(inventory_verus, verus_spec(total_next => ensures
    total_next.is_some() == (total as int + add as int <= 4294967295),
    total_next.is_some() ==> total_next.unwrap() as int == total as int + add as int,
))]
pub(crate) fn checked_sum(total: u32, add: usize) -> Option<u32> {
    checked_count(add).and_then(|count| total.checked_add(count))
}

/// A resource identity is comparable only when its scope and its kind are fully
/// known on both sides. Anything else is unproven, never added, removed or equal.
#[cfg_attr(flux, flux::sig(fn(scope_base: bool, scope_head: bool, kind_base: bool, kind_head: bool) -> bool[scope_base && scope_head && kind_base && kind_head]))]
#[cfg_attr(inventory_verus, verus_spec(comparable => ensures
    comparable == (scope_base && scope_head && kind_base && kind_head),
))]
pub(crate) fn comparable(
    scope_base: bool,
    scope_head: bool,
    kind_base: bool,
    kind_head: bool,
) -> bool {
    scope_base && scope_head && kind_base && kind_head
}

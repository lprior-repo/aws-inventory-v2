#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionMode {
    Full,
    Sampled,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Absent,
    Present(u32),
    Unsupported,
    Truncated(u32),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindDelta {
    Changed(i64),
    Unchanged,
    Unproven,
    Unsupported,
    LimitReached,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures
    same == match (base, head) {
        (CollectionMode::Full, CollectionMode::Full) => true,
        (CollectionMode::Sampled, CollectionMode::Sampled) => true,
        (CollectionMode::Full, CollectionMode::Sampled) => false,
        (CollectionMode::Sampled, CollectionMode::Full) => false,
    },
))]
pub(crate) fn reproduction_modes_match(base: CollectionMode, head: CollectionMode) -> bool {
    match (base, head) {
        (CollectionMode::Full, CollectionMode::Full)
        | (CollectionMode::Sampled, CollectionMode::Sampled) => true,
        (CollectionMode::Full, CollectionMode::Sampled)
        | (CollectionMode::Sampled, CollectionMode::Full) => false,
    }
}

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

#[cfg_attr(inventory_verus, verus_spec(count => ensures
    count as int == match presence {
        Presence::Present(n) => n as int,
        Presence::Absent | Presence::Unsupported | Presence::Truncated(_) => 0,
    },
))]
pub(crate) fn effective(presence: Presence) -> u32 {
    match presence {
        Presence::Present(count) => count,
        Presence::Absent | Presence::Unsupported | Presence::Truncated(_) => 0,
    }
}

#[cfg_attr(flux, flux::sig(fn(base: u32, head: u32) -> Option<i64>))]
#[cfg_attr(inventory_verus, verus_spec(difference => ensures
    difference.is_some(),
    difference.unwrap() as int == (head as int) - (base as int),
))]
pub(crate) fn count_delta(base: u32, head: u32) -> Option<i64> {
    i64::from(head).checked_sub(i64::from(base))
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
    match checked_count(add) {
        Some(count) => total.checked_add(count),
        None => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(mapped: bool, groups_proven: bool, known_base: bool, known_head: bool) -> bool[mapped && groups_proven && known_base && known_head]))]
#[cfg_attr(inventory_verus, verus_spec(comparable => ensures
    comparable == (mapped && groups_proven && known_base && known_head),
))]
pub(crate) fn comparable(
    mapped: bool,
    groups_proven: bool,
    known_base: bool,
    known_head: bool,
) -> bool {
    mapped && groups_proven && known_base && known_head
}

#[cfg_attr(flux, flux::sig(fn(mapped: bool, services_proven: bool, identity_unproven: bool) -> bool[mapped && services_proven && !identity_unproven]))]
#[cfg_attr(inventory_verus, verus_spec(proven => ensures
    proven == (mapped && services_proven && !identity_unproven),
))]
pub(crate) fn kind_proven(mapped: bool, services_proven: bool, identity_unproven: bool) -> bool {
    mapped && services_proven && !identity_unproven
}

#[cfg(inventory_verus)]
verus! {
pub(crate) closed spec fn observed_count(presence: Presence) -> int {
    match presence {
        Presence::Present(n) => n as int,
        _ => 0,
    }
}
}

#[cfg_attr(inventory_verus, verus_spec(delta => ensures
    delta == Some(match (base, head) {
        (None, _) | (_, None) => KindDelta::Unobserved,
        (Some(Presence::Unsupported), _) | (_, Some(Presence::Unsupported)) => KindDelta::Unsupported,
        (Some(Presence::Truncated(_)), _) | (_, Some(Presence::Truncated(_))) => KindDelta::LimitReached,
        (Some(left), Some(right)) => {
            let difference = observed_count(right) - observed_count(left);
            if !proven {
                KindDelta::Unproven
            } else if difference == 0 {
                KindDelta::Unchanged
            } else {
                KindDelta::Changed(difference as i64)
            }
        },
    }),
))]
pub(crate) fn kind_delta(
    proven: bool,
    base: Option<Presence>,
    head: Option<Presence>,
) -> Option<KindDelta> {
    Some(match (base, head) {
        (None, _) | (_, None) => KindDelta::Unobserved,
        (Some(Presence::Unsupported), _) | (_, Some(Presence::Unsupported)) => {
            KindDelta::Unsupported
        }
        (Some(Presence::Truncated(_)), _) | (_, Some(Presence::Truncated(_))) => {
            KindDelta::LimitReached
        }
        (Some(_), Some(_)) if !proven => KindDelta::Unproven,
        (Some(present_base), Some(present_head)) => {
            match count_delta(effective(present_base), effective(present_head))? {
                0 => KindDelta::Unchanged,
                change => KindDelta::Changed(change),
            }
        }
    })
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) const OPERATIONAL_ASSIGNED: u8 = 0;
pub(crate) const OPERATIONAL_UNOWNED: u8 = 1;
pub(crate) const OPERATIONAL_UNKNOWN: u8 = 2;
pub(crate) const OPERATIONAL_CONFLICTING: u8 = 3;
pub(crate) const CANDIDATE_CONFLICTS: u8 = 2;

#[cfg_attr(flux, flux::sig(fn(has_owner: bool, complete: bool, has_conflict: bool) -> u8{v: v <= 3}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if has_conflict { 3u8 } else if has_owner { 0u8 } else if complete { 1u8 } else { 2u8 },
))]
pub(crate) fn owner_resolution_code(has_owner: bool, complete: bool, has_conflict: bool) -> u8 {
    if has_conflict {
        return 3;
    }
    if has_owner {
        return 0;
    }
    if complete {
        return 1;
    }
    2
}

#[cfg_attr(flux, flux::sig(fn(has_override: bool, override_rank: u8, has_tag: bool, tag_rank: u8, complete: bool, conflict: bool) -> u8{v: v <= 4}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if has_override && (!has_tag || override_rank <= tag_rank) { 0u8 } else if conflict { 3u8 } else if !complete { 4u8 } else if has_tag { 1u8 } else { 2u8 },
))]
pub(crate) fn candidate_selection_code(
    has_override: bool,
    override_rank: u8,
    has_tag: bool,
    tag_rank: u8,
    complete: bool,
    conflict: bool,
) -> u8 {
    if has_override && (!has_tag || override_rank <= tag_rank) {
        return 0;
    }
    if conflict {
        return 3;
    }
    if !complete {
        return 4;
    }
    if has_tag {
        return 1;
    }
    2
}

#[cfg_attr(flux, flux::sig(fn(selected: u8, candidate: u8, same_owner: bool) -> u8{v: v <= 2}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if candidate > selected { 0u8 }
        else if same_owner { 1u8 }
        else { 2u8 },
))]
pub(crate) fn candidate_relation_code(selected: u8, candidate: u8, same_owner: bool) -> u8 {
    if candidate > selected {
        0u8
    } else if same_owner {
        1u8
    } else {
        2u8
    }
}

#[cfg_attr(flux, flux::sig(fn(has_owner: bool, complete: bool, has_conflict: bool, assignment_permitted: bool) -> u8{v: v <= 4}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !assignment_permitted { 4u8 }
        else if has_conflict { 3u8 }
        else if has_owner { 0u8 }
        else if complete { 1u8 }
        else { 2u8 },
))]
pub(crate) fn operational_owner_status_code(
    has_owner: bool,
    complete: bool,
    has_conflict: bool,
    assignment_permitted: bool,
) -> u8 {
    if !assignment_permitted {
        4
    } else {
        owner_resolution_code(has_owner, complete, has_conflict)
    }
}

#[cfg_attr(flux, flux::sig(fn(status: u8) -> bool[status == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (status == 0u8),
))]
pub(crate) fn owner_exposure_admitted(status: u8) -> bool {
    status == 0
}

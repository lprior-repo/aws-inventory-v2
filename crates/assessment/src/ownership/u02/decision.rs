#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(chars: usize, max_chars: usize, has_control: bool) -> bool[chars > 0 && chars <= max_chars && !has_control]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (chars > 0 && chars <= max_chars && !has_control),
))]
pub(super) fn owner_id_admitted(
    chars: usize,
    max_chars: usize,
    has_control: bool,
) -> bool {
    chars > 0 && chars <= max_chars && !has_control
}

#[cfg_attr(flux, flux::sig(fn(chars: usize, bytes: usize, max_bytes: usize, has_control: bool) -> bool[chars > 0 && bytes <= max_bytes && !has_control]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (chars > 0 && bytes <= max_bytes && !has_control),
))]
pub(super) fn source_ref_admitted(
    chars: usize,
    bytes: usize,
    max_bytes: usize,
    has_control: bool,
) -> bool {
    chars > 0 && bytes <= max_bytes && !has_control
}

#[cfg_attr(flux, flux::sig(fn(configured: &str, observed: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(matched => ensures matched == (configured@ == observed@),))]
pub(super) fn exact_identifier_match(configured: &str, observed: &str) -> bool {
    configured == observed
}

#[cfg_attr(flux, flux::sig(fn(current: u8, next: u8) -> u8{v: v <= current && v <= next}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if current <= next { current } else { next },
))]
pub(super) fn minimum_priority(current: u8, next: u8) -> u8 {
    if current <= next { current } else { next }
}

#[cfg_attr(flux, flux::sig(fn(candidate: u8, selected: u8) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(lower => ensures lower == (candidate > selected),))]
pub(super) fn priority_is_lower_precedence(candidate: u8, selected: u8) -> bool {
    candidate > selected
}

#[cfg_attr(flux, flux::sig(fn(left: &str, right: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(conflict => ensures conflict == (left@ != right@),))]
pub(super) fn owners_conflict(left: &str, right: &str) -> bool {
    left != right
}

#[cfg_attr(flux, flux::sig(fn(has_owner: bool, complete: bool, has_conflict: bool) -> u8{v: v <= 3}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if has_conflict { 3u8 } else if has_owner { 0u8 } else if complete { 1u8 } else { 2u8 },
))]
pub(super) fn owner_resolution_code(
    has_owner: bool,
    complete: bool,
    has_conflict: bool,
) -> u8 {
    if has_conflict {
        3
    } else if has_owner {
        0
    } else if complete {
        1
    } else {
        2
    }
}

#[cfg_attr(flux, flux::sig(fn(has_override: bool, override_rank: u8, has_tag: bool, tag_rank: u8, complete: bool, conflict: bool) -> u8{v: v <= 4}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if has_override && (!has_tag || override_rank <= tag_rank) { 0u8 } else if conflict { 3u8 } else if !complete { 4u8 } else if has_tag { 1u8 } else { 2u8 },
))]
pub(super) fn candidate_selection_code(
    has_override: bool,
    override_rank: u8,
    has_tag: bool,
    tag_rank: u8,
    complete: bool,
    conflict: bool,
) -> u8 {
    if has_override && (!has_tag || override_rank <= tag_rank) {
        0
    } else if conflict {
        3
    } else if !complete {
        4
    } else if has_tag {
        1
    } else {
        2
    }
}

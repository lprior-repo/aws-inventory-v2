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

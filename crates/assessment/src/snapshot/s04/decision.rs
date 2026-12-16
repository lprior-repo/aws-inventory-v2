#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) const MAX_TAGS: usize = 100;

#[inline]
#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 3]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((code as int) <= 3))
)]
pub(crate) fn coverage_code_valid(code: u8) -> bool {
    code <= 3
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 1]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((code as int) <= 1))
)]
pub(crate) fn source_code_valid(code: u8) -> bool {
    code <= 1
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 100]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((count as int) <= 100))
)]
pub(crate) fn tag_count_valid(count: usize) -> bool {
    count <= MAX_TAGS
}

#[inline]
#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, has_last: bool, observed_at_ms: i64, last_complete_at_ms: i64)
        -> bool[
            observed_at_ms >= 0
            && (!has_last || (last_complete_at_ms >= 0 && last_complete_at_ms <= observed_at_ms))
            && (!complete || (has_last && last_complete_at_ms == observed_at_ms))
        ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == (
        (observed_at_ms as int) >= 0
        && (!has_last || ((last_complete_at_ms as int) >= 0
            && (last_complete_at_ms as int) <= (observed_at_ms as int)))
        && (!complete || (has_last && last_complete_at_ms == observed_at_ms))
    ))
)]
pub(crate) fn timestamp_state_valid(
    complete: bool,
    has_last: bool,
    observed_at_ms: i64,
    last_complete_at_ms: i64,
) -> bool {
    observed_at_ms >= 0
        && (!has_last
            || (last_complete_at_ms >= 0 && last_complete_at_ms <= observed_at_ms))
        && (!complete || (has_last && last_complete_at_ms == observed_at_ms))
}

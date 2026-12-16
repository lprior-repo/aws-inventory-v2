#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) const VERSION: u8 = 1;
pub(crate) const FIELDS: u64 = 10;
pub(crate) const TAG_FIELDS: u64 = 2;

#[inline]
#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 3]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((code as int) <= 3),)
)]
pub(crate) fn coverage_code_valid(code: u8) -> bool {
    code <= 3
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 1]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((code as int) <= 1),)
)]
pub(crate) fn source_code_valid(code: u8) -> bool {
    code <= 1
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(version: u8) -> bool[version == 1]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((version as int) == 1),)
)]
pub(crate) fn version_valid(version: u8) -> bool {
    version == 1
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(fields: u64) -> bool[fields == 10]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((fields as int) == 10),)
)]
pub(crate) fn field_count_valid(fields: u64) -> bool {
    fields == 10
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(fields: u64) -> bool[fields == 2]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((fields as int) == 2),)
)]
pub(crate) fn tag_field_count_valid(fields: u64) -> bool {
    fields == 2
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 100]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((count as int) <= 100),)
)]
pub(crate) fn tag_count_valid(count: usize) -> bool {
    count <= 100
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(count: u64) -> bool[count <= 100]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((count as int) <= 100),)
)]
pub(crate) fn raw_tag_count_valid(count: u64) -> bool {
    count <= 100
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(empty: bool, chars: usize, control: bool) -> bool[!empty && chars <= 128 && !control]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == (!empty && (chars as int) <= 128 && !control),)
)]
pub(crate) fn tag_key_shape_valid(empty: bool, chars: usize, control: bool) -> bool {
    !empty && chars <= 128 && !control
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(chars: usize, nul: bool) -> bool[chars <= 256 && !nul]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((chars as int) <= 256 && !nul),)
)]
pub(crate) fn tag_value_shape_valid(chars: usize, nul: bool) -> bool {
    chars <= 256 && !nul
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(previous: i64, observed: i64) -> bool[observed >= previous]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((observed as int) >= (previous as int)),)
)]
pub(crate) fn failed_observation_valid(previous: i64, observed: i64) -> bool {
    observed >= previous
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
    ),)
)]
pub(crate) fn timestamp_state_valid(
    complete: bool,
    has_last: bool,
    observed_at_ms: i64,
    last_complete_at_ms: i64,
) -> bool {
    observed_at_ms >= 0
        && (!has_last || (last_complete_at_ms >= 0 && last_complete_at_ms <= observed_at_ms))
        && (!complete || (has_last && last_complete_at_ms == observed_at_ms))
}

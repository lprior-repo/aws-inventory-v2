#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(length: u64, first_is_ascii_letter: bool, all_ascii_alphanumeric: bool) -> bool[length > 0 && length <= 255 && first_is_ascii_letter && all_ascii_alphanumeric]))]
#[cfg_attr(inventory_verus, verus_spec(admissible => ensures
    admissible == (length > 0 && length <= 255 && first_is_ascii_letter && all_ascii_alphanumeric),
))]
pub(crate) fn logical_id_admissible(
    length: u64,
    first_is_ascii_letter: bool,
    all_ascii_alphanumeric: bool,
) -> bool {
    length > 0 && length <= 255 && first_is_ascii_letter && all_ascii_alphanumeric
}

#[cfg_attr(flux, flux::sig(fn(length: u64, has_type_separator: bool, all_segments_valid: bool) -> bool[length > 0 && length <= 256 && has_type_separator && all_segments_valid]))]
#[cfg_attr(inventory_verus, verus_spec(admissible => ensures
    admissible == (length > 0 && length <= 256 && has_type_separator && all_segments_valid),
))]
pub(crate) fn resource_type_admissible(
    length: u64,
    has_type_separator: bool,
    all_segments_valid: bool,
) -> bool {
    length > 0 && length <= 256 && has_type_separator && all_segments_valid
}

#[cfg_attr(flux, flux::sig(fn(present: bool, is_string: bool, length: u64, controls_absent: bool) -> bool[!present || (is_string && length > 0 && length <= 1024 && controls_absent)]))]
#[cfg_attr(inventory_verus, verus_spec(admissible => ensures
    admissible == (!present || (is_string && length > 0 && length <= 1024 && controls_absent)),
))]
pub(crate) fn physical_id_admissible(
    present: bool,
    is_string: bool,
    length: u64,
    controls_absent: bool,
) -> bool {
    !present || (is_string && length > 0 && length <= 1024 && controls_absent)
}

#[cfg_attr(flux, flux::sig(fn(resources_is_object: bool) -> bool[resources_is_object]))]
#[cfg_attr(inventory_verus, verus_spec(admissible => ensures
    admissible == resources_is_object,
))]
pub(crate) fn resources_map_admissible(resources_is_object: bool) -> bool {
    resources_is_object
}

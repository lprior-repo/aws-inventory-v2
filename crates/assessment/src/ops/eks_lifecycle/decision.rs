#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(major_is_one: bool, minor_is_canonical: bool) -> bool[major_is_one && minor_is_canonical]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (major_is_one && minor_is_canonical),
    )
)]
pub(crate) fn admits_version(major_is_one: bool, minor_is_canonical: bool) -> bool {
    major_is_one && minor_is_canonical
}

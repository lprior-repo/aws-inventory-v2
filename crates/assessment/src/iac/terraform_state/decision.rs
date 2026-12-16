#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code == 1]))]
#[cfg_attr(inventory_verus, verus_spec(mode_is_managed => ensures
    mode_is_managed == (code == 1),
))]
pub(crate) fn mode_is_managed(code: u8) -> bool {
    code == 1
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code == 2]))]
#[cfg_attr(inventory_verus, verus_spec(mode_is_data => ensures
    mode_is_data == (code == 2),
))]
pub(crate) fn mode_is_data(code: u8) -> bool {
    code == 2
}

#[cfg_attr(flux, flux::sig(fn(nonempty: bool, bounded: bool, clean: bool) -> bool[nonempty && bounded && clean]))]
#[cfg_attr(inventory_verus, verus_spec(identity_fields_valid => ensures
    identity_fields_valid == (nonempty && bounded && clean),
))]
pub(crate) fn identity_fields_valid(nonempty: bool, bounded: bool, clean: bool) -> bool {
    nonempty && bounded && clean
}

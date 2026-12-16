#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(major: u16, partition: bool, catalog: bool) -> bool[major == 1 && partition && catalog]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (major == 1 && partition && catalog),
))]
pub(crate) fn compatible(major: u16, partition: bool, catalog: bool) -> bool {
    major == 1 && partition && catalog
}

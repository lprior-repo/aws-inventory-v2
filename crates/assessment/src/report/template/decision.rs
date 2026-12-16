#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) const DISC_EXECUTIVE: u8 = 0;
pub(crate) const DISC_INVENTORY: u8 = 1;
pub(crate) const DISC_FINDINGS: u8 = 2;
pub(crate) const DISC_ACTIONS: u8 = 3;
pub(crate) const UNKNOWN_DISC: u8 = u8::MAX;

#[cfg_attr(flux, flux::sig(fn(disc: u8) -> bool[disc < 4]))]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures accepted == (disc < 4),))]
pub(crate) fn admits_section(disc: u8) -> bool {
    disc < 4
}

#[cfg_attr(flux, flux::sig(fn(d0: u8, d1: u8, d2: u8, d3: u8) -> bool[d0 == 0 && d1 == 1 && d2 == 2 && d3 == 3]))]
#[cfg_attr(inventory_verus, verus_spec(ordered => ensures ordered == (d0 == 0 && d1 == 1 && d2 == 2 && d3 == 3),))]
pub(crate) fn canonical_order(d0: u8, d1: u8, d2: u8, d3: u8) -> bool {
    d0 == 0 && d1 == 1 && d2 == 2 && d3 == 3
}

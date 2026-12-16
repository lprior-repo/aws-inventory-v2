#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(raw_kind: u8) -> u8[if raw_kind == 0 { 0 } else if raw_kind == 1 { 1 } else if raw_kind <= 4 { 2 } else { 3 }]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == if raw_kind == 0 { 0 } else if raw_kind == 1 { 1 } else if raw_kind <= 4 { 2 } else { 3 },
))]
pub fn configured_state(raw_kind: u8) -> u8 {
    match raw_kind {
        0 => 0,
        1 => 1,
        2..=4 => 2,
        _ => 3,
    }
}

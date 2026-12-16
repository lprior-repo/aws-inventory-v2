#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 48 && byte <= 57]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (byte >= 48 && byte <= 57),
))]
pub(crate) fn is_ascii_digit(byte: u8) -> bool {
    byte >= b'0' && byte <= b'9'
}

#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (left.checked_add(right).is_some()),
    result == left.checked_add(right),
))]
pub(crate) fn checked_sum(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

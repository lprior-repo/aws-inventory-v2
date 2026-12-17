#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(byte_len: usize) -> bool[byte_len <= 128]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (byte_len <= 128),
))]
pub fn within_input_bound(byte_len: usize) -> bool {
    byte_len <= 128
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 48 && byte <= 57]))]
#[cfg_attr(inventory_verus, verus_spec(digit => ensures
    digit == (byte >= 48u8 && byte <= 57u8),
))]
pub fn is_ascii_digit(byte: u8) -> bool {
    if byte < b'0' {
        return false;
    }
    byte <= b'9'
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte == 46]))]
#[cfg_attr(inventory_verus, verus_spec(point => ensures
    point == (byte == 46u8),
))]
pub fn is_decimal_point(byte: u8) -> bool {
    byte == 46
}

#[cfg_attr(flux, flux::sig(fn(digits: u32) -> bool[digits < 38]))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == (digits < 38u32),
))]
pub fn within_digit_limit(digits: u32) -> bool {
    digits < 38
}

#[cfg_attr(flux, flux::sig(fn(scale: u32) -> bool[scale < 6]))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == (scale < 6u32),
))]
pub fn within_scale_limit(scale: u32) -> bool {
    scale < 6
}

#[cfg_attr(flux, flux::sig(fn(present: bool) -> bool[present]))]
#[cfg_attr(inventory_verus, verus_spec(known => ensures
    known == present,
))]
pub fn usage_is_known(present: bool) -> bool {
    present
}

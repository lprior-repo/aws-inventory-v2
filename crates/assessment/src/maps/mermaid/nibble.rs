//! Dependency-free encoding decisions shared by the Mermaid exporter and
//! its standalone Flux/Verus proof harnesses.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(value: u8) -> Option<u8[value]>[value <= 15]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(nibble => ensures
    nibble.is_Some() == (value <= 15),
    nibble matches Some(digit) ==> digit as int == value as int,
    nibble.is_none() ==> value > 0x0f,
))]
pub(crate) const fn checked_nibble(value: u8) -> Option<u8> {
    if value > 0x0f { None } else { Some(value) }
}

#[cfg_attr(flux, flux::sig(fn(value: u8) -> Option<u8{v: (48 <= v && v <= 57) || (65 <= v && v <= 70)}>[value <= 15]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(digit => ensures
    digit.is_Some() == (value <= 15),
    digit matches Some(encoded) ==> (encoded >= 48 && encoded <= 57) || (encoded >= 65 && encoded <= 70),
    digit matches Some(encoded) ==> encoded as int == if value <= 9 {
        48 + value as int
    } else {
        55 + value as int
    },
))]
pub(crate) const fn uppercase_hex_digit(value: u8) -> Option<u8> {
    if value > 0x0f {
        None
    } else if value <= 9 {
        b'0'.checked_add(value)
    } else {
        match value.checked_sub(10) {
            Some(offset) => b'A'.checked_add(offset),
            None => None,
        }
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(
        fn(account: usize, region: usize, kind: usize, id: usize)
            -> Option<usize{v: v == 4 + account + account + region + region + kind + kind + id + id}>
    )
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(length => ensures
    length.is_Some() ==> length.unwrap() as int
        == 4 + account as int + account as int + region as int + region as int
            + kind as int + kind as int + id as int + id as int,
))]
pub(crate) fn identity_encoding_len(
    account: usize,
    region: usize,
    kind: usize,
    id: usize,
) -> Option<usize> {
    4usize
        .checked_add(account)?
        .checked_add(account)?
        .checked_add(region)?
        .checked_add(region)?
        .checked_add(kind)?
        .checked_add(kind)?
        .checked_add(id)?
        .checked_add(id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn checked_nibble_fails_closed_above_nibble_range() {
        assert_eq!(super::checked_nibble(0x00), Some(0x00));
        assert_eq!(super::checked_nibble(0x0f), Some(0x0f));
        assert_eq!(super::checked_nibble(0x10), None);
        assert_eq!(super::checked_nibble(0xff), None);
    }

    #[test]
    fn identity_encoding_length_accounts_for_delimiters_and_hex_bytes() {
        assert_eq!(super::identity_encoding_len(0, 0, 0, 0), Some(4));
        assert_eq!(super::identity_encoding_len(1, 2, 3, 4), Some(24));
        assert_eq!(super::identity_encoding_len(usize::MAX, 0, 0, 0), None);
    }
}

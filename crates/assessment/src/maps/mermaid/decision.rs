#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::snapshot::s05::ResolutionStatus;

#[cfg_attr(flux, flux::sig(fn(status: ResolutionStatus) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(unknown => ensures
    unknown == (status != ResolutionStatus::VerifiedResolved),
))]
pub(super) const fn unknown_style(status: ResolutionStatus) -> bool {
    !matches!(status, ResolutionStatus::VerifiedResolved)
}

#[cfg_attr(flux, flux::sig(fn(status: ResolutionStatus, has_target: bool) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (unknown_style(status) != has_target),
))]
pub(super) const fn route_endpoints_consistent(
    status: ResolutionStatus,
    has_target: bool,
) -> bool {
    unknown_style(status) != has_target
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(safe => ensures
    safe == (byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'_' || byte == b'.'),
))]
pub(super) const fn safe_label_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'_' | b'.')
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> usize[byte as usize % 16]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(digit => ensures digit == byte as int % 16))]
pub(super) const fn hex_digit(byte: u8) -> usize {
    (byte & 0x0f) as usize
}

#[cfg_attr(flux, flux::sig(fn(parts: [usize; 4]) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(length => ensures
    length.is_Some() ==> length.unwrap() as int
        == 4 + 2 * (parts[0] as int + parts[1] as int + parts[2] as int + parts[3] as int),
))]
pub(super) fn identity_encoding_len(parts: [usize; 4]) -> Option<usize> {
    parts.into_iter().try_fold(0usize, |total, part| {
        total.checked_add(1)?.checked_add(part.checked_mul(2)?)
    })
}

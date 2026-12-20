#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) use super::nibble::checked_nibble;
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
pub(super) const fn route_endpoints_consistent(status: ResolutionStatus, has_target: bool) -> bool {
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

pub(super) use super::nibble::identity_encoding_len;

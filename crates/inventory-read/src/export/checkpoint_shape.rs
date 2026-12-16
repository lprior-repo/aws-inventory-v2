//! Shape of the saved continuation for a live export checkpoint.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[inline]
#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, rows: u64, has_next: bool) -> bool[
        has_next == (!complete && rows > 0)
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (has_next == (!complete && rows > 0)),
))]
pub(crate) fn cursor_shape_valid(complete: bool, rows: u64, has_next: bool) -> bool {
    has_next == (!complete && rows > 0)
}

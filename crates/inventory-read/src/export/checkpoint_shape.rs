//! Shape of the saved continuation for a live export checkpoint.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[inline]
#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, rows: u64, has_next: bool) -> bool[
        if complete { !has_next } else { rows == 0 || has_next }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == ((complete ==> !has_next) && ((!complete && rows > 0) ==> has_next)),
))]
pub(crate) fn cursor_shape_valid(complete: bool, rows: u64, has_next: bool) -> bool {
    !(complete && has_next) && (complete || rows == 0 || has_next)
}

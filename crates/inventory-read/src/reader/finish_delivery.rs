//! Release the pending page only on the consuming finish's successful result.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[inline]
#[cfg_attr(inventory_verus, verus_spec(delivery => ensures
    match finish {
        Ok(()) => delivery == Ok(page),
        Err(error) => delivery == Err(error),
    },
))]
pub(super) fn release<T, E>(page: T, finish: Result<(), E>) -> Result<T, E> {
    finish?;
    Ok(page)
}

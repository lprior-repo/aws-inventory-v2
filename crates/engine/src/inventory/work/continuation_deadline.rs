//! Arithmetic shared by checked retained lease transitions; database state and
//! transaction ownership are enforced by the caller.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(observed: i64, keep: i64, current: i64)
    -> Option<i64[if observed + keep > current + 1 { observed + keep } else { current + 1 }]>
        [i64::MIN <= observed + keep && observed + keep <= i64::MAX && i64::MIN <= current + 1 && current + 1 <= i64::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(deadline => ensures
    deadline.is_some() == (
        i64::MIN as int <= observed as int + keep as int
        && observed as int + keep as int <= i64::MAX as int
        && current as int + 1 <= i64::MAX as int
    ),
    deadline.is_some() ==> deadline.unwrap() as int == (
        if observed as int + keep as int > current as int + 1 {
            observed as int + keep as int
        } else {
            current as int + 1
        }
    ),
))]
pub(super) fn continuation_deadline(observed: i64, keep: i64, current: i64) -> Option<i64> {
    let fresh = observed.checked_add(keep)?;
    let past_old = current.checked_add(1)?;
    Some(if fresh > past_old { fresh } else { past_old })
}

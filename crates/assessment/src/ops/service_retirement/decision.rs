#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(fields_present: bool, effective_present: bool) -> bool[fields_present && effective_present]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (fields_present && effective_present),
    )
)]
pub(crate) fn admits_notice(fields_present: bool, effective_present: bool) -> bool {
    fields_present && effective_present
}

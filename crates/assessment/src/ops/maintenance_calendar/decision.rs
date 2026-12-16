#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(known: bool, valid: bool) -> bool[result == (known && valid)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (known && valid),
))]
pub(crate) const fn publish_dated_entry(known: bool, valid: bool) -> bool {
    known && valid
}
#[cfg(kani)]
mod verification {
    use super::publish_dated_entry;

    #[kani::proof]
    fn known_valid_date_is_publishable() {
        let known: bool = kani::any();
        let valid: bool = kani::any();
        kani::assume(known);
        kani::assume(valid);
        assert!(publish_dated_entry(known, valid));
        kani::cover!(publish_dated_entry(known, valid));
    }

    #[kani::proof]
    fn unknown_or_invalid_date_is_not_publishable() {
        let known: bool = kani::any();
        let valid: bool = kani::any();
        kani::assume(!known || !valid);
        assert!(!publish_dated_entry(known, valid));
        kani::cover!(!publish_dated_entry(known, valid));
    }
}

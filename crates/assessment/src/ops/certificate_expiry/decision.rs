#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(expiry: Option<i64>) -> bool[expiry.is_some()]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == expiry.is_some(),
))]
pub fn expiry_is_known(expiry: Option<i64>) -> bool {
    expiry.is_some()
}

#[cfg(kani)]
mod verification {
    use super::expiry_is_known;

    #[kani::proof]
    fn expiry_presence_classifies_known_and_missing_values() {
        let expiry: Option<i64> = kani::any();
        kani::cover!(expiry.is_some(), "present expiry reachable");
        kani::cover!(expiry.is_none(), "missing expiry reachable");
        assert_eq!(expiry_is_known(expiry), expiry.is_some());
    }
}

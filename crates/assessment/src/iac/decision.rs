#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(matches: usize) -> bool[matches == 1]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    unique == (matches == 1),
))]
pub(crate) fn one_template_match(matches: usize) -> bool {
    matches == 1
}

#[cfg(kani)]
mod verification {
    use super::one_template_match;

    #[kani::proof]
    fn unique_file_resolution_requires_exactly_one_match() {
        let count: u8 = kani::any();
        let matches = usize::from(count);
        let unique = one_template_match(matches);

        assert_eq!(unique, matches == 1);
        kani::cover!(matches == 0, "missing template");
        kani::cover!(matches == 1, "one supplied template");
        kani::cover!(matches == 2, "ambiguous supplied templates");
        kani::cover!(matches == usize::from(u8::MAX), "maximum bounded count");
    }
}

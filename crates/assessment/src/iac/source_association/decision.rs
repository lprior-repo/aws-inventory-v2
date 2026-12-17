#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    SourceLinked,
    SourceUnknown,
}

#[cfg_attr(flux, flux::sig(fn(path_matches: bool, source_present: bool, kind_matches: bool) -> bool[path_matches && source_present && kind_matches]))]
#[cfg_attr(inventory_verus, verus_spec(linked => ensures
    linked ==> path_matches && source_present && kind_matches,
    !linked ==> !path_matches || !source_present || !kind_matches,
))]
pub(crate) fn source_matches(path_matches: bool, source_present: bool, kind_matches: bool) -> bool {
    path_matches && source_present && kind_matches
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Outcome::SourceLinked) ==> path_matches && source_present && kind_matches,
    (result == Outcome::SourceUnknown) ==> !path_matches || !source_present || !kind_matches,
    path_matches && source_present && kind_matches ==> result == Outcome::SourceLinked,
    (!path_matches || !source_present || !kind_matches) ==> result == Outcome::SourceUnknown,
))]
pub(crate) fn resolve(path_matches: bool, source_present: bool, kind_matches: bool) -> Outcome {
    if source_matches(path_matches, source_present, kind_matches) {
        Outcome::SourceLinked
    } else {
        Outcome::SourceUnknown
    }
}

#[cfg(kani)]
mod verification {
    use super::{Outcome, resolve};

    #[kani::proof]
    fn every_symbolic_identity_gate_controls_source_linking() {
        let path_matches: bool = kani::any();
        let source_present: bool = kani::any();
        let kind_matches: bool = kani::any();
        let result = resolve(path_matches, source_present, kind_matches);

        match result {
            Outcome::SourceLinked => {
                assert!(path_matches);
                assert!(source_present);
                assert!(kind_matches);
                kani::cover!(path_matches && source_present && kind_matches);
            }
            Outcome::SourceUnknown => {
                assert!(!path_matches || !source_present || !kind_matches);
                kani::cover!(!path_matches);
                kani::cover!(!source_present);
                kani::cover!(!kind_matches);
            }
        }
    }
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub(crate) enum SelectionDecision {
    #[cfg_attr(flux, flux::variant(SelectionDecision[0]))]
    MissingSource,
    #[cfg_attr(flux, flux::variant(SelectionDecision[1]))]
    MissingTarget,
    #[cfg_attr(flux, flux::variant(SelectionDecision[2]))]
    Ready,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_present: bool, target_present: bool) -> SelectionDecision[if !source_present { 0 } else if !target_present { 1 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        SelectionDecision::MissingSource => !source_present,
        SelectionDecision::MissingTarget => source_present && !target_present,
        SelectionDecision::Ready => source_present && target_present,
    },
))]
pub(crate) fn classify_selection(
    source_present: bool,
    target_present: bool,
) -> SelectionDecision {
    if !source_present {
        SelectionDecision::MissingSource
    } else if !target_present {
        SelectionDecision::MissingTarget
    } else {
        SelectionDecision::Ready
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(actual: usize, maximum: usize) -> bool[actual <= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (actual <= maximum)))]
pub(crate) const fn output_within_limit(actual: usize, maximum: usize) -> bool {
    actual <= maximum
}

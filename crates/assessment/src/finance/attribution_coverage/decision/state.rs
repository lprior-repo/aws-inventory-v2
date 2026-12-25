#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AttributionCoverageState {
    #[cfg_attr(flux, flux::variant(AttributionCoverageState[0]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(AttributionCoverageState[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(AttributionCoverageState[2]))]
    Complete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(observed_lines: usize, unresolved_lines: usize) -> AttributionCoverageState[
        if observed_lines == 0 { 0 } else if unresolved_lines > 0 { 1 } else { 2 }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    state == if observed_lines == 0 {
        AttributionCoverageState::Unknown
    } else if unresolved_lines > 0 {
        AttributionCoverageState::Partial
    } else {
        AttributionCoverageState::Complete
    },
    observed_lines == 0 ==> state == AttributionCoverageState::Unknown,
    observed_lines > 0 && unresolved_lines > 0
        ==> state == AttributionCoverageState::Partial,
    observed_lines > 0 && unresolved_lines == 0
        ==> state == AttributionCoverageState::Complete,
))]
pub fn coverage_state(observed_lines: usize, unresolved_lines: usize) -> AttributionCoverageState {
    if observed_lines == 0 {
        AttributionCoverageState::Unknown
    } else if unresolved_lines > 0 {
        AttributionCoverageState::Partial
    } else {
        AttributionCoverageState::Complete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(graph_complete: bool, observed_lines: usize, unresolved_lines: usize)
            -> AttributionCoverageState[
            if observed_lines == 0 {
                0
            } else if graph_complete && unresolved_lines == 0 {
                2
            } else {
                1
            }
        ]
    )
)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    state == if graph_complete && observed_lines > 0 && unresolved_lines == 0 {
        AttributionCoverageState::Complete
    } else if observed_lines == 0 {
        AttributionCoverageState::Unknown
    } else {
        AttributionCoverageState::Partial
    },
    observed_lines == 0 ==> state == AttributionCoverageState::Unknown,
    observed_lines > 0 && (!graph_complete || unresolved_lines > 0)
        ==> state == AttributionCoverageState::Partial,
    graph_complete && observed_lines > 0 && unresolved_lines == 0
        ==> state == AttributionCoverageState::Complete,
))]
pub fn attribution_state_for(
    graph_complete: bool,
    observed_lines: usize,
    unresolved_lines: usize,
) -> AttributionCoverageState {
    if observed_lines == 0 {
        AttributionCoverageState::Unknown
    } else if graph_complete && unresolved_lines == 0 {
        AttributionCoverageState::Complete
    } else {
        AttributionCoverageState::Partial
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(matched: i128, unresolved: i128, observed: i128) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result ==> matched as int + unresolved as int == observed as int,
    matched as int + unresolved as int == observed as int ==> result,
))]
pub fn amount_totals_conserve(matched: i128, unresolved: i128, observed: i128) -> bool {
    matched.checked_add(unresolved) == Some(observed)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(matched: usize, unresolved: usize, observed: usize) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result ==> matched as int + unresolved as int == observed as int,
    matched as int + unresolved as int == observed as int ==> result,
))]
pub fn line_counts_conserve(matched: usize, unresolved: usize, observed: usize) -> bool {
    matched.checked_add(unresolved) == Some(observed)
}

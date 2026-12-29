#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "crates/assessment/src/finance/attribution_coverage/decision/state.rs"]
mod production_decision;

use production_decision::AttributionCoverageState;

#[cfg(flux)]
#[flux::sig(fn(observed_lines: usize, unresolved_lines: usize) -> AttributionCoverageState[
    if observed_lines == 0 { 0 } else if unresolved_lines > 0 { 1 } else { 2 }
])]
fn flux_coverage_state(
    observed_lines: usize,
    unresolved_lines: usize,
) -> AttributionCoverageState {
    production_decision::coverage_state(observed_lines, unresolved_lines)
}

#[cfg(flux)]
#[flux::sig(fn(graph_complete: bool, observed_lines: usize, unresolved_lines: usize)
    -> AttributionCoverageState[
        if observed_lines == 0 { 0 } else if graph_complete && unresolved_lines == 0 { 2 } else { 1 }
    ])]
fn flux_graph_aware_coverage_state(
    graph_complete: bool,
    observed_lines: usize,
    unresolved_lines: usize,
) -> AttributionCoverageState {
    production_decision::attribution_state_for(graph_complete, observed_lines, unresolved_lines)
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn coverage_state_matches_the_three_valued_boundary(
        observed: usize,
        unresolved: usize,
    ) -> (state: AttributionCoverageState)
        ensures
            observed == 0 ==> state == AttributionCoverageState::Unknown,
            observed > 0 && unresolved > 0 ==> state == AttributionCoverageState::Partial,
            observed > 0 && unresolved == 0 ==> state == AttributionCoverageState::Complete,
    {
        production_decision::coverage_state(observed, unresolved)
    }

    fn graph_aware_coverage_state_matches_the_boundary(
        graph_complete: bool,
        observed: usize,
        unresolved: usize,
    ) -> (state: AttributionCoverageState)
        ensures
            observed == 0 ==> state == AttributionCoverageState::Unknown,
            observed > 0 && (!graph_complete || unresolved > 0)
                ==> state == AttributionCoverageState::Partial,
            graph_complete && observed > 0 && unresolved == 0
                ==> state == AttributionCoverageState::Complete,
    {
        production_decision::attribution_state_for(graph_complete, observed, unresolved)
    }

    fn amount_conservation_matches_checked_runtime_decision(
        matched: i128,
        unresolved: i128,
        observed: i128,
    ) -> (conserved: bool)
        ensures
            conserved <==> matched as int + unresolved as int == observed as int,
    {
        production_decision::amount_totals_conserve(matched, unresolved, observed)
    }

    fn line_count_conservation_matches_checked_runtime_decision(
        matched: usize,
        unresolved: usize,
        observed: usize,
    ) -> (conserved: bool)
        ensures
            conserved <==> matched as int + unresolved as int == observed as int,
    {
        production_decision::line_counts_conserve(matched, unresolved, observed)
    }

    fn main() {}
}

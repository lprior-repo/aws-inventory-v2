#![feature(proc_macro_hygiene)]

#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-aib081850/crates/assessment/src/finance/cost_explorer_adapter/decision.rs"]
mod cost_explorer_decision;

use vstd::prelude::*;

verus! {

fn response_coverage_decision(has_next_page: bool, points_empty: bool)
    -> (coverage: cost_explorer_decision::CoverageStatus)
    ensures
        (coverage == cost_explorer_decision::CoverageStatus::Partial) == has_next_page,
        (coverage == cost_explorer_decision::CoverageStatus::ObservedEmpty)
            == (!has_next_page && points_empty),
        (coverage == cost_explorer_decision::CoverageStatus::ResponseComplete)
            == (!has_next_page && !points_empty),
{
    cost_explorer_decision::coverage_status(has_next_page, points_empty)
}

fn accepted_grouped_limits_are_really_bounded(
    periods: usize,
    groups: usize,
    dimensions: usize,
    metrics: usize,
) -> (accepted: bool)
    ensures
        accepted == (periods <= 12 && groups <= 16 && dimensions <= 5 && metrics <= 16),
{
    cost_explorer_decision::shape_within_limits(periods, groups, dimensions, metrics)
}

fn amount_bytes_within_contract(bytes: usize) -> (bounded: bool)
    ensures bounded == (bytes <= 128),
{
    cost_explorer_decision::amount_bytes_within_limit(bytes)
}

fn main() {}
}

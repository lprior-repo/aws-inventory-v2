#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/finance/cost_explorer_adapter/decision.rs"]
mod cost_explorer_decision;

use cost_explorer_decision::CoverageStatus;
use vstd::prelude::*;

verus! {

fn coverage_decision_tracks_observation(has_next_page: bool, points_empty: bool) -> (coverage:
    CoverageStatus)
    ensures
        (coverage == CoverageStatus::Partial) == has_next_page,
        (coverage == CoverageStatus::ObservedEmpty) == (!has_next_page && points_empty),
        (coverage == CoverageStatus::ResponseComplete) == (!has_next_page && !points_empty),
{
    cost_explorer_decision::coverage_status(has_next_page, points_empty)
}

fn period_gate_is_the_production_bound(periods: usize) -> (accepted: bool)
    ensures
        accepted == (periods <= cost_explorer_decision::MAX_CE_PERIODS),
{
    cost_explorer_decision::period_count_within_limit(periods)
}

fn group_gate_is_the_production_bound(groups_in_one_period: usize) -> (accepted: bool)
    ensures
        accepted == (groups_in_one_period <= cost_explorer_decision::MAX_CE_GROUPS_PER_PERIOD),
{
    cost_explorer_decision::group_count_within_limit(groups_in_one_period)
}

fn dimension_gate_is_the_production_bound(dimensions: usize) -> (accepted: bool)
    ensures
        accepted == (dimensions <= cost_explorer_decision::MAX_CE_DIMENSIONS),
{
    cost_explorer_decision::dimension_count_within_limit(dimensions)
}

fn metric_gate_is_the_production_bound(metrics_in_one_group: usize) -> (accepted: bool)
    ensures
        accepted == (metrics_in_one_group <= cost_explorer_decision::MAX_CE_METRICS_PER_GROUP),
{
    cost_explorer_decision::metric_count_within_limit(metrics_in_one_group)
}

fn amount_gate_is_the_production_bound(amount_bytes: usize) -> (accepted: bool)
    ensures
        accepted == (amount_bytes <= cost_explorer_decision::MAX_CE_AMOUNT_BYTES),
{
    cost_explorer_decision::amount_bytes_within_limit(amount_bytes)
}

fn keyed_point_admits_only_the_period_bound(keyed_points: usize) -> (admitted: bool)
    ensures
        admitted == (keyed_points <= cost_explorer_decision::MAX_CE_PERIODS),
{
    cost_explorer_decision::period_count_within_limit(keyed_points)
}

fn amount_bytes_gate_rejects_any_oversized_input(bytes: usize) -> (allowed: bool)
    requires
        bytes > cost_explorer_decision::MAX_CE_AMOUNT_BYTES,
    ensures
        !allowed,
{
    cost_explorer_decision::amount_bytes_within_limit(bytes)
}

fn period_gate_rejects_any_oversized_input(periods: usize) -> (allowed: bool)
    requires
        periods > cost_explorer_decision::MAX_CE_PERIODS,
    ensures
        !allowed,
{
    cost_explorer_decision::period_count_within_limit(periods)
}

fn metric_gate_rejects_any_oversized_input(metrics: usize) -> (allowed: bool)
    requires
        metrics > cost_explorer_decision::MAX_CE_METRICS_PER_GROUP,
    ensures
        !allowed,
{
    cost_explorer_decision::metric_count_within_limit(metrics)
}

fn main() {
}

} // verus!

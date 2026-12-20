#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/maps/html/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
verus! {

fn first_gate_matches_symbolic_priority(
    nodes: usize,
    edges: usize,
    labels: usize,
    output: usize,
    max_nodes: usize,
    max_edges: usize,
    max_label_bytes: usize,
    max_output_bytes: usize,
) -> (gate: Option<decision::LimitKind>)
    ensures
        gate == if !(nodes <= max_nodes) {
            Some(decision::LimitKind::Nodes)
        } else if !(edges <= max_edges) {
            Some(decision::LimitKind::Edges)
        } else if !(labels <= max_label_bytes) {
            Some(decision::LimitKind::Labels)
        } else if !(output <= max_output_bytes) {
            Some(decision::LimitKind::Output)
        } else {
            Option::None
        },
{
    decision::first_exceeded_limit(
        nodes,
        edges,
        labels,
        output,
        max_nodes,
        max_edges,
        max_label_bytes,
        max_output_bytes,
    )
}

fn bounded_limit_satisfies_clamp_contract(requested: usize, maximum: usize) -> (bounded: usize)
    ensures
        bounded == if requested < maximum {
            requested
        } else {
            maximum
        },
{
    decision::bounded_limit(requested, maximum)
}

fn within_limit_satisfies_boundary_contract(value: usize, limit: usize) -> (admitted: bool)
    ensures
        admitted == (value <= limit),
{
    decision::within_limit(value, limit)
}

} // verus!

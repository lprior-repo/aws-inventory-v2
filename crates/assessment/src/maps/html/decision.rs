#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(requested: usize, maximum: usize) -> usize[if requested < maximum { requested } else { maximum }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(value =>
        ensures value == if requested < maximum { requested } else { maximum })
)]
pub(crate) const fn bounded_limit(requested: usize, maximum: usize) -> usize {
    if requested < maximum {
        requested
    } else {
        maximum
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(value: usize, limit: usize) -> bool[value <= limit])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (value <= limit))
)]
pub(crate) fn within_limit(value: usize, limit: usize) -> bool {
    value <= limit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum LimitKind {
    Nodes,
    Edges,
    Labels,
    Output,
}

#[allow(clippy::too_many_arguments)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(first_gate =>
        ensures first_gate ==
            if !(nodes <= max_nodes) {
                Some(LimitKind::Nodes)
            } else if !(edges <= max_edges) {
                Some(LimitKind::Edges)
            } else if !(labels <= max_label_bytes) {
                Some(LimitKind::Labels)
            } else if !(output <= max_output_bytes) {
                Some(LimitKind::Output)
            } else {
                Option::None
            })
)]
pub(crate) fn first_exceeded_limit(
    nodes: usize,
    edges: usize,
    labels: usize,
    output: usize,
    max_nodes: usize,
    max_edges: usize,
    max_label_bytes: usize,
    max_output_bytes: usize,
) -> Option<LimitKind> {
    if !within_limit(nodes, max_nodes) {
        return Some(LimitKind::Nodes);
    }
    if !within_limit(edges, max_edges) {
        return Some(LimitKind::Edges);
    }
    if !within_limit(labels, max_label_bytes) {
        return Some(LimitKind::Labels);
    }
    if !within_limit(output, max_output_bytes) {
        return Some(LimitKind::Output);
    }
    Option::None
}

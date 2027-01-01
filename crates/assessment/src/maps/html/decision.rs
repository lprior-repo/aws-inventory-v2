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

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct Dimensions {
    pub nodes: usize,
    pub edges: usize,
    pub labels: usize,
    pub output: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(first_gate =>
        ensures first_gate ==
            if !(actual.nodes <= limits.nodes) {
                Some(LimitKind::Nodes)
            } else if !(actual.edges <= limits.edges) {
                Some(LimitKind::Edges)
            } else if !(actual.labels <= limits.labels) {
                Some(LimitKind::Labels)
            } else if !(actual.output <= limits.output) {
                Some(LimitKind::Output)
            } else {
                Option::None
            })
)]
pub(crate) fn first_exceeded_limit(actual: &Dimensions, limits: &Dimensions) -> Option<LimitKind> {
    if !within_limit(actual.nodes, limits.nodes) {
        return Some(LimitKind::Nodes);
    }
    if !within_limit(actual.edges, limits.edges) {
        return Some(LimitKind::Edges);
    }
    if !within_limit(actual.labels, limits.labels) {
        return Some(LimitKind::Labels);
    }
    if !within_limit(actual.output, limits.output) {
        return Some(LimitKind::Output);
    }
    Option::None
}

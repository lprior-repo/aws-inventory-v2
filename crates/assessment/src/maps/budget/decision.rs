#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{BudgetError, BudgetEstimate, BudgetInput, BudgetLimits, BudgetResource};

#[cfg_attr(
    flux,
    flux::sig(fn(nodes: usize, edges: usize, labels: usize) -> Option<usize>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(output_items => ensures
        output_items.is_some()
            == (nodes as int + edges as int <= usize::MAX as int
                && nodes as int + edges as int + labels as int <= usize::MAX as int),
        output_items.is_some() ==> output_items.unwrap() as int
            == nodes as int + edges as int + labels as int,
    )
)]
pub(super) const fn output_items(nodes: usize, edges: usize, labels: usize) -> Option<usize> {
    match nodes.checked_add(edges) {
        Some(total) => total.checked_add(labels),
        None => None,
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(estimate: usize, limit: usize) -> bool[estimate <= limit])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (estimate <= limit))
)]
pub(super) const fn within_limit(estimate: usize, limit: usize) -> bool {
    estimate <= limit
}

#[cfg_attr(
    flux,
    flux::sig(fn(input: &BudgetInput, limits: &BudgetLimits) -> Result<BudgetEstimate, BudgetError>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        match result {
            Ok(estimate) =>
                estimate.nodes == input.nodes
                    && estimate.edges == input.edges
                    && estimate.labels == input.labels
                    && estimate.output_items as int
                        == input.nodes as int + input.edges as int + input.labels as int
                    && input.nodes <= limits.max_nodes
                    && input.edges <= limits.max_edges
                    && input.labels <= limits.max_labels
                    && estimate.output_items <= limits.max_output_items,
            Err(BudgetError::LimitExceeded {
                resource: BudgetResource::Nodes,
                estimate,
                limit,
            }) =>
                estimate == input.nodes
                    && limit == limits.max_nodes
                    && input.nodes > limits.max_nodes,
            Err(BudgetError::LimitExceeded {
                resource: BudgetResource::Edges,
                estimate,
                limit,
            }) =>
                estimate == input.edges
                    && limit == limits.max_edges
                    && input.nodes <= limits.max_nodes
                    && input.edges > limits.max_edges,
            Err(BudgetError::LimitExceeded {
                resource: BudgetResource::Labels,
                estimate,
                limit,
            }) =>
                estimate == input.labels
                    && limit == limits.max_labels
                    && input.nodes <= limits.max_nodes
                    && input.edges <= limits.max_edges
                    && input.labels > limits.max_labels,
            Err(BudgetError::LimitExceeded {
                resource: BudgetResource::OutputItems,
                estimate,
                limit,
            }) =>
                estimate as int
                    == input.nodes as int + input.edges as int + input.labels as int
                    && limit == limits.max_output_items
                    && input.nodes <= limits.max_nodes
                    && input.edges <= limits.max_edges
                    && input.labels <= limits.max_labels
                    && input.nodes as int + input.edges as int + input.labels as int
                        <= usize::MAX as int
                    && estimate > limits.max_output_items,
            Err(BudgetError::ArithmeticOverflow) =>
                input.nodes <= limits.max_nodes
                    && input.edges <= limits.max_edges
                    && input.labels <= limits.max_labels
                    && input.nodes as int + input.edges as int + input.labels as int
                        > usize::MAX as int,
        }
    )
)]
pub(super) const fn estimate_budget(
    input: &BudgetInput,
    limits: &BudgetLimits,
) -> Result<BudgetEstimate, BudgetError> {
    if !within_limit(input.nodes, limits.max_nodes) {
        return Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate: input.nodes,
            limit: limits.max_nodes,
        });
    }
    if !within_limit(input.edges, limits.max_edges) {
        return Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Edges,
            estimate: input.edges,
            limit: limits.max_edges,
        });
    }
    if !within_limit(input.labels, limits.max_labels) {
        return Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Labels,
            estimate: input.labels,
            limit: limits.max_labels,
        });
    }
    let Some(output_items) = output_items(input.nodes, input.edges, input.labels) else {
        return Err(BudgetError::ArithmeticOverflow);
    };
    if !within_limit(output_items, limits.max_output_items) {
        return Err(BudgetError::LimitExceeded {
            resource: BudgetResource::OutputItems,
            estimate: output_items,
            limit: limits.max_output_items,
        });
    }
    Ok(BudgetEstimate {
        nodes: input.nodes,
        edges: input.edges,
        labels: input.labels,
        output_items,
    })
}

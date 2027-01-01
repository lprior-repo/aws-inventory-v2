#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;

#[cfg(kani)]
#[path = "budget/proofs.rs"]
mod proofs;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetInput {
    pub nodes: usize,
    pub edges: usize,
    pub labels: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetLimits {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_labels: usize,
    pub max_output_items: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetEstimate {
    pub nodes: usize,
    pub edges: usize,
    pub labels: usize,
    pub output_items: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetResource {
    Nodes,
    Edges,
    Labels,
    OutputItems,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
pub enum BudgetError {
    #[cfg_attr(
        not(inventory_verus),
        error("{resource:?} estimate {estimate} exceeds limit {limit}")
    )]
    LimitExceeded {
        resource: BudgetResource,
        estimate: usize,
        limit: usize,
    },
    #[cfg_attr(not(inventory_verus), error("output estimate arithmetic overflow"))]
    ArithmeticOverflow,
}

#[cfg_attr(
    flux,
    flux::sig(fn(input: BudgetInput, limits: BudgetLimits) -> Result<BudgetEstimate, BudgetError>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
pub const fn estimate_budget(
    input: BudgetInput,
    limits: BudgetLimits,
) -> Result<BudgetEstimate, BudgetError> {
    decision::estimate_budget(&input, &limits)
}

const _: () = {
    let zero_limit_rejection = estimate_budget(
        BudgetInput {
            nodes: 1,
            edges: 0,
            labels: 0,
        },
        BudgetLimits {
            max_nodes: 0,
            max_edges: 0,
            max_labels: 0,
            max_output_items: 0,
        },
    );
    assert!(matches!(
        zero_limit_rejection,
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate: 1,
            limit: 0,
        })
    ));

    let adjacent_limit_rejection = estimate_budget(
        BudgetInput {
            nodes: 2,
            edges: 0,
            labels: 0,
        },
        BudgetLimits {
            max_nodes: 1,
            max_edges: 0,
            max_labels: 0,
            max_output_items: 0,
        },
    );
    assert!(matches!(
        adjacent_limit_rejection,
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate: 2,
            limit: 1,
        })
    ));
};

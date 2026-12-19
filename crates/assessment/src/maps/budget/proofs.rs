use super::decision::output_items;
use super::{
    BudgetError, BudgetEstimate, BudgetInput, BudgetLimits, BudgetResource, estimate_budget,
};

#[kani::proof]
fn checked_output_sum_rejects_overflow() {
    let nodes: usize = kani::any();
    let edges: usize = kani::any();
    let labels: usize = kani::any();
    let sum = nodes
        .checked_add(edges)
        .and_then(|partial| partial.checked_add(labels));
    assert_eq!(output_items(nodes, edges, labels), sum);
    match sum {
        None => {
            assert_eq!(
                estimate_budget(
                    BudgetInput {
                        nodes,
                        edges,
                        labels
                    },
                    BudgetLimits {
                        max_nodes: usize::MAX,
                        max_edges: usize::MAX,
                        max_labels: usize::MAX,
                        max_output_items: usize::MAX,
                    },
                ),
                Err(BudgetError::ArithmeticOverflow)
            );
            assert_eq!(
                estimate_budget(
                    BudgetInput {
                        nodes: 2,
                        edges: 3,
                        labels: 4
                    },
                    BudgetLimits {
                        max_nodes: 2,
                        max_edges: 3,
                        max_labels: 4,
                        max_output_items: 9,
                    },
                ),
                Ok(BudgetEstimate {
                    nodes: 2,
                    edges: 3,
                    labels: 4,
                    output_items: 9,
                })
            );
            kani::cover!(sum.is_none(), "checked output sum overflow is reachable");
        }
        Some(_) => {}
    }
}

#[kani::proof]
fn zero_and_adjacent_limits_reject_or_accept() {
    let zero_limits = BudgetLimits {
        max_nodes: 0,
        max_edges: 0,
        max_labels: 0,
        max_output_items: 0,
    };
    assert_eq!(
        estimate_budget(
            BudgetInput {
                nodes: 1,
                edges: 0,
                labels: 0
            },
            zero_limits,
        ),
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate: 1,
            limit: 0,
        })
    );
    assert_eq!(
        estimate_budget(
            BudgetInput {
                nodes: 0,
                edges: 1,
                labels: 0
            },
            zero_limits,
        ),
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Edges,
            estimate: 1,
            limit: 0,
        })
    );
    assert_eq!(
        estimate_budget(
            BudgetInput {
                nodes: 0,
                edges: 0,
                labels: 1
            },
            zero_limits,
        ),
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Labels,
            estimate: 1,
            limit: 0,
        })
    );
    assert_eq!(
        estimate_budget(
            BudgetInput {
                nodes: 1,
                edges: 0,
                labels: 0
            },
            BudgetLimits {
                max_nodes: 1,
                max_edges: 0,
                max_labels: 0,
                max_output_items: 1,
            },
        ),
        Ok(BudgetEstimate {
            nodes: 1,
            edges: 0,
            labels: 0,
            output_items: 1,
        })
    );
    let nonempty: bool = kani::any();
    let result = estimate_budget(
        BudgetInput {
            nodes: if nonempty { 1 } else { 0 },
            edges: 0,
            labels: 0,
        },
        zero_limits,
    );
    if nonempty {
        assert_eq!(
            result,
            Err(BudgetError::LimitExceeded {
                resource: BudgetResource::Nodes,
                estimate: 1,
                limit: 0,
            })
        );
    } else {
        assert_eq!(
            result,
            Ok(BudgetEstimate {
                nodes: 0,
                edges: 0,
                labels: 0,
                output_items: 0,
            })
        );
    }
    kani::cover!(
        nonempty && result.is_err(),
        "nonempty graph with zero limits is rejected"
    );
    assert_eq!(
        estimate_budget(
            BudgetInput {
                nodes: 1,
                edges: 0,
                labels: 0
            },
            BudgetLimits {
                max_nodes: 1,
                max_edges: 0,
                max_labels: 0,
                max_output_items: 1,
            },
        ),
        Ok(BudgetEstimate {
            nodes: 1,
            edges: 0,
            labels: 0,
            output_items: 1,
        })
    );
}

#[kani::proof]
fn adjacent_node_limit_values_have_exact_admission() {
    let nodes: usize = kani::any();
    let max_nodes: usize = kani::any();
    let input = BudgetInput {
        nodes,
        edges: 0,
        labels: 0,
    };
    let limits = BudgetLimits {
        max_nodes,
        max_edges: 0,
        max_labels: 0,
        max_output_items: usize::MAX,
    };
    let result = estimate_budget(input, limits);
    if nodes <= max_nodes {
        assert_eq!(
            result,
            Ok(BudgetEstimate {
                nodes,
                edges: 0,
                labels: 0,
                output_items: nodes,
            })
        );
    } else {
        assert_eq!(
            result,
            Err(BudgetError::LimitExceeded {
                resource: BudgetResource::Nodes,
                estimate: nodes,
                limit: max_nodes,
            })
        );
    }
    kani::cover!(
        max_nodes == 0 && nodes == 1,
        "zero limit rejects adjacent nonempty value"
    );
    kani::cover!(
        max_nodes < usize::MAX && nodes == max_nodes,
        "exact limit accepted"
    );
    kani::cover!(
        max_nodes < usize::MAX && nodes == max_nodes + 1,
        "one above limit rejected"
    );
}

#[kani::proof]
fn individual_limit_precedes_output_sum_overflow() {
    let input = BudgetInput {
        nodes: usize::MAX,
        edges: 1,
        labels: 0,
    };
    let limits = BudgetLimits {
        max_nodes: 0,
        max_edges: usize::MAX,
        max_labels: usize::MAX,
        max_output_items: usize::MAX,
    };
    assert_eq!(
        estimate_budget(input, limits),
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate: usize::MAX,
            limit: 0,
        })
    );
    assert_eq!(
        estimate_budget(
            BudgetInput {
                nodes: 2,
                edges: 3,
                labels: 4
            },
            BudgetLimits {
                max_nodes: 2,
                max_edges: 3,
                max_labels: 4,
                max_output_items: 9,
            },
        ),
        Ok(BudgetEstimate {
            nodes: 2,
            edges: 3,
            labels: 4,
            output_items: 9,
        })
    );
    kani::cover!(
        input.nodes == usize::MAX && input.edges == 1,
        "overflow with node limit rejection"
    );
}

#[kani::proof]
fn exact_budget_limits_return_deterministic_estimate() {
    let input = BudgetInput {
        nodes: 2,
        edges: 3,
        labels: 4,
    };
    let limits = BudgetLimits {
        max_nodes: 2,
        max_edges: 3,
        max_labels: 4,
        max_output_items: 9,
    };
    let expected = Ok(BudgetEstimate {
        nodes: 2,
        edges: 3,
        labels: 4,
        output_items: 9,
    });
    assert_eq!(estimate_budget(input, limits), expected);
    assert_eq!(estimate_budget(input, limits), expected);
    let rejected = estimate_budget(
        input,
        BudgetLimits {
            max_nodes: 2,
            max_edges: 3,
            max_labels: 4,
            max_output_items: 8,
        },
    );
    assert_eq!(
        rejected,
        Err(BudgetError::LimitExceeded {
            resource: BudgetResource::OutputItems,
            estimate: 9,
            limit: 8,
        })
    );
    assert_eq!(estimate_budget(input, limits), expected);
}

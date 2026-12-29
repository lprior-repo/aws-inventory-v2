#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::maps::budget::{
    BudgetError, BudgetEstimate, BudgetInput, BudgetLimits, BudgetResource, estimate_budget,
};

#[test]
fn accepted_budget_is_deterministic_and_preserves_inputs() {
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
    assert_eq!(input.nodes, 2);
    assert_eq!(input.edges, 3);
    assert_eq!(input.labels, 4);
    assert_eq!(limits.max_nodes, 2);
    assert_eq!(limits.max_edges, 3);
    assert_eq!(limits.max_labels, 4);
    assert_eq!(limits.max_output_items, 9);
}

#[test]
fn each_limit_boundary_is_accepted_at_zero_and_rejected_one_above() {
    let empty = BudgetInput {
        nodes: 0,
        edges: 0,
        labels: 0,
    };
    let all_zero = BudgetLimits {
        max_nodes: 0,
        max_edges: 0,
        max_labels: 0,
        max_output_items: 0,
    };
    let empty_estimate = Ok(BudgetEstimate {
        nodes: 0,
        edges: 0,
        labels: 0,
        output_items: 0,
    });
    let cases = [
        (
            BudgetInput { nodes: 1, ..empty },
            BudgetLimits {
                max_nodes: 0,
                max_edges: 1,
                max_labels: 1,
                max_output_items: 1,
            },
            BudgetResource::Nodes,
        ),
        (
            BudgetInput { edges: 1, ..empty },
            BudgetLimits {
                max_nodes: 1,
                max_edges: 0,
                max_labels: 1,
                max_output_items: 1,
            },
            BudgetResource::Edges,
        ),
        (
            BudgetInput { labels: 1, ..empty },
            BudgetLimits {
                max_nodes: 1,
                max_edges: 1,
                max_labels: 0,
                max_output_items: 1,
            },
            BudgetResource::Labels,
        ),
        (
            BudgetInput { nodes: 1, ..empty },
            BudgetLimits {
                max_nodes: 1,
                max_edges: 0,
                max_labels: 0,
                max_output_items: 0,
            },
            BudgetResource::OutputItems,
        ),
    ];

    assert_eq!(estimate_budget(empty, all_zero), empty_estimate);
    for (input, limits, resource) in cases {
        assert_eq!(
            estimate_budget(input, limits),
            Err(BudgetError::LimitExceeded {
                resource,
                estimate: 1,
                limit: 0,
            })
        );
    }
}

#[test]
fn every_limit_rejection_is_explicit_and_a_following_call_recovers() {
    let input = BudgetInput {
        nodes: 2,
        edges: 3,
        labels: 4,
    };
    let allowed = BudgetLimits {
        max_nodes: 2,
        max_edges: 3,
        max_labels: 4,
        max_output_items: 9,
    };
    let accepted = Ok(BudgetEstimate {
        nodes: 2,
        edges: 3,
        labels: 4,
        output_items: 9,
    });
    let cases = [
        (
            BudgetLimits {
                max_nodes: 1,
                ..allowed
            },
            BudgetError::LimitExceeded {
                resource: BudgetResource::Nodes,
                estimate: 2,
                limit: 1,
            },
        ),
        (
            BudgetLimits {
                max_edges: 2,
                ..allowed
            },
            BudgetError::LimitExceeded {
                resource: BudgetResource::Edges,
                estimate: 3,
                limit: 2,
            },
        ),
        (
            BudgetLimits {
                max_labels: 3,
                ..allowed
            },
            BudgetError::LimitExceeded {
                resource: BudgetResource::Labels,
                estimate: 4,
                limit: 3,
            },
        ),
        (
            BudgetLimits {
                max_output_items: 8,
                ..allowed
            },
            BudgetError::LimitExceeded {
                resource: BudgetResource::OutputItems,
                estimate: 9,
                limit: 8,
            },
        ),
    ];

    for (limits, rejection) in cases {
        assert_eq!(estimate_budget(input, allowed), accepted);
        assert_eq!(estimate_budget(input, limits), Err(rejection));
        assert_eq!(estimate_budget(input, allowed), accepted);
    }
}

#[test]
fn checked_add_overflows_are_rejected_and_later_calls_still_succeed() {
    let valid_input = BudgetInput {
        nodes: 1,
        edges: 2,
        labels: 3,
    };
    let valid_limits = BudgetLimits {
        max_nodes: 1,
        max_edges: 2,
        max_labels: 3,
        max_output_items: 6,
    };
    let expected = Ok(BudgetEstimate {
        nodes: 1,
        edges: 2,
        labels: 3,
        output_items: 6,
    });
    let maximum_limits = BudgetLimits {
        max_nodes: usize::MAX,
        max_edges: usize::MAX,
        max_labels: usize::MAX,
        max_output_items: usize::MAX,
    };
    let overflow_inputs = [
        BudgetInput {
            nodes: usize::MAX,
            edges: 1,
            labels: 0,
        },
        BudgetInput {
            nodes: usize::MAX,
            edges: 0,
            labels: 1,
        },
    ];

    assert_eq!(estimate_budget(valid_input, valid_limits), expected);
    for input in overflow_inputs {
        assert_eq!(
            estimate_budget(input, maximum_limits),
            Err(BudgetError::ArithmeticOverflow)
        );
        assert_eq!(estimate_budget(valid_input, valid_limits), expected);
    }
}

#[test]
fn field_limits_precede_sum_overflow_and_rejected_calls_recover() {
    let valid_input = BudgetInput {
        nodes: 1,
        edges: 2,
        labels: 3,
    };
    let valid_limits = BudgetLimits {
        max_nodes: 1,
        max_edges: 2,
        max_labels: 3,
        max_output_items: 6,
    };
    let accepted = Ok(BudgetEstimate {
        nodes: 1,
        edges: 2,
        labels: 3,
        output_items: 6,
    });
    let overflowing = BudgetInput {
        nodes: usize::MAX,
        edges: 1,
        labels: 0,
    };
    let cases = [
        (
            overflowing,
            BudgetLimits {
                max_nodes: usize::MAX - 1,
                max_edges: 0,
                max_labels: 0,
                max_output_items: 0,
            },
            BudgetResource::Nodes,
            usize::MAX,
            usize::MAX - 1,
        ),
        (
            overflowing,
            BudgetLimits {
                max_nodes: usize::MAX,
                max_edges: 0,
                max_labels: 0,
                max_output_items: 0,
            },
            BudgetResource::Edges,
            1,
            0,
        ),
        (
            BudgetInput {
                nodes: usize::MAX,
                edges: 0,
                labels: 1,
            },
            BudgetLimits {
                max_nodes: usize::MAX,
                max_edges: 0,
                max_labels: 0,
                max_output_items: 0,
            },
            BudgetResource::Labels,
            1,
            0,
        ),
    ];

    for (input, limits, resource, estimate, limit) in cases {
        assert_eq!(estimate_budget(valid_input, valid_limits), accepted);
        assert_eq!(
            estimate_budget(input, limits),
            Err(BudgetError::LimitExceeded {
                resource,
                estimate,
                limit,
            })
        );
        assert_eq!(estimate_budget(valid_input, valid_limits), accepted);
    }
}

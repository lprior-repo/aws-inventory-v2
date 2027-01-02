use super::*;

const LIMITS: Limits = Limits {
    hops: 6,
    branch: 96,
    reached: 255,
};

fn fixture(goal: Goal) -> Search<'static> {
    let mut search = Search::new(goal);
    for (edge, (from, to, label)) in [
        (0, 1, "USES_INSTANCE_PROFILE"),
        (1, 2, "HAS_ROLE"),
        (3, 2, "ASSUMES_ROLE"),
        (4, 2, "ATTACHED_TO"),
        (4, 2, "PERMISSIONS_BOUNDARY_FOR"),
        (2, 1, "REVERSE"),
    ]
    .into_iter()
    .enumerate()
    {
        search.insert(from, to, edge, label);
    }
    search
}

#[test]
fn directed_search_preserves_edge_indices_and_does_not_reverse_a_shared_role() {
    assert_eq!(
        fixture(Goal::Directed(2)).trace(0, LIMITS).steps,
        [
            Step {
                from: 0,
                to: 1,
                edge: 0,
                depth: 1
            },
            Step {
                from: 1,
                to: 2,
                edge: 1,
                depth: 2
            },
        ]
    );
    for (from, to) in [(2, 3), (3, 4), (0, 3), (2, 2)] {
        assert_eq!(
            fixture(Goal::Directed(to)).trace(from, LIMITS),
            Trace::default()
        );
    }
}

#[test]
fn incoming_trace_keeps_real_orientation_and_counts_each_reachable_node_once() {
    let trace = fixture(Goal::Incoming).trace(2, LIMITS);
    assert!(!trace.limited);
    assert_eq!(
        trace.steps,
        [
            Step {
                from: 1,
                to: 2,
                edge: 1,
                depth: 1
            },
            Step {
                from: 3,
                to: 2,
                edge: 2,
                depth: 1
            },
            Step {
                from: 4,
                to: 2,
                edge: 3,
                depth: 1
            },
            Step {
                from: 0,
                to: 1,
                edge: 0,
                depth: 2
            },
        ]
    );
}

#[test]
fn high_fan_in_keeps_a_witness_from_each_relation_before_repeating_one_kind() {
    let mut search = Search::new(Goal::Incoming);
    for i in 1..=2000 {
        search.insert(i, 0, i, "ASSUMES_ROLE");
    }
    search.insert(2001, 0, 2001, "HAS_ROLE");
    search.insert(2002, 0, 2002, "ATTACHED_TO");
    let trace = search.trace(
        0,
        Limits {
            branch: 3,
            ..LIMITS
        },
    );
    assert!(trace.limited);
    assert_eq!(
        trace.steps.iter().map(|step| step.from).collect::<Vec<_>>(),
        [1, 2001, 2002]
    );
}

#[test]
fn limits_are_explicit_and_the_target_is_preferred_over_an_unrelated_branch() {
    let trace = fixture(Goal::Directed(2)).trace(0, Limits { hops: 1, ..LIMITS });
    assert!(trace.limited && trace.steps.is_empty());
    let next_trace = fixture(Goal::Incoming).trace(
        2,
        Limits {
            reached: 1,
            ..LIMITS
        },
    );
    assert!(next_trace.limited && next_trace.steps.len() == 1);
    let next_trace = fixture(Goal::Incoming).trace(2, Limits { hops: 1, ..LIMITS });
    assert!(!next_trace.limited && next_trace.steps.len() == 3);
    let mut search = Search::new(Goal::Directed(99));
    for index in 1..=99 {
        search.insert(0, index, index, "USES");
    }
    let frontier_trace = search.trace(
        0,
        Limits {
            branch: 1,
            ..LIMITS
        },
    );
    assert_eq!(
        frontier_trace.steps,
        [Step {
            from: 0,
            to: 99,
            edge: 99,
            depth: 1
        }]
    );
}

#[test]
fn both_traverses_outgoing_and_incoming_edges_and_visits_each_node_once() {
    let trace = fixture(Goal::Both).trace(1, LIMITS);
    assert!(!trace.limited);
    assert_eq!(
        trace.steps,
        [
            Step {
                from: 0,
                to: 1,
                edge: 0,
                depth: 1
            },
            Step {
                from: 1,
                to: 2,
                edge: 1,
                depth: 1
            },
            Step {
                from: 3,
                to: 2,
                edge: 2,
                depth: 2
            },
            Step {
                from: 4,
                to: 2,
                edge: 3,
                depth: 2
            },
        ]
    );
}

#[test]
fn both_self_loops_are_rejected_at_insertion() {
    let mut search = Search::new(Goal::Both);
    search.insert(7, 7, 9, "SELF");
    assert_eq!(search.trace(7, LIMITS), Trace::default());
}

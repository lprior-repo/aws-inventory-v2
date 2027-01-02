use super::{Goal, Limits, Search, Step, Trace};

fn step(from: usize, to: usize, edge: usize, depth: usize) -> Step {
    Step {
        from,
        to,
        edge,
        depth,
    }
}

const OPEN: Limits = Limits {
    hops: 8,
    branch: 8,
    reached: 64,
};

#[test]
fn self_loops_are_rejected_at_insertion_and_every_trace_stays_empty() {
    let mut looped = Search::new(Goal::Incoming);
    looped.insert(7, 7, 9, "SELF");
    assert_eq!(looped.trace(7, OPEN), Trace::default());

    let mut directed = Search::new(Goal::Directed(7));
    directed.insert(7, 7, 9, "SELF");
    assert_eq!(directed.trace(7, OPEN), Trace::default());
    assert_eq!(directed.trace(0, OPEN), Trace::default());
}

#[test]
fn zero_budgets_admit_no_steps_and_flag_only_live_cuts() {
    let mut search = Search::new(Goal::Incoming);
    search.insert(1, 2, 5, "USES");

    let frozen = search.trace(2, Limits { hops: 0, ..OPEN });
    assert_eq!(frozen, Trace::default());

    let starved = search.trace(2, Limits { branch: 0, ..OPEN });
    assert!(starved.steps.is_empty() && starved.limited);

    let capped = search.trace(2, Limits { reached: 0, ..OPEN });
    assert!(capped.steps.is_empty() && capped.limited);

    let mut forward = Search::new(Goal::Directed(3));
    forward.insert(1, 2, 5, "USES");
    forward.insert(2, 3, 6, "USES");
    let trimmed = forward.trace(1, Limits { branch: 0, ..OPEN });
    assert!(trimmed.steps.is_empty() && trimmed.limited);
}

#[test]
fn branch_budget_keeps_exactly_the_distinct_relation_witnesses_it_admits() {
    let mut search = Search::new(Goal::Incoming);
    for (from, relation) in [(1, "A"), (4, "A"), (2, "B"), (3, "C")] {
        search.insert(from, 0, from, relation);
    }

    let over = search.trace(0, Limits { branch: 3, ..OPEN });
    assert_eq!(
        over.steps,
        [step(1, 0, 1, 1), step(2, 0, 2, 1), step(3, 0, 3, 1)]
    );
    assert!(over.limited);

    let exact = search.trace(0, Limits { branch: 4, ..OPEN });
    assert_eq!(
        exact.steps,
        [
            step(1, 0, 1, 1),
            step(2, 0, 2, 1),
            step(3, 0, 3, 1),
            step(4, 0, 4, 1)
        ]
    );
    assert!(!exact.limited);
}

#[test]
fn parallel_edges_on_one_relation_keep_the_first_inserted_edge() {
    let mut search = Search::new(Goal::Incoming);
    search.insert(5, 9, 90, "TIES");
    search.insert(5, 9, 7, "TIES");

    let trace = search.trace(9, OPEN);
    assert_eq!(
        trace.steps,
        [Step {
            from: 5,
            to: 9,
            edge: 90,
            depth: 1
        }]
    );
    assert!(!trace.limited);
}

#[test]
fn unreachable_roots_report_genuine_unreachability_not_a_budget_cut() {
    let mut search = Search::new(Goal::Directed(30));
    search.insert(10, 20, 1, "FEEDS");
    search.insert(20, 30, 2, "FEEDS");
    search.insert(50, 60, 3, "FEEDS");

    let found = search.trace(10, OPEN);
    assert_eq!(
        found.steps,
        [
            Step {
                from: 10,
                to: 20,
                edge: 1,
                depth: 1
            },
            Step {
                from: 20,
                to: 30,
                edge: 2,
                depth: 2
            },
        ]
    );
    assert!(!found.limited);

    let dead = search.trace(50, OPEN);
    assert_eq!(dead, Trace::default());

    let cut = search.trace(10, Limits { hops: 1, ..OPEN });
    assert!(cut.steps.is_empty() && cut.limited);
}

#[test]
fn directed_shortest_path_and_incoming_reverse_reach_agree_on_shared_edges() {
    const EDGES: [(usize, usize, usize); 4] = [(1, 2, 10), (2, 3, 20), (1, 3, 30), (3, 4, 40)];

    let mut forward = Search::new(Goal::Directed(4));
    let mut mirror = Search::new(Goal::Incoming);
    for (from, to, edge) in EDGES {
        forward.insert(from, to, edge, "LINK");
        mirror.insert(from, to, edge, "LINK");
    }

    let directed = forward.trace(1, OPEN);
    assert_eq!(directed.steps, [step(1, 3, 30, 1), step(3, 4, 40, 2)]);
    assert!(!directed.limited);
    let reverse = mirror.trace(4, OPEN);
    assert_eq!(
        reverse.steps,
        [step(3, 4, 40, 1), step(2, 3, 20, 2), step(1, 3, 30, 2)]
    );
    assert!(!reverse.limited);
}

#[test]
fn incoming_cycle_does_not_charge_the_root_against_the_reach_limit() {
    let mut search = Search::new(Goal::Incoming);
    search.insert(2, 1, 20, "USES");
    search.insert(1, 2, 10, "USES");
    search.insert(3, 2, 30, "USES");
    let short = search.trace(1, Limits { reached: 1, ..OPEN });
    assert_eq!(short.steps, [step(2, 1, 20, 1)]);
    assert!(short.limited);
    let full = search.trace(1, Limits { reached: 2, ..OPEN });
    assert_eq!(full.steps, [step(2, 1, 20, 1), step(3, 2, 30, 2)]);
    assert!(!full.limited);
}

#[test]
fn both_goal_traverses_both_directions_and_visits_each_node_once() {
    let mut search = Search::new(Goal::Both);
    search.insert(1, 2, 10, "LINK");
    search.insert(2, 3, 20, "LINK");
    search.insert(3, 4, 30, "LINK");
    let trace = search.trace(2, OPEN);
    assert_eq!(
        trace.steps,
        [step(1, 2, 10, 1), step(2, 3, 20, 1), step(3, 4, 30, 2)]
    );
    assert!(!trace.limited);
    let mut seen = std::collections::BTreeSet::new();
    for step in &trace.steps {
        assert!(seen.insert(step.from) || seen.insert(step.to));
    }
}

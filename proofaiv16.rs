#![forbid(unsafe_code)]

#[path = "crates/assessment/src/maps/path/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn route_step_predicate_requires_all_three_inputs() -> (answer: bool)
        ensures answer == true,
    {
        let accepted = decision::route_step_admitted(true, true, true);
        let wrong_source = decision::route_step_admitted(false, true, true);
        let wrong_destination = decision::route_step_admitted(true, false, true);
        let unverified = decision::route_step_admitted(true, true, false);
        proof! {
            assert(call_ensures(decision::route_step_admitted, (true, true, true), accepted));
            assert(call_ensures(decision::route_step_admitted, (false, true, true), wrong_source));
            assert(call_ensures(decision::route_step_admitted, (true, false, true), wrong_destination));
            assert(call_ensures(decision::route_step_admitted, (true, true, false), unverified));
            assert(accepted && !wrong_source && !wrong_destination && !unverified);
        }
        true
    }

    fn positive_path_count_classifies_as_paths() -> (answer: bool)
        ensures answer == true,
    {
        let classification = decision::classify_search(1, 0, true);
        proof! {
            assert(call_ensures(decision::classify_search, (1usize, 0usize, true), classification));
            assert(classification == decision::SearchDecision::Paths);
        }
        true
    }

    fn result_limit_decision_matches_production_policy() -> (answer: bool)
        ensures answer == true,
    {
        let all_limits_hold = decision::path_edge_limit_examples();
        proof! {
            assert(call_ensures(decision::path_edge_limit_examples, (), all_limits_hold));
            assert(all_limits_hold);
        }
        true
    }

    fn accepted_path_remains_paths(
        paths: usize,
        unresolved: usize,
        complete: bool,
    ) -> (classification: decision::SearchDecision)
        requires paths > 0,
        ensures classification == decision::SearchDecision::Paths,
    {
        let classification = decision::classify_search(paths, unresolved, complete);
        proof! {
            assert(call_ensures(decision::classify_search,
                (paths, unresolved, complete), classification));
        }
        classification
    }

    fn unknown_search_is_not_negative(unresolved: usize, complete: bool)
        -> (classification: decision::SearchDecision)
        requires unresolved > 0 || !complete,
        ensures classification != decision::SearchDecision::NoKnownPath,
    {
        let classification = decision::classify_search(0, unresolved, complete);
        proof! {
            assert(call_ensures(decision::classify_search,
                (0usize, unresolved, complete), classification));
        }
        classification
    }

    fn unverified_claim_is_not_admitted() -> (answer: bool)
        ensures answer == true,
    {
        let claim = decision::classify_claim(true, false, false, false);
        proof! {
            assert(call_ensures(decision::classify_claim, (true, false, false, false), claim));
            assert(claim == decision::ClaimDecision::Unverified);
        }
        true
    }

    fn native_limit_helpers_match_their_postconditions(
        nodes: usize,
        visits: usize,
        actual: usize,
        maximum: usize,
    ) -> (answer: bool)
        ensures answer == (
            nodes >= maximum
            && visits >= maximum
            && actual <= maximum
        ),
    {
        let node_result = decision::nodes_exhausted(nodes, maximum);
        let visit_result = decision::visits_exhausted(visits, maximum);
        let limit_result = decision::limit_admitted(actual, maximum);
        proof! {
            assert(call_ensures(decision::nodes_exhausted, (nodes, maximum), node_result));
            assert(call_ensures(decision::visits_exhausted, (visits, maximum), visit_result));
            assert(call_ensures(decision::limit_admitted, (actual, maximum), limit_result));
            assert(node_result == (nodes >= maximum));
            assert(visit_result == (visits >= maximum));
            assert(limit_result == (actual <= maximum));
        }
        node_result && visit_result && limit_result
    }

    fn main() {
        let _ = route_step_predicate_requires_all_three_inputs();
        let _ = decision::path_edge_decision_examples();
        let _ = positive_path_count_classifies_as_paths();
        let _ = accepted_path_remains_paths(1, 1, false);
        let _ = result_limit_decision_matches_production_policy();
        let _ = decision::path_edge_limit_examples();
        let _ = native_limit_helpers_match_their_postconditions(500, 2000, 500, 500);
        let _ = unknown_search_is_not_negative(1, true);
        let _ = unverified_claim_is_not_admitted();
    }
}

#[cfg(flux)]
#[flux::sig(fn(paths: usize, unresolved: usize, complete: bool) -> decision::SearchDecision[if paths > 0 { 0 } else if complete && unresolved == 0 { 1 } else { 2 }])]
fn production_search_classification(paths: usize, unresolved: usize, complete: bool) -> decision::SearchDecision {
    decision::classify_search(paths, unresolved, complete)
}

#[cfg(flux)]
#[flux::sig(fn(paths: usize, unresolved: usize) -> decision::SearchDecision[if paths > 0 { 0 } else if unresolved == 0 { 1 } else { 2 }])]
fn production_complete_snapshot_classification(paths: usize, unresolved: usize) -> decision::SearchDecision {
    decision::classify_search(paths, unresolved, true)
}

#[cfg(not(inventory_verus))]
fn main() {
    assert_eq!(
        decision::decide_resolved_edge(decision::EdgeDecisionInput {
            cycle: false, depth: 0, max_depth: 3, new_node: true,
            visited_nodes: 1, max_nodes: 500, reaches_target: true,
            has_outgoing: false, results: 0, max_results: 16,
        }),
        decision::EdgeDecision::RecordPath,
    );
    assert_eq!(
        decision::classify_search(0, 0, true),
        decision::SearchDecision::NoKnownPath,
    );
    assert_eq!(
        decision::classify_search(0, 1, true),
        decision::SearchDecision::Unknown,
    );
}

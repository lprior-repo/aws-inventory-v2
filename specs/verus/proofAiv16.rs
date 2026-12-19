use vstd::prelude::*;
#[path = "../../crates/assessment/src/maps/path/decision.rs"]
mod decision;

verus! {

fn complete_evidence_excludes_no_path_with_unresolved_steps() -> (answer: bool)
    ensures answer == true,
{
    let complete_absence = decision::classify_search(0, 0, true);
    let unresolved = decision::classify_search(0, 1, true);
    let incomplete = decision::classify_search(0, 0, false);
    complete_absence == decision::SearchDecision::NoKnownPath
        && unresolved == decision::SearchDecision::Unknown
        && incomplete == decision::SearchDecision::Unknown
}

fn unverified_edge_claims_cannot_be_admitted_as_routes() -> (answer: bool)
    ensures answer == true,
{
    let unverified = decision::classify_claim(true, false, false, false);
    let unresolved = decision::classify_claim(false, false, false, false);
    let ambiguous = decision::classify_claim(false, true, false, true);
    unverified == decision::ClaimDecision::Unverified
        && unresolved == decision::ClaimDecision::Unresolved
        && ambiguous == decision::ClaimDecision::Ambiguous
}

fn verified_path_claim_is_admitted() -> (answer: bool)
    ensures answer == true,
{
    let action =  decision::decide_resolved_edge(decision::EdgeDecisionInput {
        cycle: false, depth: 0, max_depth: 3, new_node: true,
        visited_nodes: 1, max_nodes: 4, reaches_target: true,
        has_outgoing: false, results: 0, max_results: 1,
    });
    action == decision::EdgeDecision::RecordPath
}

fn complete_no_path_claim_has_no_route() -> (answer: bool)
    ensures answer == true,
{
    let action = decision::decide_resolved_edge(decision::EdgeDecisionInput {
        cycle: false, depth: 0, max_depth: 3, new_node: true,
        visited_nodes: 1, max_nodes: 4, reaches_target: false,
        has_outgoing: false, results: 0, max_results: 1,
    });
    action == decision::EdgeDecision::Descend
}

fn paths_over_depth_are_truncated_only_for_relevant_frontier() -> (answer: bool)
    ensures answer == true,
{
    let relevant = decision::decide_resolved_edge(decision::EdgeDecisionInput {
        cycle: false, depth: 3, max_depth: 3, new_node: true,
        visited_nodes: 1, max_nodes: 4, reaches_target: false,
        has_outgoing: true, results: 0, max_results: 1,
    });
    let dead_end = decision::decide_resolved_edge(decision::EdgeDecisionInput {
        cycle: false, depth: 3, max_depth: 3, new_node: true,
        visited_nodes: 1, max_nodes: 4, reaches_target: false,
        has_outgoing: false, results: 0, max_results: 1,
    });
    relevant == decision::EdgeDecision::DepthLimit
        && dead_end == decision::EdgeDecision::SkipDepth
}

}

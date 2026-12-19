#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! decision_item {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

decision_item! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub(crate) enum EdgeDecision {
        #[cfg_attr(flux, flux::variant(EdgeDecision[0]))]
        SkipCycle,
        #[cfg_attr(flux, flux::variant(EdgeDecision[1]))]
        DepthLimit,
        #[cfg_attr(flux, flux::variant(EdgeDecision[2]))]
        NodeLimit,
        #[cfg_attr(flux, flux::variant(EdgeDecision[3]))]
        ResultLimit,
        #[cfg_attr(flux, flux::variant(EdgeDecision[4]))]
        RecordPath,
        #[cfg_attr(flux, flux::variant(EdgeDecision[5]))]
        Descend,
        #[cfg_attr(flux, flux::variant(EdgeDecision[6]))]
        SkipDepth,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn visit_allowed(visits: usize, maximum: usize) -> bool {
        visits < maximum
    }

    pub closed spec fn result_allowed(results: usize, maximum: usize) -> bool {
        results < maximum
    }

    pub closed spec fn edge_decision_spec(input: EdgeDecisionInput) -> EdgeDecision {
        if input.cycle {
            EdgeDecision::SkipCycle
        } else if input.depth >= input.max_depth {
            if input.has_outgoing || input.reaches_target {
                EdgeDecision::DepthLimit
            } else {
                EdgeDecision::SkipDepth
            }
        } else if input.new_node && input.visited_nodes >= input.max_nodes {
            EdgeDecision::NodeLimit
        } else if input.reaches_target && input.results >= input.max_results {
            EdgeDecision::ResultLimit
        } else if input.reaches_target {
            EdgeDecision::RecordPath
        } else {
            EdgeDecision::Descend
        }
    }

    pub(super) fn path_edge_decision_examples() -> (answer: bool)
        ensures answer == true,
    {
        let accepted_input = EdgeDecisionInput {
            cycle: false, depth: 0, max_depth: 3, new_node: true,
            visited_nodes: 1, max_nodes: 500, reaches_target: true,
            has_outgoing: false, results: 0, max_results: 16,
        };
        let disconnected_input = EdgeDecisionInput {
            reaches_target: false, ..accepted_input
        };
        let accepted = decide_resolved_edge(accepted_input);
        let disconnected = decide_resolved_edge(disconnected_input);
        proof! {
            assert(call_ensures(decide_resolved_edge, (accepted_input,), accepted));
            assert(call_ensures(decide_resolved_edge, (disconnected_input,), disconnected));
            assert(accepted == edge_decision_spec(accepted_input));
            assert(disconnected == edge_decision_spec(disconnected_input));
            assert(edge_decision_spec(accepted_input) == EdgeDecision::RecordPath) by (compute);
            assert(edge_decision_spec(disconnected_input) == EdgeDecision::Descend) by (compute);
            assert(accepted == EdgeDecision::RecordPath);
            assert(disconnected == EdgeDecision::Descend);
        }
        true
    }

    pub(super) fn path_edge_limit_examples() -> (answer: bool)
        ensures answer == true,
    {
        let depth_input = EdgeDecisionInput {
            cycle: false, depth: 3, max_depth: 3, new_node: true,
            visited_nodes: 2, max_nodes: 500, reaches_target: true,
            has_outgoing: false, results: 0, max_results: 16,
        };
        let nodes_input = EdgeDecisionInput {
            depth: 0, new_node: true, visited_nodes: 500, reaches_target: false,
            has_outgoing: true, ..depth_input
        };
        let results_input = EdgeDecisionInput {
            depth: 0, new_node: false, visited_nodes: 1, results: 16,
            ..depth_input
        };
        let depth = decide_resolved_edge(depth_input);
        let nodes = decide_resolved_edge(nodes_input);
        let results = decide_resolved_edge(results_input);
        proof! {
            assert(call_ensures(decide_resolved_edge, (depth_input,), depth));
            assert(call_ensures(decide_resolved_edge, (nodes_input,), nodes));
            assert(call_ensures(decide_resolved_edge, (results_input,), results));
            assert(depth == edge_decision_spec(depth_input));
            assert(nodes == edge_decision_spec(nodes_input));
            assert(results == edge_decision_spec(results_input));
            assert(edge_decision_spec(depth_input) == EdgeDecision::DepthLimit) by (compute);
            assert(edge_decision_spec(nodes_input) == EdgeDecision::NodeLimit) by (compute);
            assert(edge_decision_spec(results_input) == EdgeDecision::ResultLimit) by (compute);
            assert(depth == EdgeDecision::DepthLimit);
            assert(nodes == EdgeDecision::NodeLimit);
            assert(results == EdgeDecision::ResultLimit);
        }
        true
    }
}

decision_item! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(
        cycle: bool,
        depth: int,
        max_depth: int,
        new_node: bool,
        visited_nodes: int,
        max_nodes: int,
        reaches_target: bool,
        has_outgoing: bool,
        results: int,
        max_results: int,
    ))]
    pub(crate) struct EdgeDecisionInput {
        #[cfg_attr(flux, flux::field(bool[cycle]))]
        pub(crate) cycle: bool,
        #[cfg_attr(flux, flux::field(usize[depth]))]
        pub(crate) depth: usize,
        #[cfg_attr(flux, flux::field(usize[max_depth]))]
        pub(crate) max_depth: usize,
        #[cfg_attr(flux, flux::field(bool[new_node]))]
        pub(crate) new_node: bool,
        #[cfg_attr(flux, flux::field(usize[visited_nodes]))]
        pub(crate) visited_nodes: usize,
        #[cfg_attr(flux, flux::field(usize[max_nodes]))]
        pub(crate) max_nodes: usize,
        #[cfg_attr(flux, flux::field(bool[reaches_target]))]
        pub(crate) reaches_target: bool,
        #[cfg_attr(flux, flux::field(bool[has_outgoing]))]
        pub(crate) has_outgoing: bool,
        #[cfg_attr(flux, flux::field(usize[results]))]
        pub(crate) results: usize,
        #[cfg_attr(flux, flux::field(usize[max_results]))]
        pub(crate) max_results: usize,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(input: EdgeDecisionInput) -> EdgeDecision[if input.cycle { 0 } else if input.depth >= input.max_depth {
    if input.has_outgoing || input.reaches_target { 1 } else { 6 }
} else if input.new_node && input.visited_nodes >= input.max_nodes { 2 } else if input.reaches_target && input.results >= input.max_results { 3 } else if input.reaches_target { 4 } else { 5 }]))]
#[cfg_attr(inventory_verus, verus_spec(actual => ensures actual == edge_decision_spec(input)))]
pub(crate) fn decide_resolved_edge(input: EdgeDecisionInput) -> EdgeDecision {
    if input.cycle {
        EdgeDecision::SkipCycle
    } else if input.depth >= input.max_depth {
        if input.has_outgoing || input.reaches_target {
            EdgeDecision::DepthLimit
        } else {
            EdgeDecision::SkipDepth
        }
    } else if input.new_node && input.visited_nodes >= input.max_nodes {
        EdgeDecision::NodeLimit
    } else if input.reaches_target && input.results >= input.max_results {
        EdgeDecision::ResultLimit
    } else if input.reaches_target {
        EdgeDecision::RecordPath
    } else {
        EdgeDecision::Descend
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_matches: bool, target_matches: bool, verified: bool) -> bool[source_matches && target_matches && verified]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (source_matches && target_matches && verified)))]
pub(crate) fn route_step_admitted(
    source_matches: bool,
    target_matches: bool,
    verified: bool,
) -> bool {
    source_matches && target_matches && verified
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClaimDecision {
    #[cfg_attr(flux, flux::variant(ClaimDecision[0]))]
    Resolved,
    #[cfg_attr(flux, flux::variant(ClaimDecision[1]))]
    Ambiguous,
    #[cfg_attr(flux, flux::variant(ClaimDecision[2]))]
    Unresolved,
    #[cfg_attr(flux, flux::variant(ClaimDecision[3]))]
    Unverified,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchDecision {
    #[cfg_attr(flux, flux::variant(SearchDecision[0]))]
    Paths,
    #[cfg_attr(flux, flux::variant(SearchDecision[1]))]
    NoKnownPath,
    #[cfg_attr(flux, flux::variant(SearchDecision[2]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    paths: usize,
    unresolved: usize,
    complete: bool,
) -> SearchDecision[if paths > 0 { 0 } else if complete && unresolved == 0 { 1 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if paths > 0 {
        SearchDecision::Paths
    } else if complete && unresolved == 0 {
        SearchDecision::NoKnownPath
    } else {
        SearchDecision::Unknown
    },
))]
pub(crate) fn classify_search(paths: usize, unresolved: usize, complete: bool) -> SearchDecision {
    if paths > 0 {
        SearchDecision::Paths
    } else if complete && unresolved == 0 {
        SearchDecision::NoKnownPath
    } else {
        SearchDecision::Unknown
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    resolved: bool,
    ambiguous: bool,
    verified_resolved: bool,
    verified_ambiguous: bool,
) -> ClaimDecision[if resolved && verified_resolved { 0 } else if ambiguous && verified_ambiguous { 1 } else if resolved || ambiguous { 3 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if resolved && verified_resolved {
        ClaimDecision::Resolved
    } else if ambiguous && verified_ambiguous {
        ClaimDecision::Ambiguous
    } else if resolved || ambiguous {
        ClaimDecision::Unverified
    } else {
        ClaimDecision::Unresolved
    },
))]
pub(crate) fn classify_claim(
    resolved: bool,
    ambiguous: bool,
    verified_resolved: bool,
    verified_ambiguous: bool,
) -> ClaimDecision {
    if resolved && verified_resolved {
        ClaimDecision::Resolved
    } else if ambiguous && verified_ambiguous {
        ClaimDecision::Ambiguous
    } else if resolved || ambiguous {
        ClaimDecision::Unverified
    } else {
        ClaimDecision::Unresolved
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(visits: usize, maximum: usize) -> bool[visits >= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(exhausted => ensures exhausted == (visits >= maximum)))]
pub(crate) fn visits_exhausted(visits: usize, maximum: usize) -> bool {
    visits >= maximum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(nodes: usize, maximum: usize) -> bool[nodes >= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(exhausted => ensures exhausted == (nodes >= maximum)))]
pub(crate) fn nodes_exhausted(nodes: usize, maximum: usize) -> bool {
    nodes >= maximum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(actual: usize, maximum: usize) -> bool[actual <= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (actual <= maximum)))]
pub(crate) fn limit_admitted(actual: usize, maximum: usize) -> bool {
    actual <= maximum
}

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn route_edges_require_exact_continuity_and_verified_resolution() {
        kani::cover!(
            route_step_admitted(true, true, true),
            "verified contiguous edge admitted"
        );
        kani::cover!(
            !route_step_admitted(false, true, true),
            "wrong source identity rejected"
        );
        kani::cover!(
            !route_step_admitted(true, false, true),
            "wrong target identity rejected"
        );
        kani::cover!(
            !route_step_admitted(true, true, false),
            "unverified edge rejected"
        );
        assert_eq!(route_step_admitted(true, true, true), true);
        assert_eq!(route_step_admitted(false, true, true), false);
        assert_eq!(route_step_admitted(true, false, true), false);
        assert_eq!(route_step_admitted(true, true, false), false);
    }

    #[kani::proof]
    fn result_limits_preserve_cycle_and_depth_semantics() {
        assert_eq!(
            decide_resolved_edge(true, 0, 3, false, 1, 2, true, false, 1, 1),
            EdgeDecision::SkipCycle
        );
        assert_eq!(
            decide_resolved_edge(false, 3, 3, false, 1, 2, false, true, 0, 1),
            EdgeDecision::DepthLimit
        );
        assert_eq!(
            decide_resolved_edge(false, 3, 3, false, 1, 2, true, false, 0, 1),
            EdgeDecision::DepthLimit
        );
        assert_eq!(
            decide_resolved_edge(false, 0, 0, false, 1, 2, true, false, 0, 0),
            EdgeDecision::DepthLimit
        );
    }

    #[kani::proof]
    fn depth_limit_and_adjacent_depth_are_distinguished() {
        let depth: u8 = kani::any();
        kani::assume(depth <= 4);
        kani::cover!(depth == 2, "depth immediately below cap");
        kani::cover!(depth == 3, "exact depth cap");
        kani::cover!(depth == 4, "depth one beyond cap");
        let action =
            decide_resolved_edge(false, usize::from(depth), 3, false, 1, 2, true, false, 0, 1);
        if depth >= 3 {
            assert_eq!(action, EdgeDecision::DepthLimit);
        } else {
            assert_eq!(action, EdgeDecision::RecordPath);
        }
    }

    #[kani::proof]
    fn result_limit_and_adjacent_result_are_distinguished() {
        let results: u8 = kani::any();
        kani::assume(results <= 17);
        kani::cover!(results == 15, "result count immediately below cap");
        kani::cover!(results == 16, "exact result cap");
        kani::cover!(results == 17, "result count one beyond cap");
        let action = decide_resolved_edge(
            false,
            0,
            3,
            false,
            1,
            2,
            true,
            false,
            usize::from(results),
            16,
        );
        if results >= 16 {
            assert_eq!(action, EdgeDecision::ResultLimit);
        } else {
            assert_eq!(action, EdgeDecision::RecordPath);
        }
    }

    #[kani::proof]
    fn no_path_requires_complete_evidence_and_no_unresolved_steps() {
        assert_eq!(classify_search(0, 0, true), SearchDecision::NoKnownPath);
        assert_eq!(classify_search(0, 1, true), SearchDecision::Unknown);
        assert_eq!(classify_search(0, 0, false), SearchDecision::Unknown);
        assert_eq!(classify_search(1, 1, true), SearchDecision::Paths);
    }

    #[kani::proof]
    fn unverified_and_unresolved_claims_are_not_admitted() {
        assert_eq!(
            classify_claim(true, false, false, false),
            ClaimDecision::Unverified
        );
        assert_eq!(
            classify_claim(false, false, false, false),
            ClaimDecision::Unresolved
        );
        assert_eq!(
            classify_claim(false, true, false, false),
            ClaimDecision::Unverified
        );
        assert_eq!(
            classify_claim(false, true, false, true),
            ClaimDecision::Ambiguous
        );
    }

    #[kani::proof]
    fn node_limit_and_configuration_adjacent_values_are_distinguished() {
        let nodes: u16 = kani::any();
        kani::assume(nodes <= 501);
        kani::cover!(nodes == 499, "node immediately below cap");
        kani::cover!(nodes == 500, "node cap reached");
        kani::cover!(nodes == 501, "node one over cap");
        let action = decide_resolved_edge(
            false,
            0,
            3,
            true,
            usize::from(nodes),
            500,
            false,
            true,
            0,
            1,
        );
        if nodes < 500 {
            assert_eq!(action, EdgeDecision::Descend);
        } else {
            assert_eq!(action, EdgeDecision::NodeLimit);
        }
        assert_eq!(nodes_exhausted(usize::from(nodes), 500), nodes >= 500);

        let configured: u16 = kani::any();
        kani::assume(configured <= 501);
        kani::cover!(configured == 500, "node setting at cap");
        kani::cover!(configured == 501, "node setting one over cap");
        assert_eq!(
            limit_admitted(usize::from(configured), 500),
            configured <= 500
        );
    }

    #[kani::proof]
    fn visit_limit_accepts_below_and_rejects_at_cap() {
        let visits: u16 = kani::any();
        kani::assume(visits <= 2_001);
        kani::cover!(visits == 1_999, "visit immediately below cap");
        kani::cover!(visits == 2_000, "exact visit cap");
        kani::cover!(visits == 2_001, "visit one beyond cap");
        assert_eq!(
            visits_exhausted(usize::from(visits), 2_000),
            visits >= 2_000
        );
    }

    #[kani::proof]
    fn limits_reject_exactly_one_past_maximum() {
        let actual: u16 = kani::any();
        kani::assume(actual <= 2_001);
        kani::cover!(actual == 2_000, "maximum remains admitted");
        kani::cover!(actual == 2_001, "one past maximum is reachable");
        assert_eq!(limit_admitted(usize::from(actual), 2_000), actual <= 2_000);
    }
}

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
    ensures
        answer == true,
{
    let accepted_input = EdgeDecisionInput {
        cycle: false,
        depth: 0,
        max_depth: 3,
        new_node: true,
        visited_nodes: 1,
        max_nodes: 500,
        reaches_target: true,
        has_outgoing: false,
        results: 0,
        max_results: 16,
    };
    let disconnected_input = EdgeDecisionInput { reaches_target: false, ..accepted_input };
    let accepted = decide_resolved_edge(&accepted_input);
    let disconnected = decide_resolved_edge(&disconnected_input);
    proof! {
            assert(call_ensures(decide_resolved_edge, (&accepted_input,), accepted));
            assert(call_ensures(decide_resolved_edge, (&disconnected_input,), disconnected));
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
    ensures
        answer == true,
{
    let depth_input = EdgeDecisionInput {
        cycle: false,
        depth: 3,
        max_depth: 3,
        new_node: true,
        visited_nodes: 2,
        max_nodes: 500,
        reaches_target: true,
        has_outgoing: false,
        results: 0,
        max_results: 16,
    };
    let nodes_input = EdgeDecisionInput {
        depth: 0,
        new_node: true,
        visited_nodes: 500,
        reaches_target: false,
        has_outgoing: true,
        ..depth_input
    };
    let results_input = EdgeDecisionInput {
        depth: 0,
        new_node: false,
        visited_nodes: 1,
        results: 16,
        ..depth_input
    };
    let depth = decide_resolved_edge(&depth_input);
    let nodes = decide_resolved_edge(&nodes_input);
    let results = decide_resolved_edge(&results_input);
    proof! {
            assert(call_ensures(decide_resolved_edge, (&depth_input,), depth));
            assert(call_ensures(decide_resolved_edge, (&nodes_input,), nodes));
            assert(call_ensures(decide_resolved_edge, (&results_input,), results));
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
#[cfg_attr(flux, flux::sig(fn(input: &EdgeDecisionInput) -> EdgeDecision[if input.cycle { 0 } else if input.depth >= input.max_depth {
    if input.has_outgoing || input.reaches_target { 1 } else { 6 }
} else if input.new_node && input.visited_nodes >= input.max_nodes { 2 } else if input.reaches_target && input.results >= input.max_results { 3 } else if input.reaches_target { 4 } else { 5 }]))]
#[cfg_attr(inventory_verus, verus_spec(actual => ensures actual == edge_decision_spec(*input)))]
pub(crate) fn decide_resolved_edge(input: &EdgeDecisionInput) -> EdgeDecision {
    if input.cycle {
        return EdgeDecision::SkipCycle;
    }
    if input.depth >= input.max_depth {
        if input.has_outgoing || input.reaches_target {
            return EdgeDecision::DepthLimit;
        }
        return EdgeDecision::SkipDepth;
    }
    if input.new_node && input.visited_nodes >= input.max_nodes {
        return EdgeDecision::NodeLimit;
    }
    if input.reaches_target && input.results >= input.max_results {
        return EdgeDecision::ResultLimit;
    }
    if input.reaches_target {
        return EdgeDecision::RecordPath;
    }
    EdgeDecision::Descend
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
fn route_bytes_equal(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && route_bytes_equal_length(left, right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    equal => requires left.len() == right.len(), ensures equal == (left@ == right@),
))]
fn route_bytes_equal_length(left: &[u8], right: &[u8]) -> bool {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        if left.get(index) != right.get(index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

decision_item! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::reflect)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct RouteIdentity<'a> {
        pub(crate) account: &'a [u8],
        pub(crate) region: &'a [u8],
        pub(crate) service: &'a [u8],
        pub(crate) resource_id: &'a [u8],
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::reflect)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct RouteEdge<'a> {
        pub(crate) source: RouteIdentity<'a>,
        pub(crate) target: RouteIdentity<'a>,
        pub(crate) relation: &'a str,
        pub(crate) provenance: &'a str,
        pub(crate) evidence: &'a [&'a str],
        pub(crate) verified: bool,
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::reflect)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct RoutePath<'a> {
        pub(crate) nodes: Vec<RouteIdentity<'a>>,
        pub(crate) edges: Vec<RouteEdge<'a>>,
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::reflect)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) enum RoutePublication<'a> {
        Complete {
            source: RouteIdentity<'a>,
            target: RouteIdentity<'a>,
            route: RoutePath<'a>,
        },
        Partial {
            source: RouteIdentity<'a>,
            route: RoutePath<'a>,
        },
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::reflect)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum RoutePublicationError {
        Shape,
        SourceMismatch,
        TargetMismatch,
        EdgeMismatch,
        UnverifiedEdge,
    }
}

#[cfg(inventory_verus)]
verus! {

pub closed spec fn route_identity_equal_spec(left: RouteIdentity, right: RouteIdentity) -> bool {
    left.account@ == right.account@ && left.region@ == right.region@ && left.service@
        == right.service@ && left.resource_id@ == right.resource_id@
}

pub closed spec fn route_edge_valid_spec(
    edge: RouteEdge,
    source: RouteIdentity,
    target: RouteIdentity,
) -> bool {
    edge.verified && route_identity_equal_spec(edge.source, source) && route_identity_equal_spec(
        edge.target,
        target,
    )
}

pub closed spec fn route_valid_spec(route: RoutePath) -> bool {
    route.nodes@.len() == route.edges@.len() + 1 && (forall|i: int|
        0 <= i < route.edges@.len() ==> {
            route.edges@[i].verified && route_identity_equal_spec(
                route.edges@[i].source,
                route.nodes@[i],
            ) && route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1])
        })
}

pub closed spec fn publication_route(input: RoutePublication) -> RoutePath {
    match input {
        RoutePublication::Complete { route, .. } | RoutePublication::Partial { route, .. } => route,
    }
}

pub closed spec fn publication_source_matches(
    input: RoutePublication,
    source: RouteIdentity,
) -> bool {
    match input {
        RoutePublication::Complete { source: expected_source, .. }
        | RoutePublication::Partial { source: expected_source, .. } => route_identity_equal_spec(
            source,
            expected_source,
        ),
    }
}

pub closed spec fn publication_target_matches(
    input: RoutePublication,
    target: Option<RouteIdentity>,
) -> bool {
    match input {
        RoutePublication::Complete { target: expected_target, .. } => match target {
            Some(actual_target) => route_identity_equal_spec(actual_target, expected_target),
            None => false,
        },
        RoutePublication::Partial { .. } => match target {
            Some(_) => false,
            None => true,
        },
    }
}

pub closed spec fn publication_endpoint_matches(
    route: RoutePath,
    target: Option<RouteIdentity>,
) -> bool {
    match target {
        Some(actual_target) => route_identity_equal_spec(
            route.nodes@[route.nodes@.len() - 1],
            actual_target,
        ),
        None => true,
    }
}

pub closed spec fn publication_spec(input: RoutePublication) -> bool {
    match input {
        RoutePublication::Complete { source, target, route } => {
            route_valid_spec(route) && route.nodes@.len() > 0 && route_identity_equal_spec(
                route.nodes@[0],
                source,
            ) && route_identity_equal_spec(route.nodes@[route.nodes@.len() - 1], target)
        },
        RoutePublication::Partial { source, route } => {
            route_valid_spec(route) && route.nodes@.len() > 0 && route_identity_equal_spec(
                route.nodes@[0],
                source,
            )
        },
    }
}

pub(crate) proof fn publication_route_nodes_iff(input: RoutePublication)
    ensures
        publication_route(input).nodes@ == match input {
            RoutePublication::Complete { route, .. }
            | RoutePublication::Partial { route, .. } => route.nodes@,
        },
{
    assert(publication_route(input).nodes@ == match input {
        RoutePublication::Complete { route, .. }
        | RoutePublication::Partial { route, .. } => route.nodes@,
    }) by {
        reveal(publication_route);
    }
}

pub(crate) proof fn publication_route_edges_iff(input: RoutePublication)
    ensures
        publication_route(input).edges@ == match input {
            RoutePublication::Complete { route, .. }
            | RoutePublication::Partial { route, .. } => route.edges@,
        },
{
    assert(publication_route(input).edges@ == match input {
        RoutePublication::Complete { route, .. }
        | RoutePublication::Partial { route, .. } => route.edges@,
    }) by {
        reveal(publication_route);
    }
}

pub(crate) proof fn publication_spec_parts(
    input: RoutePublication,
    route: RoutePath,
    source: RouteIdentity,
    target: Option<RouteIdentity>,
)
    requires
        publication_route(input).nodes@ == route.nodes@,
        publication_route(input).edges@ == route.edges@,
        publication_source_matches(input, source),
        publication_target_matches(input, target),
    ensures
        publication_spec(input) == (route_valid_spec(route) && route.nodes@.len() > 0
            && route_identity_equal_spec(route.nodes@[0], source) && publication_endpoint_matches(
            route,
            target,
        )),
{
    reveal(publication_spec);
    reveal(publication_route);
    reveal(route_valid_spec);
    reveal(route_identity_equal_spec);
    reveal(publication_source_matches);
    reveal(publication_target_matches);
    reveal(publication_endpoint_matches);
    match input {
        RoutePublication::Complete {
            source: expected_source,
            target: expected_target,
            route: input_route,
        } => {
            assert(input_route.nodes@ == route.nodes@);
            assert(input_route.edges@ == route.edges@);
            assert(route_identity_equal_spec(source, expected_source));
            match target {
                Some(actual_target) => {
                    assert(route_identity_equal_spec(actual_target, expected_target));
                },
                None => assert(false),
            }
        },
        RoutePublication::Partial { source: expected_source, route: input_route } => {
            assert(input_route.nodes@ == route.nodes@);
            assert(input_route.edges@ == route.edges@);
            assert(route_identity_equal_spec(source, expected_source));
            match target {
                Some(_) => assert(false),
                None => {},
            }
        },
    }
}

pub(crate) proof fn route_identity_equal_spec_iff(left: RouteIdentity, right: RouteIdentity)
    ensures
        route_identity_equal_spec(left, right) == (left.account@ == right.account@ && left.region@
            == right.region@ && left.service@ == right.service@ && left.resource_id@
            == right.resource_id@),
{
    assert(route_identity_equal_spec(left, right) == (left.account@ == right.account@
        && left.region@ == right.region@ && left.service@ == right.service@ && left.resource_id@
        == right.resource_id@)) by {
        reveal(route_identity_equal_spec);
    }
}

pub(crate) proof fn route_valid_spec_iff(route: RoutePath)
    ensures
        route_valid_spec(route) == (route.nodes@.len() == route.edges@.len() + 1 && (forall|i: int|
            0 <= i < route.edges@.len() ==> {
                route.edges@[i].verified && route_identity_equal_spec(
                    route.edges@[i].source,
                    route.nodes@[i],
                ) && route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1])
            })),
{
    assert(route_valid_spec(route) == (route.nodes@.len() == route.edges@.len() + 1 && (forall|
        i: int,
    |
        0 <= i < route.edges@.len() ==> {
            route.edges@[i].verified && route_identity_equal_spec(
                route.edges@[i].source,
                route.nodes@[i],
            ) && route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1])
        }))) by {
        reveal(route_valid_spec);
    }
}

pub(crate) proof fn route_valid_spec_edge(route: RoutePath, index: int)
    requires
        0 <= index < route.edges@.len(),
    ensures
        route_valid_spec(route) ==> {
            route.edges@[index].verified && route_identity_equal_spec(
                route.edges@[index].source,
                route.nodes@[index],
            ) && route_identity_equal_spec(route.edges@[index].target, route.nodes@[index + 1])
        },
{
    assert(route_valid_spec(route) ==> {
        route.edges@[index].verified && route_identity_equal_spec(
            route.edges@[index].source,
            route.nodes@[index],
        ) && route_identity_equal_spec(route.edges@[index].target, route.nodes@[index + 1])
    }) by {
        reveal(route_valid_spec);
    }
}

pub(crate) proof fn publication_spec_iff(input: RoutePublication)
    ensures
        publication_spec(input) == match input {
            RoutePublication::Complete { source, target, route } => {
                route_valid_spec(route) && route.nodes@.len() > 0 && route_identity_equal_spec(
                    route.nodes@[0],
                    source,
                ) && route_identity_equal_spec(route.nodes@[route.nodes@.len() - 1], target)
            },
            RoutePublication::Partial { source, route } => {
                route_valid_spec(route) && route.nodes@.len() > 0 && route_identity_equal_spec(
                    route.nodes@[0],
                    source,
                )
            },
        },
{
    assert(publication_spec(input) == match input {
        RoutePublication::Complete { source, target, route } => {
            route_valid_spec(route) && route.nodes@.len() > 0 && route_identity_equal_spec(
                route.nodes@[0],
                source,
            ) && route_identity_equal_spec(route.nodes@[route.nodes@.len() - 1], target)
        },
        RoutePublication::Partial { source, route } => {
            route_valid_spec(route) && route.nodes@.len() > 0 && route_identity_equal_spec(
                route.nodes@[0],
                source,
            )
        },
    }) by {
        reveal(publication_spec);
    }
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == route_identity_equal_spec(left, right),
))]
#[cfg_attr(flux, flux::sig(fn(left: RouteIdentity, right: RouteIdentity) -> bool))]
pub(crate) fn route_identity_equal(left: RouteIdentity, right: RouteIdentity) -> bool {
    route_bytes_equal(left.account, right.account)
        && route_bytes_equal(left.region, right.region)
        && route_bytes_equal(left.service, right.service)
        && route_bytes_equal(left.resource_id, right.resource_id)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == route_edge_valid_spec(edge, source, target),
))]
#[cfg_attr(flux, flux::sig(fn(edge: RouteEdge, source: RouteIdentity, target: RouteIdentity) -> Result<(), RoutePublicationError>))]
pub(crate) fn validate_route_edge(
    edge: RouteEdge,
    source: RouteIdentity,
    target: RouteIdentity,
) -> Result<(), RoutePublicationError> {
    if !edge.verified {
        return Err(RoutePublicationError::UnverifiedEdge);
    }
    if !route_identity_equal(edge.source, source) || !route_identity_equal(edge.target, target) {
        return Err(RoutePublicationError::EdgeMismatch);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == publication_spec(input),
    result.is_ok() ==> result->Ok_0.nodes@ == publication_route(input).nodes@,
    result.is_ok() ==> result->Ok_0.edges@ == publication_route(input).edges@,
))]
#[cfg_attr(flux, flux::sig(fn(input: RoutePublication) -> Result<RoutePath, RoutePublicationError>))]
pub(crate) fn publish_route(input: RoutePublication) -> Result<RoutePath, RoutePublicationError> {
    #[cfg(inventory_verus)]
    proof_decl! { let ghost input_spec = input; }
    #[cfg(inventory_verus)]
    proof! { assert(input_spec == input); }
    let (route, source, target) = match input {
        RoutePublication::Complete {
            source,
            target,
            route,
        } => (route, source, Some(target)),
        RoutePublication::Partial { source, route } => (route, source, None),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(publication_route);
        reveal(route_identity_equal_spec);
        reveal(publication_source_matches);
        reveal(publication_target_matches);
        match input_spec {
            RoutePublication::Complete { source: expected_source, target: expected_target, route: expected_route } => {
                assert(expected_route.nodes@ == route.nodes@);
                assert(expected_route.edges@ == route.edges@);
                assert(route_identity_equal_spec(source, expected_source));
                match target {
                    Some(actual_target) => {
                        assert(route_identity_equal_spec(actual_target, expected_target));
                    }
                    None => assert(false),
                }
            }
            RoutePublication::Partial { source: expected_source, route: expected_route } => {
                assert(expected_route.nodes@ == route.nodes@);
                assert(expected_route.edges@ == route.edges@);
                assert(route_identity_equal_spec(source, expected_source));
                match target {
                    Some(_) => assert(false),
                    None => {}
                }
            }
        }
        publication_spec_parts(input_spec, route, source, target);
    }
    let edge_count = match route.edges.len().checked_add(1) {
        Some(count) => count,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(route.edges.len().checked_add(1).is_none());
                reveal(route_valid_spec);
                assert(!publication_spec(input_spec));
            }
            return Err(RoutePublicationError::Shape);
        }
    };
    if route.nodes.len() != edge_count {
        #[cfg(inventory_verus)]
        proof! {
            assert((edge_count as int) == route.edges@.len() + 1);
            reveal(route_valid_spec);
            assert(!publication_spec(input_spec));
        }
        return Err(RoutePublicationError::Shape);
    }
    if route.nodes.is_empty() {
        #[cfg(inventory_verus)]
        proof! {
            assert(route.nodes@.len() == 0);
            assert(!publication_spec(input_spec));
        }
        return Err(RoutePublicationError::Shape);
    }
    #[allow(
        clippy::indexing_slicing,
        reason = "The preceding is_empty check proves index 0 is in bounds"
    )]
    let source_valid = route_identity_equal(route.nodes[0], source);
    if !source_valid {
        #[cfg(inventory_verus)]
        proof! {
            assert(route.nodes@.len() > 0);
            assert(call_ensures(route_identity_equal, (route.nodes@[0 as int], source), source_valid));
            assert(!publication_spec(input_spec));
        }
        return Err(RoutePublicationError::SourceMismatch);
    }
    if let Some(actual_target) = target {
        #[allow(
            clippy::indexing_slicing,
            clippy::arithmetic_side_effects,
            reason = "The preceding shape and is_empty checks prove a nonempty route and a valid last index"
        )]
        let target_valid = route_identity_equal(route.nodes[route.nodes.len() - 1], actual_target);
        if !target_valid {
            #[cfg(inventory_verus)]
            proof! {
                assert(route.nodes@.len() > 0);
                assert(call_ensures(
                    route_identity_equal,
                    (route.nodes@[route.nodes@.len() - 1], actual_target),
                    target_valid,
                ));
                assert(!publication_spec(input_spec));
            }
            return Err(RoutePublicationError::TargetMismatch);
        }
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= route.edges.len(),
            input_spec == input,
            publication_route(input_spec).nodes@ == route.nodes@,
            publication_route(input_spec).edges@ == route.edges@,
            publication_source_matches(input_spec, source),
            publication_target_matches(input_spec, target),
            route.nodes.len() == route.edges.len() + 1,
            forall|i: int| #![trigger route.edges@[i]] 0 <= i < index ==> {
                route.edges@[i].verified
                    && route_identity_equal_spec(route.edges@[i].source, route.nodes@[i])
                    && route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1])
            },
        decreases route.edges.len() - index,
    ))]
    while index < route.edges.len() {
        #[allow(
            clippy::indexing_slicing,
            clippy::arithmetic_side_effects,
            reason = "The loop condition and Verus invariant prove all edge/node indices and index + 1 are in bounds"
        )]
        let validation = validate_route_edge(
            route.edges[index],
            route.nodes[index],
            route.nodes[index + 1],
        );
        match validation {
            Ok(()) => {}
            Err(error) => {
                #[cfg(inventory_verus)]
                proof! {
                    assert(input_spec == input);
                    publication_spec_parts(input_spec, route, source, target);
                    assert(call_ensures(
                        validate_route_edge,
                        (route.edges@[index as int], route.nodes@[index as int], route.nodes@[index as int + 1]),
                        validation,
                    ));
                    assert(0 <= index as int);
                    assert((index as int) < route.edges@.len());
                    route_valid_spec_edge(route, index as int);
                    reveal(route_edge_valid_spec);
                    assert(!validation.is_ok());
                    assert(!publication_spec(input_spec)) by {
                        if publication_spec(input_spec) {
                            assert(route_valid_spec(route));
                            assert(route.edges@[index as int].verified);
                            assert(route_identity_equal_spec(
                                route.edges@[index as int].source,
                                route.nodes@[index as int],
                            ));
                            assert(route_identity_equal_spec(
                                route.edges@[index as int].target,
                                route.nodes@[index as int + 1],
                            ));
                            assert(route_edge_valid_spec(
                                route.edges@[index as int],
                                route.nodes@[index as int],
                                route.nodes@[index as int + 1],
                            ));
                            assert(validation.is_ok());
                        }
                    }
                }
                return Err(error);
            }
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(route_valid_spec);
        reveal(route_identity_equal_spec);
        assert(index == route.edges@.len());
        assert(route.nodes@.len() == route.edges@.len() + 1);
        assert(route.nodes@.len() > 0);
        assert(route_identity_equal_spec(route.nodes@[0], source));
        match target {
            Some(actual_target) => {
                assert(route_identity_equal_spec(route.nodes@[route.nodes@.len() - 1], actual_target));
            }
            None => {}
        }
        assert forall|i: int| #![trigger route.edges@[i]]
            0 <= i < route.edges@.len() implies {
                route.edges@[i].verified
                    && route_identity_equal_spec(route.edges@[i].source, route.nodes@[i])
                    && route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1])
            } by {
                assert(0 <= i < index);
                assert(route.edges@[i].verified);
                assert(route_identity_equal_spec(route.edges@[i].source, route.nodes@[i]));
                assert(route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1]));
            };
        assert(route_valid_spec(route));
        assert(publication_spec(input_spec));
    }
    Ok(route)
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
        return ClaimDecision::Resolved;
    }
    if ambiguous && verified_ambiguous {
        return ClaimDecision::Ambiguous;
    }
    if resolved || ambiguous {
        return ClaimDecision::Unverified;
    }
    ClaimDecision::Unresolved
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

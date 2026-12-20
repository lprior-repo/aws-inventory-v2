#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
use vstd::prelude::*;
use vstd::string::StringSliceAdditionalSpecFns;

#[path = "../../crates/assessment/src/maps/path/decision.rs"]
mod path;

verus! {

fn identity(resource_id: &'static [u8]) -> (result: path::RouteIdentity<'static>)
    ensures
        result.resource_id@ == resource_id@,
{
    path::RouteIdentity {
        account: b"123456789012",
        region: b"us-east-1",
        service: b"aws::ec2::instance",
        resource_id,
    }
}

fn verified_edge(
    source: path::RouteIdentity<'static>,
    target: path::RouteIdentity<'static>,
    relation: &'static str,
    provenance: &'static str,
) -> (result: path::RouteEdge<'static>)
    ensures
        result.verified,
        result.source.account@ == source.account@,
        result.source.region@ == source.region@,
        result.source.service@ == source.service@,
        result.source.resource_id@ == source.resource_id@,
        result.target.account@ == target.account@,
        result.target.region@ == target.region@,
        result.target.service@ == target.service@,
        result.target.resource_id@ == target.resource_id@,
        result.relation@ == relation@,
        result.provenance@ == provenance@,
{
    path::RouteEdge { source, target, relation, provenance, evidence: &[], verified: true }
}

fn text_matches(value: &str, expected: &str) -> (result: bool)
    ensures
        result == (value@ == expected@),
{
    value == expected
}

fn complete_route_preserves_actual_provenance() -> (accepted: bool)
    ensures
        accepted,
{
    let a = identity(b"a");
    let b = identity(b"b");
    let c = identity(b"c");
    let edge_ab = verified_edge(a, b, "attached-to", "reviewed-rule");
    let edge_bc = verified_edge(b, c, "runs-on", "reviewed-rule");
    let input = path::RoutePublication::Complete {
        source: a,
        target: c,
        route: path::RoutePath { nodes: vec![a, b, c], edges: vec![edge_ab, edge_bc] },
    };
    let ghost input_spec = input;
    let published = path::publish_route(input);
    proof! {
        assert(call_ensures(path::publish_route, (input_spec,), published));
        path::publication_spec_iff(input_spec);
        match input_spec {
            path::RoutePublication::Complete { source, target, route } => {
                assert(route.nodes@.len() == 3);
                assert(route.edges@.len() == 2);
                assert(route.edges@[0].provenance@ == "reviewed-rule"@);
                assert(route.edges@[1].relation@ == "runs-on"@);
                path::route_valid_spec_iff(route);
                path::route_identity_equal_spec_iff(route.edges@[0].source, route.nodes@[0]);
                path::route_identity_equal_spec_iff(route.edges@[0].target, route.nodes@[1]);
                path::route_identity_equal_spec_iff(route.edges@[1].source, route.nodes@[1]);
                path::route_identity_equal_spec_iff(route.edges@[1].target, route.nodes@[2]);
                path::route_identity_equal_spec_iff(route.nodes@[0], source);
                path::route_identity_equal_spec_iff(route.nodes@[2], target);
                assert(route.edges@[0].verified);
                assert(route.edges@[1].verified);
                assert forall|i: int| #![trigger route.edges@[i]]
                    0 <= i < route.edges@.len() implies {
                        route.edges@[i].verified
                            && path::route_identity_equal_spec(route.edges@[i].source, route.nodes@[i])
                            && path::route_identity_equal_spec(route.edges@[i].target, route.nodes@[i + 1])
                    } by {
                        if i == 0 {
                            assert(route.edges@[0].verified);
                            assert(path::route_identity_equal_spec(route.edges@[0].source, route.nodes@[0]));
                            assert(path::route_identity_equal_spec(route.edges@[0].target, route.nodes@[1]));
                        } else {
                            assert(i == 1);
                            assert(route.edges@[1].verified);
                            assert(path::route_identity_equal_spec(route.edges@[1].source, route.nodes@[1]));
                            assert(path::route_identity_equal_spec(route.edges@[1].target, route.nodes@[2]));
                        }
                    };
                assert(path::route_valid_spec(route));
                assert(route.nodes@.len() > 0);
                assert(path::route_identity_equal_spec(route.nodes@[0], source));
                assert(path::route_identity_equal_spec(route.nodes@[2], target));
                assert(published.is_ok());
            }
            path::RoutePublication::Partial { .. } => {
                assert(false);
            }
        }
    }
    match published {
        Ok(route) => {
            proof! {
                path::publication_route_nodes_iff(input_spec);
                path::publication_route_edges_iff(input_spec);
                assert(route.nodes@ == path::publication_route(input_spec).nodes@);
                assert(route.edges@ == path::publication_route(input_spec).edges@);
                assert(route.nodes@.len() == 3);
                assert(route.edges@.len() == 2);
                match input_spec {
                    path::RoutePublication::Complete { route: expected_route, .. } => {
                        assert(route.edges@ == expected_route.edges@);
                        assert(expected_route.edges@[0].provenance@ == "reviewed-rule"@);
                        assert(expected_route.edges@[1].relation@ == "runs-on"@);
                    }
                    path::RoutePublication::Partial { .. } => assert(false),
                }
                assert(route.edges@[0].provenance@ == "reviewed-rule"@);
                assert(route.edges@[1].relation@ == "runs-on"@);
            }
            let provenance_matches = text_matches(route.edges[0].provenance, "reviewed-rule");
            let relation_matches = text_matches(route.edges[1].relation, "runs-on");
            proof! {
                assert(call_ensures(
                    text_matches,
                    (route.edges@[0].provenance, "reviewed-rule"),
                    provenance_matches,
                ));
                assert(call_ensures(
                    text_matches,
                    (route.edges@[1].relation, "runs-on"),
                    relation_matches,
                ));
                assert(provenance_matches);
                assert(relation_matches);
            }
            route.nodes.len() == 3 && route.edges.len() == 2 && provenance_matches
                && relation_matches
        },
        Err(_) => false,
    }
}

fn edge_identity_mismatch_is_rejected() -> (rejected: bool)
    ensures
        rejected,
{
    let a = identity(b"a");
    let b = identity("b".as_bytes());
    let c = identity("c".as_bytes());
    let edge_ab = verified_edge(a, b, "attached-to", "reviewed-rule");
    let edge_bc = verified_edge(b, c, "runs-on", "reviewed-rule");
    let input = path::RoutePublication::Complete {
        source: a,
        target: b,
        route: path::RoutePath { nodes: vec![a, c, b], edges: vec![edge_ab, edge_bc] },
    };
    let ghost input_spec = input;
    let published = path::publish_route(input);
    proof! {
        assert(call_ensures(path::publish_route, (input_spec,), published));
        path::publication_spec_iff(input_spec);
        reveal_strlit("b");
        reveal_strlit("c");
        vstd::string::is_ascii_spec_bytes("b");
        vstd::string::is_ascii_spec_bytes("c");
        reveal_with_fuel(vstd::utf8::encode_utf8, 3);
        assert("b".spec_bytes() =~= seq![98u8]);
        assert("c".spec_bytes() =~= seq![99u8]);
        assert(b.resource_id@[0] == 98u8);
        assert(c.resource_id@[0] == 99u8);
        assert(98u8 != 99u8);
        assert(b.resource_id@ != c.resource_id@) by {
            if b.resource_id@ == c.resource_id@ {
                assert(b.resource_id@[0] == c.resource_id@[0]);
            }
        }
        assert(b.resource_id@ == "b".spec_bytes());
        assert(c.resource_id@ == "c".spec_bytes());
        assert(edge_ab.target.resource_id@ == b.resource_id@);
        match input_spec {
            path::RoutePublication::Complete { source, target, route } => {
                assert(route.nodes@.len() == 3);
                assert(route.edges@.len() == 2);
                path::route_valid_spec_edge(route, 0);
                path::route_identity_equal_spec_iff(route.edges@[0].target, route.nodes@[1]);
                assert(route.edges@[0].target.resource_id@ == b.resource_id@);
                assert(route.nodes@[1].resource_id@ == c.resource_id@);
                assert(b.resource_id@ != c.resource_id@);
                assert(route.edges@[0].target.resource_id@ != route.nodes@[1].resource_id@);
                assert(!path::route_identity_equal_spec(route.edges@[0].target, route.nodes@[1]));
                assert(!published.is_ok()) by {
                    if published.is_ok() {
                        assert(path::route_valid_spec(route));
                    }
                }
            }
            path::RoutePublication::Partial { .. } => {
                assert(false);
            }
        }
    }
    matches!(published, Err(_))
}

fn selected_endpoint_mismatch_is_rejected() -> (rejected: bool)
    ensures
        rejected,
{
    let a = identity(b"a");
    let b = identity("b".as_bytes());
    let c = identity("c".as_bytes());
    let edge_ab = verified_edge(a, b, "attached-to", "reviewed-rule");
    let edge_bc = verified_edge(b, c, "runs-on", "reviewed-rule");
    let input = path::RoutePublication::Complete {
        source: a,
        target: b,
        route: path::RoutePath { nodes: vec![a, b, c], edges: vec![edge_ab, edge_bc] },
    };
    let ghost input_spec = input;
    let published = path::publish_route(input);
    proof! {
        assert(call_ensures(path::publish_route, (input_spec,), published));
        path::publication_spec_iff(input_spec);
        reveal_strlit("b");
        reveal_strlit("c");
        vstd::string::is_ascii_spec_bytes("b");
        vstd::string::is_ascii_spec_bytes("c");
        reveal_with_fuel(vstd::utf8::encode_utf8, 3);
        assert("b".spec_bytes() =~= seq![98u8]);
        assert("c".spec_bytes() =~= seq![99u8]);
        assert(b.resource_id@[0] == 98u8);
        assert(c.resource_id@[0] == 99u8);
        assert(98u8 != 99u8);
        assert(b.resource_id@ != c.resource_id@) by {
            if b.resource_id@ == c.resource_id@ {
                assert(b.resource_id@[0] == c.resource_id@[0]);
            }
        }
        assert(b.resource_id@ == "b".spec_bytes());
        assert(c.resource_id@ == "c".spec_bytes());
        match input_spec {
            path::RoutePublication::Complete { source, target, route } => {
                assert(route.nodes@.len() == 3);
                assert(route.edges@.len() == 2);
                path::route_identity_equal_spec_iff(route.nodes@[2], target);
                assert(route.nodes@[2].resource_id@ == c.resource_id@);
                assert(target.resource_id@ == b.resource_id@);
                assert(b.resource_id@ != c.resource_id@);
                assert(c.resource_id@ != b.resource_id@);
                assert(route.nodes@[2].resource_id@ != target.resource_id@);
                assert(!path::route_identity_equal_spec(route.nodes@[2], target));
                assert(!published.is_ok()) by {
                    if published.is_ok() {
                        assert(path::route_identity_equal_spec(route.nodes@[2], target));
                    }
                }
            }
            path::RoutePublication::Partial { .. } => {
                assert(false);
            }
        }
    }
    matches!(published, Err(_))
}

fn unverified_edge_is_rejected() -> (rejected: bool)
    ensures
        rejected,
{
    let a = identity(b"a");
    let b = identity(b"b");
    let mut edge = verified_edge(a, b, "attached-to", "reviewed-rule");
    edge.verified = false;
    let input = path::RoutePublication::Complete {
        source: a,
        target: b,
        route: path::RoutePath { nodes: vec![a, b], edges: vec![edge] },
    };
    let ghost input_spec = input;
    let published = path::publish_route(input);
    proof! {
        assert(call_ensures(path::publish_route, (input_spec,), published));
        path::publication_spec_iff(input_spec);
        match input_spec {
            path::RoutePublication::Complete { source, target, route } => {
                assert(route.nodes@.len() == 2);
                assert(route.edges@.len() == 1);
                path::route_valid_spec_edge(route, 0);
                assert(!route.edges@[0].verified);
                assert(!published.is_ok()) by {
                    if published.is_ok() {
                        assert(path::route_valid_spec(route));
                    }
                }
            }
            path::RoutePublication::Partial { .. } => {
                assert(false);
            }
        }
    }
    matches!(published, Err(_))
}

fn main() {
    let complete = complete_route_preserves_actual_provenance();
    let edge_mismatch = edge_identity_mismatch_is_rejected();
    let selected_endpoint = selected_endpoint_mismatch_is_rejected();
    let unverified = unverified_edge_is_rejected();
    let repeated = complete_route_preserves_actual_provenance();
    proof! {
        assert(complete);
        assert(edge_mismatch);
        assert(selected_endpoint);
        assert(unverified);
        assert(repeated);
    }
}

} // verus!

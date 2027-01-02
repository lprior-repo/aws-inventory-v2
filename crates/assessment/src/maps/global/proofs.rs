use super::{EdgeTopology, edge_topology, project_global};
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};

fn resource(region: &'static str, id: &'static str) -> Option<ResourceKey> {
    Endpoint::new("123456789012", region, "aws::ec2::instance", id)
        .ok()?
        .resource_key()
        .ok()
}

fn reference(region: &'static str, id: &'static str) -> Option<Reference<'static>> {
    Reference::new(
        &ReferenceScope::new("123456789012", region, "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &["aws::ec2::instance"],
    )
    .ok()
}

fn resolved_edge() -> Option<ReferenceOutcome<'static>> {
    let from = Endpoint::new("123456789012", "us-west-2", "aws::ec2::instance", "source").ok()?;
    let to = Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", "target").ok()?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        reference("us-east-1", "target")?,
        to,
        &["proof-key"],
    )
    .ok()
}

#[kani::proof]
fn decision_classifies_exact_region_and_resolution_states() {
    let resolved: bool = kani::any();
    let ambiguous: bool = kani::any();
    let same =
        super::decision::topology_for_resolution(resolved, ambiguous, "us-west-2", "us-west-2");
    let cross =
        super::decision::topology_for_resolution(resolved, ambiguous, "us-west-2", "us-east-1");
    if resolved {
        assert_eq!(same, EdgeTopology::SameRegion);
        assert_eq!(cross, EdgeTopology::CrossRegion);
        kani::cover!(same == EdgeTopology::SameRegion);
        kani::cover!(cross == EdgeTopology::CrossRegion);
    } else if ambiguous {
        assert_eq!(same, EdgeTopology::Ambiguous);
        assert_eq!(cross, EdgeTopology::Ambiguous);
        kani::cover!(same == EdgeTopology::Ambiguous);
    } else {
        assert_eq!(same, EdgeTopology::Unresolved);
        assert_eq!(cross, EdgeTopology::Unresolved);
        kani::cover!(cross == EdgeTopology::Unresolved);
    }
}

#[kani::proof]
#[kani::unwind(65)]
fn global_consumer_keeps_two_regions_and_relation_identity() {
    let (Some(source), Some(target), Some(edge)) = (
        resource("us-west-2", "source"),
        resource("us-east-1", "target"),
        resolved_edge(),
    ) else {
        assert!(false);
        return;
    };
    let nodes = [source, target];
    let edges = [edge];
    let result = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    });
    let Ok(graph) = result else {
        assert!(false);
        return;
    };
    let view = project_global(&graph);
    let projected_nodes: Vec<_> = view.nodes().collect();
    let [west, east] = projected_nodes.as_slice() else {
        assert!(false);
        return;
    };
    assert_eq!(west.region().as_str(), "us-west-2");
    assert_eq!(east.region().as_str(), "us-east-1");
    assert_eq!(west.resource().id.as_str(), "source");
    assert_eq!(east.resource().id.as_str(), "target");
    let projected_edges: Vec<_> = view.edges().collect();
    let [retained] = projected_edges.as_slice() else {
        assert!(false);
        return;
    };
    assert_eq!(retained.topology(), EdgeTopology::CrossRegion);
    assert_eq!(retained.relationship().relation(), "references");
    assert_eq!(
        retained.relationship().provenance(),
        EdgeSource::ReviewedRule
    );
    assert_eq!(retained.relationship().evidence_keys(), &["proof-key"]);
    assert!(retained.relationship().edge().is_some());
    kani::cover!(retained.topology() == EdgeTopology::CrossRegion);
}

#[kani::proof]
#[kani::unwind(65)]
fn global_consumer_keeps_unresolved_target_without_inventing_resource() {
    let (Some(source), Some(from), Some(target)) = (
        resource("us-west-2", "source"),
        Endpoint::new("123456789012", "us-west-2", "aws::ec2::instance", "source").ok(),
        reference("us-east-1", "missing"),
    ) else {
        assert!(false);
        return;
    };
    let Ok(edge) = ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new("references", EdgeSource::Model),
        target,
        &["unresolved-proof"],
    ) else {
        assert!(false);
        return;
    };
    let nodes = [source];
    let edges = [edge];
    let result = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    });
    let Ok(graph) = result else {
        assert!(false);
        return;
    };
    let view = project_global(&graph);
    assert_eq!(view.coverage(), SnapshotCoverage::Partial);
    assert_eq!(view.nodes().count(), 1);
    let projected_edges: Vec<_> = view.edges().collect();
    let [retained] = projected_edges.as_slice() else {
        assert!(false);
        return;
    };
    assert_eq!(retained.topology(), EdgeTopology::Unresolved);
    assert_eq!(retained.relationship().target().region(), "us-east-1");
    assert_eq!(retained.relationship().target().value(), "missing");
    assert!(retained.relationship().edge().is_none());
    kani::cover!(edge_topology(retained.relationship()) == EdgeTopology::Unresolved);
}

#[kani::proof]
#[kani::unwind(65)]
fn one_region_consumer_preserves_identity_without_synthetic_region() {
    let region_case: u8 = kani::any();
    let region = match region_case {
        0 => "us-east-1",
        1 => "us-east-2",
        2 => "global",
        _ => "invalid-region",
    };
    match resource(region, "only-node") {
        Some(node) if region_case <= 2 => {
            let nodes = [node];
            let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
                coverage: SnapshotCoverage::Complete,
                nodes: &nodes,
                edges: &[],
                evidence: &[],
            });
            let Ok(graph) = graph else {
                assert!(false);
                return;
            };
            let view = project_global(&graph);
            let projected: Vec<_> = view.nodes().collect();
            let [only] = projected.as_slice() else {
                assert!(false);
                return;
            };
            assert_eq!(only.region().as_str(), region);
            assert_eq!(only.resource().id.as_str(), "only-node");
            assert_eq!(view.edges().count(), 0);
            kani::cover!(region_case == 0 && only.region().as_str() == "us-east-1");
            kani::cover!(region_case == 1 && only.region().as_str() == "us-east-2");
            kani::cover!(region_case == 2 && only.region().as_str() == "global");
        }
        None if region_case > 2 => {
            kani::cover!(region_case == 3);
            kani::cover!(region_case == u8::MAX);
        }
        _ => assert!(false),
    }
}

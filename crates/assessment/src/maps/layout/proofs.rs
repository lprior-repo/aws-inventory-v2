use super::{layout, LayoutError, MAX_LAYOUT_COLUMNS, MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};
use super::super::graph::{SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};

fn key(id: &'static str) -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("aws::ec2::instance").ok()?,
        id: ResourceId::parse(id).ok()?,
    })
}

fn input<'a>(nodes: &'a [ResourceKey]) -> SnapshotEvidence<'a> {
    SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges: &[],
        evidence: &[],
    }
}

fn endpoint(id: &'static str) -> Option<Endpoint<'static>> {
    Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", id).ok()
}

fn reference(id: &'static str) -> Option<Reference<'static>> {
    Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &["aws::ec2::instance"],
    )
    .ok()
}

fn unresolved_edge() -> Option<ReferenceOutcome<'static>> {
    ReferenceOutcome::unresolved(
        endpoint("source")?,
        "references",
        EdgeSource::Model,
        reference("target")?,
        &["fact-1"],
    )
    .ok()
}

#[kani::proof]
#[kani::unwind(32)]
fn empty_graph_yields_an_empty_layout_with_no_coordinate_allocation() {
    let empty_nodes: [ResourceKey; 0] = [];
    let layout = layout(&input(&empty_nodes));
    let Ok(layout) = layout else {
        assert!(false);
        return;
    };
    assert!(layout.positions().is_empty());
    assert_eq!(layout.positions.capacity(), 0);
    kani::cover!(
        layout.positions().is_empty() && layout.positions.capacity() == 0,
        "valid empty layout allocates zero coordinates"
    );
}

#[kani::proof]
#[kani::unwind(96)]
fn permuted_input_nodes_have_identical_production_positions() {
    let (Some(first), Some(second), Some(third)) = (key("a"), key("b"), key("c")) else {
        assert!(false);
        return;
    };
    let forward_nodes = [first.clone(), second.clone(), third.clone()];
    let reverse_nodes = [third, second, first];
    let (Ok(forward), Ok(reverse)) = (layout(&input(&forward_nodes)), layout(&input(&reverse_nodes)))
    else {
        assert!(false);
        return;
    };
    assert_eq!(forward, reverse);
    assert_eq!(forward.positions().len(), 3);
    for (index, position) in forward.positions().iter().enumerate() {
        assert_eq!(position.x(), index % MAX_LAYOUT_COLUMNS);
        assert_eq!(position.y(), index / MAX_LAYOUT_COLUMNS);
    }
    kani::cover!(forward == reverse, "production graph permutations produce equal layouts");
}

#[kani::proof]
#[kani::unwind(2_100)]
fn valid_layout_then_node_overflow_returns_exact_error_without_partial_layout() {
    let (Some(valid_node), Some(overflow_node)) = (key("valid"), key("overflow")) else {
        assert!(false);
        return;
    };
    let valid_nodes = [valid_node];
    let valid_layout = layout(&input(&valid_nodes));
    let Ok(valid_layout) = valid_layout else {
        assert!(false);
        return;
    };
    assert_eq!(valid_layout.positions().len(), 1);

    let mut excessive_nodes = Vec::new();
    if excessive_nodes.try_reserve_exact(MAX_LAYOUT_NODES + 1).is_err() {
        assert!(false);
        return;
    }
    for _ in 0..MAX_LAYOUT_NODES {
        excessive_nodes.push(overflow_node.clone());
    }
    let Some(last_node) = key("last-node") else {
        assert!(false);
        return;
    };
    excessive_nodes.push(last_node);
    let result = layout(&input(&excessive_nodes));
    match &result {
        Err(LayoutError::NodeLimitExceeded { actual, limit }) => {
            assert_eq!(*actual, MAX_LAYOUT_NODES + 1);
            assert_eq!(*limit, MAX_LAYOUT_NODES);
        }
        _ => assert!(false),
    }
    assert_eq!(valid_layout.positions().len(), 1);
    kani::cover!(
        matches!(&result, Err(LayoutError::NodeLimitExceeded { actual, limit })
            if *actual == MAX_LAYOUT_NODES + 1 && *limit == MAX_LAYOUT_NODES),
        "oversized node input returns the typed bound error"
    );
}

#[kani::proof]
#[kani::unwind(4_200)]
fn valid_layout_then_edge_overflow_returns_exact_error_without_partial_layout() {
    let Some(node) = key("source") else {
        assert!(false);
        return;
    };
    let nodes = [node];
    let valid_layout = layout(&input(&nodes));
    let Ok(valid_layout) = valid_layout else {
        assert!(false);
        return;
    };
    assert_eq!(valid_layout.positions().len(), 1);

    let Some(edge) = unresolved_edge() else {
        assert!(false);
        return;
    };
    let mut edges = Vec::new();
    if edges.try_reserve_exact(MAX_LAYOUT_EDGES + 1).is_err() {
        assert!(false);
        return;
    }
    for _ in 0..=MAX_LAYOUT_EDGES {
        edges.push(edge.clone());
    }
    let result = layout(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    });
    match &result {
        Err(LayoutError::EdgeLimitExceeded { actual, limit }) => {
            assert_eq!(*actual, MAX_LAYOUT_EDGES + 1);
            assert_eq!(*limit, MAX_LAYOUT_EDGES);
        }
        _ => assert!(false),
    }
    assert_eq!(valid_layout.positions().len(), 1);
    kani::cover!(
        matches!(&result, Err(LayoutError::EdgeLimitExceeded { actual, limit })
            if *actual == MAX_LAYOUT_EDGES + 1 && *limit == MAX_LAYOUT_EDGES),
        "oversized edge input returns the typed bound error"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn incomplete_coverage_never_publishes_a_layout() {
    let nodes: [ResourceKey; 0] = [];
    let edges: [ReferenceOutcome<'static>; 0] = [];
    let evidence: [crate::evidence::fact::Finding; 0] = [];
    for coverage in [
        SnapshotCoverage::Partial,
        SnapshotCoverage::Failed,
        SnapshotCoverage::Unobserved,
    ] {
        let result = layout(&SnapshotEvidence {
            coverage,
            nodes: &nodes,
            edges: &edges,
            evidence: &evidence,
        });
        assert_eq!(result, Err(LayoutError::CoverageUnavailable(coverage)));
        kani::cover!(
            matches!(result, Err(LayoutError::CoverageUnavailable(_))),
            "incomplete coverage returns an explicit rejection"
        );
    }
}

#[kani::proof]
fn configured_layout_bounds_match_the_canonical_graph_boundary() {
    assert_eq!(MAX_LAYOUT_NODES, super::super::graph::MAX_GRAPH_NODES);
    assert_eq!(MAX_LAYOUT_EDGES, super::super::graph::MAX_GRAPH_EDGES);
    assert_eq!(MAX_LAYOUT_COLUMNS, 64);
}

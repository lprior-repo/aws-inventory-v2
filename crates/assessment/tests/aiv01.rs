use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Envelope, Finding, ReasonCode,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, MAX_GRAPH_EDGES, MAX_GRAPH_NODES, SnapshotCoverage,
    SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{Endpoint, Reference, ReferenceOutcome, Resolution};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", id)
}

fn reference(id: &str) -> Result<Reference<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &["aws::ec2::instance"],
    )
}

fn observed_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::resolved(
        from,
        relation,
        EdgeSource::ReviewedRule,
        reference(to.id())?,
        to,
        evidence,
    )
}

fn unresolved_edge<'a>(
    from: Endpoint<'a>,
    target_id: &'a str,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        from,
        relation,
        EdgeSource::Model,
        reference(target_id)?,
        evidence,
    )
}

fn finding() -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    let envelope = Envelope::new(
        CoverageClass::Fresh,
        ReasonCode::None,
        7,
        1000,
        AmountBasis::Absent,
    )?;
    Finding::new(b"map.graph", b"v1", b"r1", b"snapshot", 1, envelope)
}

fn nodes(count: usize) -> Result<Vec<ResourceKey>, inventory_core::inventory::InventoryError> {
    (0..count).map(|index| key(&format!("r-{index}"))).collect()
}

fn repeated_edges(
    count: usize,
) -> Result<Vec<ReferenceOutcome<'static>>, inventory_assessment::snapshot::s05::CodecError> {
    let evidence = ["e1"];
    let edge = observed_edge(endpoint("r-1")?, endpoint("r-2")?, "attaches", &evidence)?;
    Ok(vec![edge; count])
}

fn graph_input<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    evidence: &'a [Finding],
) -> SnapshotEvidence<'a> {
    SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges,
        evidence,
    }
}

#[test]
fn valid_snapshot_retains_resolved_unresolved_edges_and_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?, key("r2")?];
    let keys_a = ["e7"];
    let keys_b = ["e8"];
    let edges = [
        observed_edge(endpoint("r1")?, endpoint("r2")?, "attaches", &keys_a)?,
        unresolved_edge(endpoint("r2")?, "missing", "references", &keys_b)?,
    ];
    let fact = [finding()?];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &fact))?;

    assert_eq!(graph.coverage(), SnapshotCoverage::Complete);
    assert_eq!(graph.nodes().len(), 2);
    assert_eq!(graph.nodes()[0].id.as_str(), "r1");
    assert_eq!(graph.nodes()[1].id.as_str(), "r2");
    assert_eq!(graph.edges().len(), 2);
    assert_eq!(graph.edges()[0].relation(), "attaches");
    assert_eq!(graph.edges()[0].evidence_keys(), &["e7"]);
    assert!(matches!(
        graph.edges()[0].resolution(),
        Resolution::Resolved(_)
    ));
    assert_eq!(graph.edges()[1].relation(), "references");
    assert_eq!(graph.edges()[1].evidence_keys(), &["e8"]);
    assert_eq!(graph.edges()[1].target().value(), "missing");
    assert!(matches!(
        graph.edges()[1].resolution(),
        Resolution::Unresolved
    ));
    assert_eq!(graph.evidence().len(), 1);
    assert_eq!(graph.evidence()[0].stable_id(), fact[0].stable_id());
    Ok(())
}

#[test]
fn input_permutation_produces_the_same_canonical_records() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("r1")?, key("r2")?];
    let keys_a = ["e7"];
    let keys_b = ["e8"];
    let edges = [
        observed_edge(endpoint("r1")?, endpoint("r2")?, "attaches", &keys_a)?,
        unresolved_edge(endpoint("r2")?, "missing", "references", &keys_b)?,
    ];
    let fact = [finding()?];
    let reversed_nodes = [nodes[1].clone(), nodes[0].clone()];
    let reversed_edges = [edges[1].clone(), edges[0].clone()];
    let normal = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &fact))?;
    let reversed =
        CanonicalGraph::from_snapshot(&graph_input(&reversed_nodes, &reversed_edges, &fact))?;
    assert_eq!(normal, reversed);
    Ok(())
}

#[test]
fn duplicate_node_after_success_returns_error_without_a_graph()
-> Result<(), Box<dyn std::error::Error>> {
    let first = [key("r1")?];
    let successful = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &first,
        edges: &[],
        evidence: &[],
    });
    assert_eq!(
        successful
            .as_ref()
            .map(CanonicalGraph::nodes)
            .map(|nodes| nodes.len()),
        Ok(1)
    );

    let duplicate = [key("r1")?, key("r1")?];
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &duplicate,
            edges: &[],
            evidence: &[],
        }),
        Err(GraphError::DuplicateNodeId(duplicate[0].clone()))
    );
    Ok(())
}

#[test]
fn duplicate_observation_is_rejected_instead_of_reordered_as_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let duplicate = [finding()?, finding()?];
    let observation = duplicate[0].observation_key();
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &duplicate,
        }),
        Err(GraphError::DuplicateEvidence(observation))
    );
    Ok(())
}

#[test]
fn edge_source_must_be_a_snapshot_node() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [unresolved_edge(
        endpoint("missing")?,
        "unresolved",
        "references",
        &keys,
    )?];
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &edges,
            evidence: &[],
        }),
        Err(GraphError::EdgeSourceMissing)
    );
    Ok(())
}

#[test]
fn resolved_target_must_be_a_snapshot_node() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [observed_edge(
        endpoint("r1")?,
        endpoint("missing")?,
        "references",
        &keys,
    )?];
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &edges,
            evidence: &[],
        }),
        Err(GraphError::ResolvedTargetMissing)
    );
    Ok(())
}

#[test]
fn node_capacity_accepts_limit_and_rejects_one_above() -> Result<(), Box<dyn std::error::Error>> {
    for count in [MAX_GRAPH_NODES - 1, MAX_GRAPH_NODES] {
        let nodes = nodes(count)?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &[],
        })?;
        assert_eq!(graph.nodes().len(), count);
    }

    let oversized = nodes(MAX_GRAPH_NODES + 1)?;
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &oversized,
            edges: &[],
            evidence: &[],
        }),
        Err(GraphError::NodeLimitExceeded {
            actual: MAX_GRAPH_NODES + 1,
            limit: MAX_GRAPH_NODES,
        })
    );
    Ok(())
}

#[test]
fn edge_capacity_accepts_limit_and_rejects_one_above() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-1")?, key("r-2")?];
    for count in [MAX_GRAPH_EDGES - 1, MAX_GRAPH_EDGES] {
        let edges = repeated_edges(count)?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &edges,
            evidence: &[],
        })?;
        assert_eq!(graph.edges().len(), count);
    }

    let oversized = repeated_edges(MAX_GRAPH_EDGES + 1)?;
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &oversized,
            evidence: &[],
        }),
        Err(GraphError::EdgeLimitExceeded {
            actual: MAX_GRAPH_EDGES + 1,
            limit: MAX_GRAPH_EDGES,
        })
    );
    Ok(())
}

#[test]
fn empty_snapshot_keeps_complete_failed_and_unobserved_states_distinct()
-> Result<(), Box<dyn std::error::Error>> {
    let snapshots = [
        SnapshotCoverage::Complete,
        SnapshotCoverage::Failed,
        SnapshotCoverage::Unobserved,
    ];
    let graphs = snapshots.map(|coverage| {
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage,
            nodes: &[],
            edges: &[],
            evidence: &[],
        })
    });
    let canonical: Vec<_> = graphs.into_iter().collect::<Result<_, _>>()?;
    assert_eq!(
        canonical
            .iter()
            .map(CanonicalGraph::coverage)
            .collect::<Vec<_>>(),
        snapshots
    );
    assert!(canonical.iter().all(|graph| graph.nodes().is_empty()));
    assert_eq!(canonical[0].coverage(), SnapshotCoverage::Complete);
    assert_ne!(canonical[0].coverage(), canonical[1].coverage());
    assert_ne!(canonical[0].coverage(), canonical[2].coverage());
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(1_719_000_001),
        cases: 1_000,
        ..ProptestConfig::default()
    })]
    #[test]
    fn canonical_graph_is_independent_of_input_order(reverse in any::<bool>()) {
        let nodes = [key("r1").map_err(|error| TestCaseError::fail(error.to_string()))?, key("r2").map_err(|error| TestCaseError::fail(error.to_string()))?];
        let keys_a = ["e7"];
        let keys_b = ["e8"];
        let edges = [
            observed_edge(endpoint("r1").map_err(|error| TestCaseError::fail(error.to_string()))?, endpoint("r2").map_err(|error| TestCaseError::fail(error.to_string()))?, "attaches", &keys_a).map_err(|error| TestCaseError::fail(error.to_string()))?,
            unresolved_edge(endpoint("r2").map_err(|error| TestCaseError::fail(error.to_string()))?, "missing", "references", &keys_b).map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        let evidence = [finding().map_err(|error| TestCaseError::fail(error.to_string()))?];
        let (ordered_nodes, ordered_edges) = if reverse {
            (
                [nodes[1].clone(), nodes[0].clone()],
                [edges[1].clone(), edges[0].clone()],
            )
        } else {
            (nodes.clone(), edges.clone())
        };
        let normal = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &evidence))
            .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
        let permuted = CanonicalGraph::from_snapshot(&graph_input(
            &ordered_nodes,
            &ordered_edges,
            &evidence,
        ))
        .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
        prop_assert_eq!(normal, permuted);
    }
}

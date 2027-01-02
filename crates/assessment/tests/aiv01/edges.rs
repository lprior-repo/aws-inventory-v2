use inventory_assessment::snapshot::s05::{ReferenceRelation, ReferenceSection};

use super::*;

#[path = "edges/resolved_target.rs"]
mod resolved_target;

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
    let encoded = ReferenceSection::new(edges.into())?.encode_to_vec()?;
    let decoded = ReferenceSection::decode(&encoded)?;
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: decoded.entries(),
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
    let encoded = ReferenceSection::new(edges.into())?.encode_to_vec()?;
    let decoded = ReferenceSection::decode(&encoded)?;
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: decoded.entries(),
            evidence: &[],
        }),
        Err(GraphError::ResolvedTargetMissing)
    );
    Ok(())
}

#[test]
fn global_node_relationship_keeps_typed_source_target_and_edge_facts()
-> Result<(), Box<dyn std::error::Error>> {
    let source = Endpoint::new("111111111111", "us-west-2", "aws::ec2::instance", "source")?;
    let target = Endpoint::new("222222222222", "us-east-1", "aws::ec2::volume", "target")?;
    let nodes = [source.resource_key()?, target.resource_key()?];
    let target_reference = reference_with(
        "222222222222",
        "us-east-1",
        "aws::ec2::volume",
        RelationTargetMode::CanonicalId,
        &[],
        "target",
        &["aws::ec2::volume"],
    )?;
    let evidence_keys = ["cross-account-attachment"];
    let edge = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attaches", EdgeSource::ReviewedRule),
        target_reference,
        target,
        &evidence_keys,
    )?;
    let edges = [edge];
    let facts = [finding_for(b"cross-account-attachment", 17)?];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &facts))?;

    assert_eq!(graph.nodes().len(), 2);
    assert_eq!(graph.edges().len(), 1);
    assert_eq!(graph.edges()[0].from(), source);
    assert_eq!(graph.edges()[0].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(graph.edges()[0].target().account(), "222222222222");
    assert_eq!(graph.edges()[0].target().region(), "us-east-1");
    assert_eq!(graph.edges()[0].target().kind(), "aws::ec2::volume");
    assert_eq!(graph.edges()[0].target().value(), "target");
    assert_eq!(graph.edges()[0].evidence_keys(), &evidence_keys);
    assert_eq!(
        graph.edges()[0].claimed_resolution(),
        &Resolution::Resolved(target)
    );
    assert_eq!(graph.evidence().len(), 1);
    assert_eq!(graph.evidence()[0].stable_id(), facts[0].stable_id());
    assert_eq!(graph.evidence()[0].period(), 17);
    Ok(())
}

#[test]
fn ambiguous_resolution_is_retained_without_snapshot_target_membership()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let evidence_keys = ["e-ambiguous"];
    let candidates = [endpoint("candidate-a")?, endpoint("candidate-b")?];
    let target = reference_with(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::SelectedFields,
        &[2, 4],
        "device-7",
        &["aws::ec2::instance", "aws::ec2::volume"],
    )?;
    let edge = ReferenceOutcome::ambiguous(
        endpoint("r1")?,
        &ReferenceRelation::new("references", EdgeSource::InferredExact),
        target.clone(),
        &candidates,
        &evidence_keys,
    )?;
    let edges = [edge];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    let retained = graph.edges()[0];
    assert_eq!(retained.provenance(), EdgeSource::InferredExact);
    assert_eq!(retained.target(), &target);
    assert_eq!(retained.evidence_keys(), &evidence_keys);
    assert_eq!(
        retained.claimed_resolution(),
        &Resolution::Ambiguous(candidates.into())
    );
    Ok(())
}

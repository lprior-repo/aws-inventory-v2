use super::*;
use inventory_assessment::snapshot::s05::ReferenceScope;

#[test]
fn global_presentation_keeps_cross_region_identities_typed_edge_and_duplicates()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = cross_region_nodes()?;
    let first = verified_cross_region_edge()?;
    let second = verified_cross_region_edge()?;
    let edges = [first, second];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&input)?;
    let presentation = project_global(&graph);
    assert_eq!(presentation.coverage(), SnapshotCoverage::Complete);
    assert_cross_region_projection(
        &presentation,
        &[
            ("attaches", "cross-region-fixture"),
            ("attaches", "cross-region-fixture"),
        ],
    )
}

#[test]
fn single_region_is_exact_and_does_not_create_other_regions()
-> Result<(), Box<dyn std::error::Error>> {
    let node = key("333333333333", "us-east-1", "aws::s3::bucket", "bucket")?;
    let nodes = [
        node,
        key(
            "333333333333",
            "us-east-1",
            "aws::s3::bucket",
            "second-bucket",
        )?,
    ];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&input)?;
    let presentation = project_global(&graph);
    assert_eq!(presentation.coverage(), SnapshotCoverage::Complete);
    let identities = presentation
        .nodes()
        .map(|item_node| {
            (
                item_node.resource().account.as_str(),
                item_node.region().as_str(),
                item_node.resource().kind.as_str(),
                item_node.resource().id.as_str(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        identities,
        [
            ("333333333333", "us-east-1", "aws::s3::bucket", "bucket"),
            (
                "333333333333",
                "us-east-1",
                "aws::s3::bucket",
                "second-bucket"
            ),
        ]
    );
    assert_eq!(presentation.edges().count(), 0);
    Ok(())
}

#[test]
fn same_region_relationship_preserves_identity_and_topology()
-> Result<(), Box<dyn std::error::Error>> {
    let edge = verified_same_region_edge()?;
    let nodes = [
        edge.from().resource_key()?,
        match edge.claimed_resolution() {
            Resolution::Resolved(endpoint) => endpoint.resource_key()?,
            Resolution::Ambiguous(_) | Resolution::Unresolved => {
                return Err("same-region evidence lost its resolved target".into());
            }
        },
    ];
    let edges = [edge];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&input)?;
    let presentation = project_global(&graph);
    assert_eq!(presentation.nodes().count(), 2);
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let to = endpoint("123456789012", "us-west-2", "aws::ec2::volume", "target")?;
    let [next_edge] = presentation
        .edges()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "same-region relationship was dropped")?;
    assert_eq!(next_edge.topology(), EdgeTopology::SameRegion);
    assert_eq!(
        next_edge.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    );
    assert_eq!(next_edge.relationship().from(), from);
    assert_eq!(
        next_edge.relationship().claimed_resolution(),
        &Resolution::Resolved(to)
    );
    assert!(next_edge.relationship().edge().is_some());
    Ok(())
}

#[test]
fn unresolved_cross_region_relationship_stays_unverified_in_global_presentation()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key(
        "123456789012",
        "us-west-2",
        "aws::ec2::instance",
        "source",
    )?];
    let edges = [unknown_edge()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    let presentation = project_global(&graph);
    assert_eq!(presentation.coverage(), SnapshotCoverage::Partial);
    assert_eq!(presentation.nodes().count(), 1);
    let [edge] = presentation
        .edges()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "unresolved relationship was dropped")?;
    assert_eq!(edge.topology(), EdgeTopology::Unresolved);
    let relationship = edge.relationship();
    assert_eq!(relationship.from().account(), "123456789012");
    assert_eq!(relationship.from().region(), "us-west-2");
    assert_eq!(relationship.from().kind(), "aws::ec2::instance");
    assert_eq!(relationship.from().id(), "source");
    assert_eq!(relationship.target().account(), "222222222222");
    assert_eq!(relationship.target().region(), "eu-west-1");
    assert_eq!(relationship.target().kind(), "aws::ec2::volume");
    assert_eq!(relationship.target().value(), "missing");
    assert_eq!(
        relationship.target().mode(),
        RelationTargetMode::CanonicalId
    );
    assert!(relationship.target().path().is_empty());
    assert_eq!(relationship.relation(), "attaches");
    assert_eq!(relationship.provenance(), EdgeSource::Model);
    assert_eq!(relationship.evidence_keys(), &["unknown-target-fixture"]);
    assert!(matches!(
        relationship.claimed_resolution(),
        Resolution::Unresolved
    ));
    assert_eq!(
        edge.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::Unresolved
    );
    assert!(relationship.edge().is_none());
    Ok(())
}

#[test]
fn bare_resolved_claim_is_preserved_without_successful_topology()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = cross_region_nodes()?;
    let edges = [cross_region_edge()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    let [edge] = project_global(&graph)
        .edges()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "bare resolved claim was dropped")?;
    assert_eq!(edge.topology(), EdgeTopology::UnverifiedClaim);
    assert_eq!(
        edge.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::UnverifiedClaim
    );
    assert_eq!(edge.relationship().target().account(), "210987654321");
    assert_eq!(edge.relationship().target().region(), "us-east-1");
    assert_eq!(edge.relationship().target().kind(), "aws::ec2::volume");
    assert_eq!(edge.relationship().target().value(), "target");
    assert!(edge.relationship().edge().is_none());
    Ok(())
}

#[test]
fn partial_verified_missing_target_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key(
        "123456789012",
        "us-west-2",
        "aws::ec2::instance",
        "source",
    )?];
    let edges = [verified_cross_region_edge()?];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    assert_eq!(
        CanonicalGraph::from_snapshot(&input),
        Err(GraphError::ResolvedTargetMissing)
    );
    Ok(())
}

#[test]
fn partial_missing_unverified_target_remains_claim_only_without_fabricated_node()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key(
        "123456789012",
        "us-west-2",
        "aws::ec2::instance",
        "source",
    )?];
    let edges = [missing_resolved_claim_edge()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    let view = project_global(&graph);
    assert_eq!(view.coverage(), SnapshotCoverage::Partial);
    let [node] = view
        .nodes()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "partial graph fabricated a missing target resource")?;
    assert_eq!(
        (
            node.resource().account.as_str(),
            node.region().as_str(),
            node.resource().kind.as_str(),
            node.resource().id.as_str(),
        ),
        ("123456789012", "us-west-2", "aws::ec2::instance", "source")
    );
    let [edge] = view
        .edges()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "partial unresolved claim was dropped")?;
    assert_eq!(edge.topology(), EdgeTopology::UnverifiedClaim);
    assert_eq!(
        edge.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::UnverifiedClaim
    );
    assert_eq!(edge.relationship().from().id(), "source");
    assert_eq!(edge.relationship().target().account(), "222222222222");
    assert_eq!(edge.relationship().target().region(), "eu-west-1");
    assert_eq!(edge.relationship().target().kind(), "aws::ec2::volume");
    assert_eq!(edge.relationship().target().value(), "missing");
    assert_eq!(edge.relationship().relation(), "attaches");
    assert_eq!(edge.relationship().provenance(), EdgeSource::Model);
    assert_eq!(
        edge.relationship().evidence_keys(),
        &["unknown-target-fixture"]
    );
    assert!(edge.relationship().edge().is_none());
    Ok(())
}

#[test]
fn ambiguous_relationship_keeps_candidates_and_is_not_success()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key(
        "123456789012",
        "us-west-2",
        "aws::ec2::instance",
        "source",
    )?];
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let target = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::volume"),
        RelationTargetMode::CanonicalId,
        &[],
        "candidate",
        &["aws::ec2::volume", "aws::s3::bucket"],
    )?;
    let candidates = [
        endpoint("123456789012", "us-east-1", "aws::ec2::volume", "candidate")?,
        endpoint("123456789012", "us-east-1", "aws::s3::bucket", "candidate")?,
    ];
    let edges = [verified_ambiguous_edge(from, target, &candidates)?];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&input)?;
    let presentation = project_global(&graph);
    let [node] = presentation
        .nodes()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "ambiguous relationship source node was lost")?;
    assert_eq!(
        (
            node.resource().account.as_str(),
            node.region().as_str(),
            node.resource().kind.as_str(),
            node.resource().id.as_str(),
        ),
        ("123456789012", "us-west-2", "aws::ec2::instance", "source")
    );
    let [edge] = presentation
        .edges()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "ambiguous relationship was dropped")?;
    assert_eq!(edge.topology(), EdgeTopology::Ambiguous);
    let relationship = edge.relationship();
    assert_eq!(relationship.from(), from);
    assert_eq!(relationship.from().account(), "123456789012");
    assert_eq!(relationship.from().region(), "us-west-2");
    assert_eq!(relationship.from().kind(), "aws::ec2::instance");
    assert_eq!(relationship.from().id(), "source");
    assert_eq!(relationship.target().account(), "123456789012");
    assert_eq!(relationship.target().region(), "us-east-1");
    assert_eq!(relationship.target().kind(), "aws::ec2::volume");
    assert_eq!(relationship.target().value(), "candidate");
    assert_eq!(
        relationship.target().mode(),
        RelationTargetMode::CanonicalId
    );
    assert!(relationship.target().path().is_empty());
    assert_eq!(relationship.relation(), "attaches");
    assert_eq!(relationship.provenance(), EdgeSource::Model);
    assert_eq!(relationship.evidence_keys(), &["ambiguous-target-fixture"]);
    assert!(
        matches!(relationship.claimed_resolution(), Resolution::Ambiguous(found) if found.as_ref() == candidates)
    );
    assert_eq!(
        edge.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedAmbiguous
    );
    assert!(relationship.edge().is_none());
    Ok(())
}

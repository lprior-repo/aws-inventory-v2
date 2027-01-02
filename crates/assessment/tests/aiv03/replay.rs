use super::*;
use inventory_assessment::snapshot::s05::ReferenceRelation;

fn assert_replay_edge_order(view: &GlobalView<'_, '_>) -> Result<(), Box<dyn std::error::Error>> {
    let edges = view.edges().collect::<Vec<_>>();
    let [first, second] = edges.as_slice() else {
        return Err("permuted replay changed duplicate edge cardinality".into());
    };
    assert_eq!(first.relationship().relation(), "attaches");
    assert_eq!(
        first.relationship().evidence_keys(),
        &["cross-region-fixture"]
    );
    assert_eq!(second.relationship().relation(), "references");
    assert_eq!(second.relationship().evidence_keys(), &["z-replay"]);
    for (edge, (expected_relation, expected_evidence)) in edges.into_iter().zip([
        ("attaches", "cross-region-fixture"),
        ("references", "z-replay"),
    ]) {
        assert_eq!(edge.topology(), EdgeTopology::CrossRegion);
        assert_eq!(
            edge.resolution_status(),
            inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
        );
        assert_eq!(edge.relationship().from().account(), "123456789012");
        assert_eq!(edge.relationship().from().region(), "us-west-2");
        assert_eq!(edge.relationship().from().kind(), "aws::ec2::instance");
        assert_eq!(edge.relationship().from().id(), "source");
        assert_eq!(edge.relationship().target().account(), "210987654321");
        assert_eq!(edge.relationship().target().region(), "us-east-1");
        assert_eq!(edge.relationship().target().kind(), "aws::ec2::volume");
        assert_eq!(edge.relationship().target().value(), "target-value");
        assert_eq!(edge.relationship().relation(), expected_relation);
        assert_eq!(edge.relationship().evidence_keys(), &[expected_evidence]);
        assert_eq!(edge.relationship().provenance(), EdgeSource::ReviewedRule);
    }
    Ok(())
}

#[test]
fn unknown_target_after_success_is_retained_and_invalid_replace_clears_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let accepted_nodes = cross_region_nodes()?;
    let accepted_edges = [
        verified_cross_region_edge_with("attaches", "cross-region-fixture")?,
        verified_cross_region_edge_with("references", "z-replay")?,
    ];
    let accepted = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &accepted_nodes,
        edges: &accepted_edges,
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&accepted)?;
    let published = publication.get().ok_or("valid graph was not published")?;
    let mut permuted_nodes = accepted_nodes.clone();
    permuted_nodes.reverse();
    let permuted_edges = [
        verified_cross_region_edge_with("references", "z-replay")?,
        verified_cross_region_edge_with("attaches", "cross-region-fixture")?,
    ];
    let permuted = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &permuted_nodes,
        edges: &permuted_edges,
        evidence: &[],
    };
    let mut replayed = GraphPublication::default();
    replayed.replace(&permuted)?;
    let permuted_graph = replayed
        .get()
        .ok_or("permuted valid graph was not published")?;
    let permuted_view = project_global(permuted_graph);
    assert_cross_region_projection(
        &permuted_view,
        &[
            ("attaches", "cross-region-fixture"),
            ("references", "z-replay"),
        ],
    )?;
    assert_replay_edge_order(&permuted_view)?;
    let first = project_global(published);
    assert_cross_region_projection(
        &first,
        &[
            ("attaches", "cross-region-fixture"),
            ("references", "z-replay"),
        ],
    )?;
    assert_replay_edge_order(&first)?;

    let unknown_nodes = [accepted_nodes[0].clone()];
    let unknown_edges = [unknown_edge()?];
    let unknown = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &unknown_nodes,
        edges: &unknown_edges,
        evidence: &[],
    };
    publication.replace(&unknown)?;
    let unresolved = publication.get().ok_or("partial graph was not published")?;
    let current = project_global(unresolved);
    assert_eq!(current.coverage(), SnapshotCoverage::Partial);
    assert_eq!(current.nodes().count(), 1);
    let [edge] = current
        .edges()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "unknown target edge was lost")?;
    assert_eq!(edge.topology(), EdgeTopology::Unresolved);
    assert_eq!(edge.relationship().from().account(), "123456789012");
    assert_eq!(edge.relationship().from().region(), "us-west-2");
    assert_eq!(edge.relationship().from().kind(), "aws::ec2::instance");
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
    assert_eq!(edge_topology(edge.relationship()), EdgeTopology::Unresolved);

    let invalid_edge = ReferenceOutcome::resolved(
        endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?,
        &ReferenceRelation::new("attaches", EdgeSource::ReviewedRule),
        reference("222222222222", "eu-west-1", "aws::ec2::volume", "absent")?,
        endpoint("222222222222", "eu-west-1", "aws::ec2::volume", "absent")?,
        &["invalid-resolved-target"],
    )?;
    let rejected = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &unknown_nodes,
        edges: &[invalid_edge],
        evidence: &[],
    };
    assert_eq!(
        publication.replace(&rejected),
        Err(GraphError::ResolvedTargetMissing)
    );
    assert!(publication.get().is_none());

    publication.replace(&accepted)?;
    let recovered = publication.get().ok_or("valid replay was not published")?;
    let after_recovery = project_global(recovered);
    assert_cross_region_projection(
        &after_recovery,
        &[
            ("attaches", "cross-region-fixture"),
            ("references", "z-replay"),
        ],
    )?;
    assert_replay_edge_order(&after_recovery)?;
    Ok(())
}

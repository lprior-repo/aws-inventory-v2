use super::*;

#[test]
fn unresolved_replacement_clears_prior_typed_attachment_without_stale_output()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-replay",
    )?;
    let to = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Volume",
        "vol-replay",
    )?;
    let accepted_nodes = [
        key(from.account(), from.region(), from.kind(), from.id())?,
        key(to.account(), to.region(), to.kind(), to.id())?,
    ];
    let accepted_edges = [verified_outcome(
        from,
        "attached-to",
        to,
        &["accepted-proof", "accepted-snapshot"],
    )?];
    let accepted = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &accepted_nodes,
        edges: &accepted_edges,
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&accepted)?;
    let catalog = runtime_catalog()?;
    let prior = ComputeGraph::from_graph(
        publication.get().ok_or("accepted snapshot missing")?,
        &catalog,
    )?;
    let prior_view = prior.presentation()?;
    let [prior_link] = prior_view.links() else {
        return Err("accepted attachment missing".into());
    };
    assert!(prior_link.typed_edge().is_some());

    let missing = target_reference(to.account(), to.region(), to.kind(), "vol-missing")?;
    let unresolved = [unresolved_outcome(
        from,
        "attached-to",
        missing,
        &["current-unresolved"],
    )?];
    let current_nodes = [accepted_nodes[0].clone()];
    let replacement = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &current_nodes,
        edges: &unresolved,
        evidence: &[],
    };
    publication.replace(&replacement)?;
    let current =
        ComputeGraph::from_graph(publication.get().ok_or("replacement missing")?, &catalog)?;
    let current_view = current.presentation()?;
    let [current_link] = current_view.links() else {
        return Err("current unknown link missing".into());
    };

    assert_eq!(current_view.coverage(), SnapshotCoverage::Partial);
    assert_eq!(current_view.resources(), &[&current_nodes[0]]);
    assert_eq!(
        current_link.resolution(),
        &ComputeLinkResolution::Unresolved
    );
    assert_eq!(current_link.target().value(), "vol-missing");
    assert_eq!(current_link.evidence_keys(), &["current-unresolved"]);
    assert!(current_link.typed_edge().is_none());
    assert_eq!(current_view.links().len(), 1);
    Ok(())
}

#[test]
fn rejected_replacement_and_recovery_do_not_reuse_stale_projection()
-> Result<(), Box<dyn std::error::Error>> {
    let catalog = runtime_catalog()?;
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-recover",
    )?;
    let to = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "vol-recover",
    )?;
    let nodes = [
        key(from.account(), from.region(), from.kind(), from.id())?,
        key(to.account(), to.region(), to.kind(), to.id())?,
    ];
    let edges = [verified_outcome(
        from,
        "attached-to",
        to,
        &["recovery-proof", "snapshot-proof"],
    )?];
    let valid = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&valid)?;
    let absent = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-absent",
    )?;
    let invalid_edges = [unresolved_outcome(
        absent,
        "attached-to",
        target_reference(to.account(), to.region(), to.kind(), "vol-other")?,
        &["invalid-source"],
    )?];
    let invalid = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &invalid_edges,
        evidence: &[],
    };
    assert_eq!(
        publication.replace(&invalid),
        Err(GraphError::EdgeSourceMissing)
    );
    assert!(publication.get().is_none());

    publication.replace(&valid)?;
    let recovered = ComputeGraph::from_graph(
        publication.get().ok_or("recovered graph missing")?,
        &catalog,
    )?;
    let presented = recovered.presentation()?;
    let [link] = presented.links() else {
        return Err("recovered link missing".into());
    };
    assert_eq!(link.typed_edge().map(|edge| edge.to()), Some(to));
    assert_eq!(link.evidence_keys(), &["recovery-proof", "snapshot-proof"]);
    Ok(())
}

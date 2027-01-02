use super::*;
use inventory_assessment::snapshot::s05::ReferenceRelation;

#[test]
fn resolved_target_membership_requires_full_identity_and_duplicate_nodes_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let source = Endpoint::new("111111111111", "us-west-2", "aws::ec2::instance", "source")?;
    let target = Endpoint::new("222222222222", "us-east-1", "aws::ec2::volume", "target")?;
    let wrong_account = Endpoint::new("123456789012", "us-east-1", "aws::ec2::volume", "target")?;
    let wrong_region = Endpoint::new("222222222222", "us-west-2", "aws::ec2::volume", "target")?;
    let source_key = source.resource_key()?;
    let target_key = target.resource_key()?;
    let wrong_account_key = wrong_account.resource_key()?;
    let wrong_region_key = wrong_region.resource_key()?;
    let target_reference = reference_with(
        "222222222222",
        "us-east-1",
        "aws::ec2::volume",
        RelationTargetMode::CanonicalId,
        &[],
        "target",
        &["aws::ec2::volume"],
    )?;
    let edges = [ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        target_reference,
        target,
        &["cross-account-volume"],
    )?];
    let facts = [finding_for(b"cross-account-volume", 17)?];
    let incomplete_nodes = [
        source_key.clone(),
        wrong_account_key.clone(),
        wrong_region_key.clone(),
    ];
    let incomplete_input = graph_input(&incomplete_nodes, &edges, &facts);

    assert_eq!(
        CanonicalGraph::from_snapshot(&incomplete_input),
        Err(GraphError::ResolvedTargetMissing)
    );

    let corrected_nodes = [
        source_key,
        incomplete_nodes[1].clone(),
        incomplete_nodes[2].clone(),
        target_key.clone(),
    ];
    let corrected_input = graph_input(&corrected_nodes, &edges, &facts);
    let graph = CanonicalGraph::from_snapshot(&corrected_input)?;
    assert_eq!(graph.nodes().len(), 4);
    assert!(graph.nodes().contains(&&wrong_account_key));
    assert!(graph.nodes().contains(&&wrong_region_key));
    assert!(graph.nodes().contains(&&target_key));
    assert_eq!(graph.edges().len(), 1);
    assert_eq!(
        graph.edges()[0].claimed_resolution(),
        &Resolution::Resolved(target)
    );

    let mut publication = GraphPublication::default();
    publication.replace(&corrected_input)?;
    assert!(publication.get().is_some());
    let duplicate_nodes = [target_key.clone(), target_key.clone()];
    let duplicate_input = graph_input(&duplicate_nodes, &[], &[]);
    assert_eq!(
        publication.replace(&duplicate_input),
        Err(GraphError::DuplicateNodeId(target_key))
    );
    assert!(publication.get().is_none());
    Ok(())
}

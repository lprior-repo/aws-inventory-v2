use super::*;
use inventory_assessment::snapshot::s05::ReferenceScope;

#[test]
fn published_scene_exposes_canonical_nodes_and_only_verified_route_destinations()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-b")?, key("r-a")?];
    let edges = [edge("r-a", "r-b", "links")?];
    let evidence = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let mut publication = GraphPublication::default();
    publication.replace(&evidence)?;

    let scene = prepare_published_scene(&publication)?
        .ok_or("accepted graph publication produced no scene")?;
    let directly_prepared = prepare_scene(
        publication
            .get()
            .ok_or("accepted graph was not published")?,
    )?;
    let scene_nodes = scene
        .nodes()
        .map(|node| (node.identity().id.as_str(), node.x(), node.y()))
        .collect::<Vec<_>>();
    assert_eq!(scene_nodes, [("r-a", 0, 0), ("r-b", 1, 0)]);
    assert_eq!(
        directly_prepared
            .nodes()
            .map(|node| (node.identity().id.as_str(), node.x(), node.y()))
            .collect::<Vec<_>>(),
        scene_nodes
    );
    let route = scene
        .routes()
        .next()
        .ok_or("published edge produced no scene route")?;
    let expected_source = endpoint("r-a")?.resource_key()?;
    assert_eq!(route.edge().from(), endpoint("r-a")?);
    assert_eq!(
        route.source().map(|position| position.node().id.as_str()),
        Some("r-a")
    );
    assert_eq!(
        route.source().map(|position| position.node()),
        Some(&expected_source)
    );
    assert_eq!(route.destination(), None);
    assert_eq!(
        route.resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::UnverifiedClaim
    );

    let rejected = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Unobserved);
    assert!(publication.replace(&rejected).is_err());
    assert!(prepare_published_scene(&publication)?.is_none());
    Ok(())
}

#[test]
fn verified_scene_route_joins_both_canonical_endpoints() -> Result<(), Box<dyn std::error::Error>> {
    use edge_verification_fixtures::{KIND, REGION, resolved_outcome_for};
    use inventory_assessment::snapshot::s05::ReferenceOutcome;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    let key = |id: &str| -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
        Ok(ResourceKey {
            account: AccountId::parse(edge_verification_fixtures::ACCOUNT)?,
            region: Region::parse(REGION)?,
            kind: Kind::parse(KIND)?,
            id: ResourceId::parse(id)?,
        })
    };
    let from = edge_verification_fixtures::endpoint("r-a")?;
    let to = edge_verification_fixtures::endpoint("r-b")?;
    let target = edge_verification_fixtures::reference()?;
    let outcome = resolved_outcome_for(
        from,
        "attached-to",
        EdgeSource::ReviewedRule,
        target,
        to,
        &["evidence-a", "evidence-b"],
    )?;
    let nodes = [key("r-a")?, key("r-b")?];
    let edges: [ReferenceOutcome<'_>; 1] = [outcome];
    let evidence = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let graph = inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&evidence)?;
    let scene = prepare_scene(&graph)?;
    let route = scene
        .routes()
        .next()
        .ok_or("verified edge produced no scene route")?;

    assert_eq!(
        route.resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    );
    assert_eq!(route.edge().from(), from);
    let expected_source = from.resource_key()?;
    assert_eq!(
        route.source().map(|position| position.node()),
        Some(&expected_source)
    );
    let expected_destination = to.resource_key()?;
    assert_eq!(
        route
            .destination()
            .map(|position| position.node().id.as_str()),
        Some("r-b")
    );
    assert_eq!(
        route.destination().map(|position| position.node()),
        Some(&expected_destination)
    );
    Ok(())
}

#[test]
fn empty_complete_snapshot_has_a_valid_empty_layout() -> Result<(), Box<dyn std::error::Error>> {
    let evidence = snapshot_evidence(&[], &[], SnapshotCoverage::Complete);
    let mut publication = GraphPublication::default();
    publication.replace(&evidence)?;
    let result =
        layout_published(&publication)?.ok_or("published empty graph produced no layout")?;

    assert!(result.positions().is_empty());
    assert_eq!(positions_bytes(&result)?, Vec::<u8>::new());
    Ok(())
}

#[test]
fn public_graph_and_layout_outputs_are_canonical_across_permutations_and_clear_on_rejection()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-c")?, key("r-a")?, key("r-b")?];
    let permuted_nodes = [nodes[1].clone(), nodes[2].clone(), nodes[0].clone()];
    let edges = [edge("r-a", "r-b", "links")?, edge("r-b", "r-c", "links")?];
    let permuted_edges = [edges[1].clone(), edges[0].clone()];
    let evidence = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let permuted_evidence =
        snapshot_evidence(&permuted_nodes, &permuted_edges, SnapshotCoverage::Complete);
    let mut publication = GraphPublication::default();
    let mut permuted_publication = GraphPublication::default();
    publication.replace(&evidence)?;
    permuted_publication.replace(&permuted_evidence)?;
    let published_layout =
        layout_published(&publication)?.ok_or("accepted graph publication produced no layout")?;
    let permuted_published_layout = layout_published(&permuted_publication)?
        .ok_or("permuted graph publication produced no layout")?;

    assert_eq!(
        positions_bytes(&published_layout)?,
        positions_bytes(&permuted_published_layout)?
    );
    assert_eq!(
        published_layout
            .positions()
            .iter()
            .map(|position| (position.node().id.as_str(), position.x(), position.y(),))
            .collect::<Vec<_>>(),
        [("r-a", 0, 0), ("r-b", 1, 0), ("r-c", 2, 0)]
    );

    assert!(publication.get().is_some());
    assert!(permuted_publication.get().is_some());
    assert_eq!(publication.get(), permuted_publication.get());
    let published = publication
        .get()
        .ok_or("accepted graph was not published")?;
    assert_eq!(published.coverage(), SnapshotCoverage::Complete);
    assert_eq!(
        published
            .nodes()
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["r-a", "r-b", "r-c"]
    );
    assert_eq!(published.edges().len(), 2);
    let first_edge = published
        .edges()
        .first()
        .ok_or("first graph edge is missing")?;
    assert_eq!(first_edge.relation(), "links");
    assert_eq!(first_edge.provenance(), EdgeSource::ReviewedRule);
    assert!(first_edge.edge().is_none());
    assert!(matches!(
        first_edge.claimed_resolution(),
        inventory_assessment::snapshot::s05::Resolution::Resolved(_)
    ));
    assert_eq!(first_edge.from(), endpoint("r-a")?);
    assert_eq!(
        first_edge.target(),
        &Reference::new(
            &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
            RelationTargetMode::CanonicalId,
            &[],
            "r-b",
            CANDIDATE_KINDS,
        )?
    );
    let second_edge = published
        .edges()
        .get(1)
        .ok_or("second graph edge is missing")?;
    assert_eq!(second_edge.from(), endpoint("r-b")?);
    assert_eq!(
        second_edge.target(),
        &Reference::new(
            &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
            RelationTargetMode::CanonicalId,
            &[],
            "r-c",
            CANDIDATE_KINDS,
        )?
    );

    assert_eq!(
        positions_bytes(
            &layout_published(&publication)?
                .ok_or("published layout disappeared before rejection")?
        )?,
        positions_bytes(&published_layout)?
    );
    let rejected_evidence = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Unobserved);
    assert_eq!(
        publication.replace(&rejected_evidence),
        Err(GraphError::CoverageUnavailable(
            SnapshotCoverage::Unobserved
        ))
    );
    assert_eq!(publication.get(), None);
    assert_eq!(layout_published(&publication)?, None);
    Ok(())
}

#[test]
fn partial_graph_publication_preserves_canonical_graph_while_layout_rejects_partial_coverage()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-c")?, key("r-a")?, key("r-b")?];
    let edges = [edge("r-a", "r-b", "links")?, edge("r-b", "r-c", "links")?];
    let evidence = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Partial);
    let mut publication = GraphPublication::default();

    publication.replace(&evidence)?;
    assert_eq!(
        layout_published(&publication),
        Err(LayoutError::CoverageUnavailable(SnapshotCoverage::Partial))
    );
    let graph = publication.get().ok_or("partial graph was not published")?;
    assert_eq!(graph.coverage(), SnapshotCoverage::Partial);
    assert_eq!(
        graph
            .nodes()
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["r-a", "r-b", "r-c"]
    );
    assert_eq!(graph.edges().len(), 2);
    assert_eq!(
        layout(&evidence),
        Err(LayoutError::CoverageUnavailable(SnapshotCoverage::Partial))
    );
    Ok(())
}

#[test]
fn positions_follow_canonical_resource_identity_order() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-c")?, key("r-a")?, key("r-b")?];
    let evidence = snapshot_evidence(&nodes, &[], SnapshotCoverage::Complete);
    let result = layout(&evidence)?;
    let ids: Vec<_> = result
        .positions()
        .iter()
        .map(|position| position.node().id.as_str())
        .collect();

    assert_eq!(ids, ["r-a", "r-b", "r-c"]);
    assert_eq!(
        result.positions().first().map(|position| position.x()),
        Some(0)
    );
    assert_eq!(
        result.positions().first().map(|position| position.y()),
        Some(0)
    );
    let coordinates: std::collections::BTreeSet<_> = result
        .positions()
        .iter()
        .map(|position| (position.x(), position.y()))
        .collect();
    assert_eq!(coordinates.len(), result.positions().len());
    Ok(())
}

#[test]
fn partial_empty_snapshot_is_not_projected_as_a_complete_empty_layout() {
    let evidence = snapshot_evidence(&[], &[], SnapshotCoverage::Partial);

    assert_eq!(
        layout(&evidence),
        Err(LayoutError::CoverageUnavailable(SnapshotCoverage::Partial))
    );
}

#[test]
fn resolved_edge_target_outside_snapshot_is_rejected_by_layout()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-0")?];
    let edges = [edge("r-0", "r-1", "connects")?];
    let evidence = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);

    assert_eq!(layout(&evidence), Err(LayoutError::GraphRejected));
    Ok(())
}

#[test]
fn positions_wrap_to_a_new_row_after_64_columns() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = nodes(65)?;
    let reversed_nodes: Vec<_> = nodes.iter().rev().cloned().collect();
    let evidence = snapshot_evidence(&reversed_nodes, &[], SnapshotCoverage::Complete);
    let result = layout(&evidence)?;

    assert_eq!(result.positions().len(), 65);
    let last_first_row = result
        .positions()
        .get(63)
        .ok_or("missing last first-row position")?;
    assert_eq!(last_first_row.x(), 63);
    assert_eq!(last_first_row.y(), 0);
    let first_second_row = result
        .positions()
        .get(64)
        .ok_or("missing first second-row position")?;
    assert_eq!(first_second_row.x(), 0);
    assert_eq!(first_second_row.y(), 1);
    assert_eq!(first_second_row.node().id.as_str(), "r-9");
    Ok(())
}

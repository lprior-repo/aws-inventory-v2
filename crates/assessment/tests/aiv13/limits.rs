use super::*;
use inventory_assessment::maps::layout::{MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};

#[test]
fn node_limit_accepts_exact_boundary_and_reports_one_over() -> Result<(), Box<dyn std::error::Error>>
{
    let accepted_nodes = nodes(MAX_LAYOUT_NODES)?;
    let accepted_evidence = snapshot_evidence(&accepted_nodes, &[], SnapshotCoverage::Complete);
    let accepted = layout(&accepted_evidence)?;
    let mut publication = GraphPublication::default();
    publication.replace(&accepted_evidence)?;
    let published = prepare_published_scene(&publication)?
        .ok_or("accepted exact-cap node graph produced no scene")?;
    let published_nodes = published
        .nodes()
        .map(|node| node.identity().id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(published_nodes.len(), MAX_LAYOUT_NODES);
    let mut expected_published_ids: Vec<_> =
        accepted_nodes.iter().map(|node| node.id.as_str()).collect();
    expected_published_ids.sort_unstable();
    assert_eq!(published_nodes, expected_published_ids);
    assert!(published.routes().next().is_none());
    assert_eq!(accepted.positions().len(), MAX_LAYOUT_NODES);
    let mut expected_ids: Vec<_> = accepted_nodes.iter().map(|node| node.id.as_str()).collect();
    expected_ids.sort_unstable();
    assert_eq!(
        accepted
            .positions()
            .iter()
            .map(|position| position.node().id.as_str())
            .collect::<Vec<_>>(),
        expected_ids
    );
    let coordinates: std::collections::BTreeSet<_> = accepted
        .positions()
        .iter()
        .map(|position| (position.x(), position.y()))
        .collect();
    assert_eq!(coordinates.len(), MAX_LAYOUT_NODES);

    let oversized_nodes = nodes(MAX_LAYOUT_NODES + 1)?;
    let oversized_evidence = snapshot_evidence(&oversized_nodes, &[], SnapshotCoverage::Complete);
    assert_eq!(
        layout(&oversized_evidence),
        Err(LayoutError::NodeLimitExceeded {
            actual: MAX_LAYOUT_NODES + 1,
            limit: MAX_LAYOUT_NODES,
        })
    );
    assert!(publication.replace(&oversized_evidence).is_err());
    assert!(prepare_published_scene(&publication)?.is_none());
    publication.replace(&accepted_evidence)?;
    assert_eq!(
        prepare_published_scene(&publication)?
            .ok_or("valid node graph did not republish")?
            .nodes()
            .count(),
        MAX_LAYOUT_NODES
    );
    Ok(())
}

#[test]
fn edge_limit_accepts_exact_boundary_and_reports_one_over() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("r-0")?, key("r-1")?];
    let accepted_edges = repeated_edges(MAX_LAYOUT_EDGES)?;
    let accepted_evidence = snapshot_evidence(&nodes, &accepted_edges, SnapshotCoverage::Complete);
    let accepted = layout(&accepted_evidence)?;
    let mut publication = GraphPublication::default();
    publication.replace(&accepted_evidence)?;
    let published = prepare_published_scene(&publication)?
        .ok_or("accepted exact-cap edge graph produced no scene")?;
    assert_eq!(published.nodes().count(), 2);
    let published_routes = published.routes().collect::<Vec<_>>();
    assert_eq!(published_routes.len(), MAX_LAYOUT_EDGES);
    assert!(
        published_routes
            .iter()
            .all(|route| route.source().is_some())
    );
    assert!(
        published_routes
            .iter()
            .all(|route| route.destination().is_none())
    );
    assert_eq!(
        published_routes
            .iter()
            .map(|route| route.edge())
            .collect::<Vec<_>>(),
        accepted_edges.iter().collect::<Vec<_>>()
    );
    assert_eq!(accepted.positions().len(), 2);
    assert_eq!(
        accepted
            .positions()
            .iter()
            .map(|position| position.node().id.as_str())
            .collect::<Vec<_>>(),
        ["r-0", "r-1"]
    );

    let oversized_edges = repeated_edges(MAX_LAYOUT_EDGES + 1)?;
    let oversized_evidence =
        snapshot_evidence(&nodes, &oversized_edges, SnapshotCoverage::Complete);
    assert_eq!(
        layout(&oversized_evidence),
        Err(LayoutError::EdgeLimitExceeded {
            actual: MAX_LAYOUT_EDGES + 1,
            limit: MAX_LAYOUT_EDGES,
        })
    );
    assert!(publication.replace(&oversized_evidence).is_err());
    assert!(prepare_published_scene(&publication)?.is_none());
    publication.replace(&accepted_evidence)?;
    let recovered_scene =
        prepare_published_scene(&publication)?.ok_or("valid edge graph did not republish")?;
    assert_eq!(recovered_scene.nodes().count(), 2);
    assert_eq!(recovered_scene.routes().count(), MAX_LAYOUT_EDGES);
    assert!(
        recovered_scene
            .routes()
            .all(|route| route.source().is_some() && route.destination().is_none())
    );
    assert_eq!(
        positions_bytes(&layout(&accepted_evidence)?)?,
        positions_bytes(&accepted)?
    );
    Ok(())
}

#[test]
fn partial_coverage_does_not_mask_node_or_edge_overflow() -> Result<(), Box<dyn std::error::Error>>
{
    let oversized_nodes = nodes(MAX_LAYOUT_NODES + 1)?;
    let oversized_node_evidence =
        snapshot_evidence(&oversized_nodes, &[], SnapshotCoverage::Partial);
    assert_eq!(
        layout(&oversized_node_evidence),
        Err(LayoutError::NodeLimitExceeded {
            actual: MAX_LAYOUT_NODES + 1,
            limit: MAX_LAYOUT_NODES,
        })
    );

    let edge_nodes = [key("r-0")?, key("r-1")?];
    let oversized_edges = repeated_edges(MAX_LAYOUT_EDGES + 1)?;
    let oversized_edge_evidence =
        snapshot_evidence(&edge_nodes, &oversized_edges, SnapshotCoverage::Partial);
    assert_eq!(
        layout(&oversized_edge_evidence),
        Err(LayoutError::EdgeLimitExceeded {
            actual: MAX_LAYOUT_EDGES + 1,
            limit: MAX_LAYOUT_EDGES,
        })
    );
    Ok(())
}

#[test]
fn node_overflow_precedes_edge_overflow_and_unavailable_coverage()
-> Result<(), Box<dyn std::error::Error>> {
    let oversized_nodes = nodes(MAX_LAYOUT_NODES + 1)?;
    let oversized_edges = repeated_edges(MAX_LAYOUT_EDGES + 1)?;
    let evidence = snapshot_evidence(
        &oversized_nodes,
        &oversized_edges,
        SnapshotCoverage::Partial,
    );

    assert_eq!(
        layout(&evidence),
        Err(LayoutError::NodeLimitExceeded {
            actual: MAX_LAYOUT_NODES + 1,
            limit: MAX_LAYOUT_NODES,
        })
    );
    Ok(())
}

#[test]
fn published_layout_clears_on_overflow_and_recovers() -> Result<(), Box<dyn std::error::Error>> {
    let valid_nodes = [key("r-0")?, key("r-1")?];
    let valid_evidence = snapshot_evidence(&valid_nodes, &[], SnapshotCoverage::Complete);
    let expected = positions_bytes(&layout(&valid_evidence)?)?;
    let mut publication = GraphPublication::default();
    publication.replace(&valid_evidence)?;
    let initial_layout =
        layout_published(&publication)?.ok_or("accepted graph publication produced no layout")?;
    assert_eq!(positions_bytes(&initial_layout)?, expected);

    let oversized_nodes = nodes(MAX_LAYOUT_NODES + 1)?;
    let oversized_evidence = snapshot_evidence(&oversized_nodes, &[], SnapshotCoverage::Complete);
    assert_eq!(
        publication.replace(&oversized_evidence),
        Err(GraphError::NodeLimitExceeded {
            actual: MAX_LAYOUT_NODES + 1,
            limit: MAX_LAYOUT_NODES,
        })
    );
    assert_eq!(layout_published(&publication)?, None);

    publication.replace(&valid_evidence)?;
    let recovered_layout =
        layout_published(&publication)?.ok_or("recovered graph publication produced no layout")?;
    assert_eq!(positions_bytes(&recovered_layout)?, expected);

    let oversized_edges = repeated_edges(MAX_LAYOUT_EDGES + 1)?;
    let edge_overflow =
        snapshot_evidence(&valid_nodes, &oversized_edges, SnapshotCoverage::Complete);
    assert_eq!(
        publication.replace(&edge_overflow),
        Err(GraphError::EdgeLimitExceeded {
            actual: MAX_LAYOUT_EDGES + 1,
            limit: MAX_LAYOUT_EDGES,
        })
    );
    assert_eq!(layout_published(&publication)?, None);
    Ok(())
}

#[test]
fn rejected_calls_publish_no_partial_layout_and_later_valid_calls_succeed()
-> Result<(), Box<dyn std::error::Error>> {
    let valid_nodes = [key("r-0")?, key("r-1")?];
    let valid_evidence = snapshot_evidence(&valid_nodes, &[], SnapshotCoverage::Complete);
    let valid_layout = layout(&valid_evidence)?;
    let expected = positions_bytes(&valid_layout)?;
    let mut publication = GraphPublication::default();
    publication.replace(&valid_evidence)?;
    assert!(publication.get().is_some());

    let oversized_nodes = nodes(MAX_LAYOUT_NODES + 1)?;
    let oversized_evidence = snapshot_evidence(&oversized_nodes, &[], SnapshotCoverage::Complete);
    let rejected = layout(&oversized_evidence);
    assert_eq!(
        rejected,
        Err(LayoutError::NodeLimitExceeded {
            actual: MAX_LAYOUT_NODES + 1,
            limit: MAX_LAYOUT_NODES,
        })
    );
    assert_eq!(
        publication.replace(&oversized_evidence),
        Err(GraphError::NodeLimitExceeded {
            actual: MAX_LAYOUT_NODES + 1,
            limit: MAX_LAYOUT_NODES,
        })
    );
    assert_eq!(publication.get(), None);

    let oversized_edges = repeated_edges(MAX_LAYOUT_EDGES + 1)?;
    let oversized_edge_evidence =
        snapshot_evidence(&valid_nodes, &oversized_edges, SnapshotCoverage::Complete);
    publication.replace(&valid_evidence)?;
    assert!(publication.get().is_some());
    assert_eq!(
        publication.replace(&oversized_edge_evidence),
        Err(GraphError::EdgeLimitExceeded {
            actual: MAX_LAYOUT_EDGES + 1,
            limit: MAX_LAYOUT_EDGES,
        })
    );
    assert_eq!(publication.get(), None);
    assert_eq!(positions_bytes(&layout(&valid_evidence)?)?, expected);
    assert_eq!(positions_bytes(&layout(&valid_evidence)?)?, expected);

    let valid_after_rejection = layout(&valid_evidence)?;
    assert_eq!(positions_bytes(&valid_after_rejection)?, expected);
    Ok(())
}

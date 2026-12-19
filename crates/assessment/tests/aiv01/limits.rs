use super::*;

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
fn failed_and_unobserved_empty_snapshots_are_not_accepted_as_graphs()
-> Result<(), Box<dyn std::error::Error>> {
    let complete = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })?;
    assert_eq!(complete.coverage(), SnapshotCoverage::Complete);
    assert!(complete.nodes().is_empty());
    assert!(complete.edges().is_empty());
    assert!(complete.evidence().is_empty());

    let partial_nodes = [key("partial-resource")?];
    let partial = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &partial_nodes,
        edges: &[],
        evidence: &[],
    })?;
    assert_eq!(partial.coverage(), SnapshotCoverage::Partial);
    assert_eq!(partial.nodes().len(), 1);
    assert_eq!(partial.nodes()[0].id.as_str(), "partial-resource");
    assert!(partial.edges().is_empty());
    assert!(partial.evidence().is_empty());

    for coverage in [SnapshotCoverage::Failed, SnapshotCoverage::Unobserved] {
        assert_eq!(
            CanonicalGraph::from_snapshot(&SnapshotEvidence {
                coverage,
                nodes: &[],
                edges: &[],
                evidence: &[],
            }),
            Err(GraphError::CoverageUnavailable(coverage))
        );
    }
    Ok(())
}

#[test]
fn unavailable_replacements_clear_published_empty_graphs() -> Result<(), Box<dyn std::error::Error>>
{
    let complete = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&complete)?;
    assert!(publication.get().is_some_and(|graph| {
        graph.coverage() == SnapshotCoverage::Complete
            && graph.nodes().is_empty()
            && graph.edges().is_empty()
            && graph.evidence().is_empty()
    }));

    for coverage in [SnapshotCoverage::Failed, SnapshotCoverage::Unobserved] {
        publication.replace(&complete)?;
        assert!(publication.get().is_some());

        let unavailable = SnapshotEvidence {
            coverage,
            nodes: &[],
            edges: &[],
            evidence: &[],
        };
        assert_eq!(
            publication.replace(&unavailable),
            Err(GraphError::CoverageUnavailable(coverage))
        );
        assert!(publication.get().is_none());
    }
    Ok(())
}

#[test]
fn evidence_capacity_accepts_limit_and_rejects_one_above() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("r1")?];
    let evidence = (0..MAX_GRAPH_EVIDENCE)
        .map(|period| finding_at(period as u64))
        .collect::<Result<Vec<_>, _>>()?;
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &evidence,
    })?;
    assert_eq!(graph.evidence().len(), MAX_GRAPH_EVIDENCE);
    assert_eq!(graph.evidence()[0].period(), 0);
    assert_eq!(
        graph.evidence()[MAX_GRAPH_EVIDENCE - 1].period(),
        (MAX_GRAPH_EVIDENCE - 1) as u64
    );

    let oversized = (0..=MAX_GRAPH_EVIDENCE)
        .map(|period| finding_at(period as u64))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &oversized,
        }),
        Err(GraphError::EvidenceLimitExceeded {
            actual: MAX_GRAPH_EVIDENCE + 1,
            limit: MAX_GRAPH_EVIDENCE,
        })
    );
    Ok(())
}

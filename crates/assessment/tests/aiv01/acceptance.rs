use inventory_assessment::snapshot::s05::ReferenceSection;

use super::*;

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
    let encoded = ReferenceSection::new(edges.into())?.encode_to_vec()?;
    let decoded = ReferenceSection::decode(&encoded)?;
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: decoded.entries(),
        evidence: &fact,
    })?;

    assert_eq!(graph.coverage(), SnapshotCoverage::Complete);
    assert_eq!(graph.nodes().len(), 2);
    assert_eq!(graph.nodes()[0].id.as_str(), "r1");
    assert_eq!(graph.nodes()[1].id.as_str(), "r2");
    assert_eq!(graph.edges().len(), 2);
    assert_eq!(graph.edges()[0].from(), endpoint("r1")?);
    assert_eq!(graph.edges()[0].relation(), "attaches");
    assert_eq!(graph.edges()[0].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(graph.edges()[0].evidence_keys(), &keys_a);
    assert_eq!(graph.edges()[0].target(), &reference("r2")?);
    assert_eq!(
        graph.edges()[0].resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::UnverifiedClaim
    );
    assert!(graph.edges()[0].edge().is_none());
    assert_eq!(
        graph.edges()[0].claimed_resolution(),
        &Resolution::Resolved(endpoint("r2")?)
    );
    assert_eq!(graph.edges()[1].from(), endpoint("r2")?);
    assert_eq!(graph.edges()[1].relation(), "references");
    assert_eq!(graph.edges()[1].provenance(), EdgeSource::Model);
    assert_eq!(graph.edges()[1].evidence_keys(), &keys_b);
    assert_eq!(graph.edges()[1].target().account(), "123456789012");
    assert_eq!(graph.edges()[1].target().region(), "us-east-1");
    assert_eq!(graph.edges()[1].target().kind(), "aws::ec2::instance");
    assert_eq!(
        graph.edges()[1].target().mode(),
        RelationTargetMode::CanonicalId
    );
    assert!(graph.edges()[1].target().path().is_empty());
    assert_eq!(
        graph.edges()[1].target().candidate_kinds(),
        &["aws::ec2::instance"]
    );
    assert_eq!(graph.edges()[1].target().value(), "missing");
    assert!(matches!(
        graph.edges()[1].claimed_resolution(),
        Resolution::Unresolved
    ));
    assert_eq!(graph.evidence().len(), 1);
    assert_eq!(graph.evidence()[0].stable_id(), fact[0].stable_id());
    assert_eq!(
        graph.evidence()[0].observation_key(),
        fact[0].observation_key()
    );
    assert_eq!(graph.evidence()[0].period(), 0);
    assert_eq!(graph.evidence()[0].envelope(), fact[0].envelope());
    assert_eq!(
        graph.evidence()[0].envelope().coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(graph.evidence()[0].envelope().observed_at_ms(), 1);
    Ok(())
}

#[test]
fn publication_replaces_success_with_distinct_rows_and_clears_after_rejection()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?, key("r2")?];
    let resolved_keys = ["e7"];
    let unresolved_keys = ["e8"];
    let edges = [
        observed_edge(endpoint("r1")?, endpoint("r2")?, "attaches", &resolved_keys)?,
        unresolved_edge(endpoint("r2")?, "missing", "references", &unresolved_keys)?,
    ];
    let evidence = [
        finding_with(
            1,
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental { usd_micros: 25 },
        )?,
        finding_with(
            2,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )?,
    ];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &evidence,
    };
    let expected = CanonicalGraph::from_snapshot(&input)?;
    let mut publication = GraphPublication::default();

    assert!(publication.get().is_none());
    publication.replace(&input)?;
    assert_eq!(publication.get(), Some(&expected));
    let published = publication
        .get()
        .ok_or("accepted graph was not published")?;
    assert_eq!(published.coverage(), SnapshotCoverage::Partial);
    assert_eq!(published.nodes().len(), 2);
    assert_eq!(published.edges().len(), 2);
    assert_eq!(
        published.edges()[0].claimed_resolution(),
        &Resolution::Resolved(endpoint("r2")?)
    );
    assert!(matches!(
        published.edges()[1].claimed_resolution(),
        Resolution::Unresolved
    ));
    assert_eq!(published.edges()[0].evidence_keys(), &resolved_keys);
    assert_eq!(published.edges()[1].evidence_keys(), &unresolved_keys);
    assert_eq!(published.evidence().len(), 2);
    assert_eq!(published.evidence()[0].period(), 1);
    assert_eq!(
        published.evidence()[0].envelope().coverage_class(),
        CoverageClass::Partial
    );
    assert_eq!(
        published.evidence()[0].envelope().amount_basis(),
        AmountBasis::Incremental { usd_micros: 25 }
    );
    assert_eq!(published.evidence()[1].period(), 2);
    assert_eq!(
        published.evidence()[1].envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        published.evidence()[1].envelope().amount_basis(),
        AmountBasis::Absent
    );

    publication.replace(&input)?;
    assert_eq!(publication.get(), Some(&expected));

    let replacement_nodes = [key("replacement")?];
    let replacement_keys = ["replacement-edge-proof"];
    let replacement_edges = [unresolved_edge(
        endpoint("replacement")?,
        "external-target",
        "references",
        &replacement_keys,
    )?];
    let replacement_evidence = [
        finding_with_subject_and_envelope(
            b"replacement-fact-a",
            9,
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental { usd_micros: 37 },
        )?,
        finding_with_subject_and_envelope(
            b"replacement-fact-b",
            4,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )?,
    ];
    let replacement_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &replacement_nodes,
        edges: &replacement_edges,
        evidence: &replacement_evidence,
    };
    let replacement = CanonicalGraph::from_snapshot(&replacement_input)?;
    assert_ne!(replacement, expected);
    publication.replace(&replacement_input)?;
    assert_eq!(publication.get(), Some(&replacement));
    assert_eq!(publication.get().map(|graph| graph.nodes().len()), Some(1));
    assert_eq!(
        publication
            .get()
            .and_then(|graph| graph.nodes().first())
            .map(|key| key.id.as_str()),
        Some("replacement")
    );
    let replaced_graph = publication
        .get()
        .ok_or("replacement graph was not published")?;
    assert_eq!(replaced_graph.coverage(), SnapshotCoverage::Complete);
    assert_eq!(replaced_graph.edges().len(), 1);
    assert_eq!(replaced_graph.edges()[0].from(), endpoint("replacement")?);
    assert_eq!(
        replaced_graph.edges()[0].target(),
        &reference("external-target")?
    );
    assert_eq!(replaced_graph.edges()[0].evidence_keys(), &replacement_keys);
    assert!(matches!(
        replaced_graph.edges()[0].claimed_resolution(),
        Resolution::Unresolved
    ));
    assert_eq!(replaced_graph.evidence().len(), 2);
    let replacement_fact_a = replaced_graph
        .evidence()
        .iter()
        .find(|finding| finding.subject_key() == b"replacement-fact-a")
        .ok_or("replacement fact A was not retained")?;
    assert_eq!(
        replacement_fact_a.stable_id(),
        replacement_evidence[0].stable_id()
    );
    assert_eq!(replacement_fact_a.period(), 9);
    assert_eq!(
        replacement_fact_a.envelope().coverage_class(),
        CoverageClass::Partial
    );
    assert_eq!(
        replacement_fact_a.envelope().amount_basis(),
        AmountBasis::Incremental { usd_micros: 37 }
    );
    let replacement_fact_b = replaced_graph
        .evidence()
        .iter()
        .find(|finding| finding.subject_key() == b"replacement-fact-b")
        .ok_or("replacement fact B was not retained")?;
    assert_eq!(
        replacement_fact_b.stable_id(),
        replacement_evidence[1].stable_id()
    );
    assert_eq!(replacement_fact_b.period(), 4);
    assert_eq!(
        replacement_fact_b.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        replacement_fact_b.envelope().amount_basis(),
        AmountBasis::Absent
    );

    let duplicate_nodes = [key("r1")?, key("r2")?, key("r1")?];
    let conflicting_evidence = [
        finding_with_subject_and_envelope(
            b"r1",
            1,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )?,
        evidence[0],
    ];
    assert_eq!(
        conflicting_evidence[0].stable_id(),
        conflicting_evidence[1].stable_id()
    );
    assert_eq!(
        conflicting_evidence[0].observation_key(),
        conflicting_evidence[1].observation_key()
    );
    assert_ne!(
        conflicting_evidence[0].envelope(),
        conflicting_evidence[1].envelope()
    );
    let duplicate_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &duplicate_nodes,
        edges: &edges,
        evidence: &conflicting_evidence,
    };
    assert_eq!(
        publication.replace(&duplicate_input),
        Err(GraphError::DuplicateNodeId(duplicate_nodes[0].clone()))
    );
    assert!(publication.get().is_none());
    publication.replace(&input)?;
    assert_eq!(publication.get(), Some(&expected));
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

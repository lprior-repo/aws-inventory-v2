use super::*;

#[test]
fn same_stable_subject_and_rule_across_periods_remains_distinct()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let evidence = [
        finding_with(
            1,
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental { usd_micros: 25 },
        )?,
        finding_with(
            0,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )?,
    ];
    assert_eq!(evidence[0].stable_id(), evidence[1].stable_id());
    assert_ne!(evidence[0].observation_key(), evidence[1].observation_key());
    assert_ne!(evidence[0].envelope(), evidence[1].envelope());

    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &evidence,
    })?;
    assert_eq!(graph.evidence().len(), 2);
    assert_eq!(graph.evidence()[0].period(), 0);
    assert_eq!(graph.evidence()[0].envelope(), evidence[1].envelope());
    assert_eq!(graph.evidence()[1].period(), 1);
    assert_eq!(graph.evidence()[1].envelope(), evidence[0].envelope());
    Ok(())
}

#[test]
fn duplicate_observation_is_rejected_even_when_envelopes_differ()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let duplicate = [
        finding_with(
            0,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )?,
        finding_with(
            0,
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental { usd_micros: 25 },
        )?,
    ];
    assert_eq!(duplicate[0].stable_id(), duplicate[1].stable_id());
    assert_eq!(
        duplicate[0].observation_key(),
        duplicate[1].observation_key()
    );
    assert_ne!(duplicate[0].envelope(), duplicate[1].envelope());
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

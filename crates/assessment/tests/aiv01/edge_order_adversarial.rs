use super::*;
use inventory_assessment::snapshot::s05::{CodecError, ReferenceRelation, ResolutionStatus};

fn mixed_claims<'a>(
    wire: &'a [u8],
    evidence: &EndpointEvidenceSet<'_>,
    from: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    target: Reference<'a>,
    evidence_keys: &'a [&'a str],
) -> Result<[ReferenceOutcome<'a>; 3], CodecError> {
    Ok([
        ReferenceOutcome::decode_with_evidence(wire, evidence)?,
        ReferenceOutcome::decode(wire)?,
        ReferenceOutcome::unresolved(
            from,
            &ReferenceRelation::new(relation, provenance),
            target,
            evidence_keys,
        )?,
    ])
}

const EDGE_PROOF: &[&str] = &["edge-proof"];

fn edge_permutation(
    order: &[(EdgeSource, bool)],
) -> Result<Vec<ReferenceOutcome<'static>>, CodecError> {
    order
        .iter()
        .map(|&(provenance, resolved)| {
            let from = endpoint("r1")?;
            let target = reference("r2")?;
            if resolved {
                ReferenceOutcome::resolved(
                    from,
                    &ReferenceRelation::new("references", provenance),
                    target,
                    endpoint("r2")?,
                    EDGE_PROOF,
                )
            } else {
                ReferenceOutcome::unresolved(
                    from,
                    &ReferenceRelation::new("references", provenance),
                    target,
                    EDGE_PROOF,
                )
            }
        })
        .collect()
}

fn assert_mixed_graph(graph: &CanonicalGraph<'_>, to: Endpoint<'_>, evidence_keys: &[&str]) {
    assert_eq!(graph.edges().len(), 3);
    assert_eq!(
        graph.edges()[0].resolution(),
        ResolutionStatus::VerifiedResolved
    );
    assert!(matches!(
        graph.edges()[0].claimed_resolution(),
        Resolution::Resolved(endpoint) if *endpoint == to
    ));
    assert_eq!(graph.edges()[0].edge().map(|edge| edge.to()), Some(to));
    assert_eq!(graph.edges()[0].evidence_keys(), evidence_keys);
    assert!(graph.edges()[0].evidence_traceable());

    assert_eq!(
        graph.edges()[1].resolution(),
        ResolutionStatus::UnverifiedClaim
    );
    assert!(matches!(
        graph.edges()[1].claimed_resolution(),
        Resolution::Resolved(endpoint) if *endpoint == to
    ));
    assert!(graph.edges()[1].edge().is_none());
    assert_eq!(graph.edges()[1].evidence_keys(), evidence_keys);
    assert!(!graph.edges()[1].evidence_traceable());

    assert_eq!(graph.edges()[2].resolution(), ResolutionStatus::Unresolved);
    assert!(matches!(
        graph.edges()[2].claimed_resolution(),
        Resolution::Unresolved
    ));
    assert!(graph.edges()[2].edge().is_none());
    assert_eq!(graph.edges()[2].evidence_keys(), evidence_keys);
    assert!(!graph.edges()[2].evidence_traceable());
}

fn assert_unverified_provenance_order(graph: &CanonicalGraph<'_>, target: Endpoint<'_>) {
    assert_eq!(graph.edges().len(), 6);
    for (pair, expected_provenance) in graph.edges().chunks_exact(2).zip([
        EdgeSource::InferredExact,
        EdgeSource::Model,
        EdgeSource::ReviewedRule,
    ]) {
        assert_eq!(pair[0].provenance(), expected_provenance);
        assert_eq!(pair[1].provenance(), expected_provenance);
        assert_eq!(pair[0].resolution(), ResolutionStatus::UnverifiedClaim);
        assert_eq!(pair[1].resolution(), ResolutionStatus::Unresolved);
        assert!(matches!(
            pair[0].claimed_resolution(),
            Resolution::Resolved(endpoint) if *endpoint == target
        ));
        assert!(matches!(
            pair[1].claimed_resolution(),
            Resolution::Unresolved
        ));
        assert!(pair[0].edge().is_none());
        assert!(pair[1].edge().is_none());
        assert_eq!(pair[0].evidence_keys(), &["edge-proof"]);
        assert_eq!(pair[1].evidence_keys(), &["edge-proof"]);
        assert!(!pair[0].evidence_traceable());
        assert!(!pair[1].evidence_traceable());
    }
}

#[test]
fn mixed_claim_states_are_permutation_stable_without_promoting_unverified_edges()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint("r1")?;
    let to = endpoint("r2")?;
    let target = reference_with(
        to.account(),
        to.region(),
        to.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let relation = "references";
    let provenance = EdgeSource::ReviewedRule;
    let evidence_keys = ["proof-a", "proof-b"];
    let resolved = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, provenance),
        target.clone(),
        to,
        &evidence_keys,
    )?;
    let wire = resolved.encode_to_vec()?;
    let observations = [
        reference_records::observation_for_endpoint(from, &target)?,
        reference_records::observation_for_endpoint(to, &target)?,
    ];
    let evidence_rows = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    let authority = reference_records::authority_for(&evidence_rows)?;
    let (directory, file) = reference_records::committed_file(
        &evidence_rows,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let endpoint_evidence = EndpointEvidenceSet::new(&evidence_rows, &directory, &file)?;
    let nodes = [key("r1")?, key("r2")?];
    let [forward_verified, forward_unverified, forward_unresolved] = mixed_claims(
        &wire,
        &endpoint_evidence,
        from,
        relation,
        provenance,
        target.clone(),
        &evidence_keys,
    )?;
    let [permuted_verified, permuted_unverified, permuted_unresolved] = mixed_claims(
        &wire,
        &endpoint_evidence,
        from,
        relation,
        provenance,
        target,
        &evidence_keys,
    )?;
    let forward_edges = [forward_unresolved, forward_unverified, forward_verified];
    let permuted_edges = [permuted_verified, permuted_unresolved, permuted_unverified];
    let forward = CanonicalGraph::from_snapshot(&graph_input(&nodes, &forward_edges, &[]))?;
    let permuted = CanonicalGraph::from_snapshot(&graph_input(&nodes, &permuted_edges, &[]))?;

    assert_mixed_graph(&forward, to, &evidence_keys);
    assert_mixed_graph(&permuted, to, &evidence_keys);
    Ok(())
}

#[test]
fn distinct_edge_provenance_fields_order_mixed_claims_across_permutations()
-> Result<(), Box<dyn std::error::Error>> {
    let first_order = [
        (EdgeSource::ReviewedRule, false),
        (EdgeSource::InferredExact, true),
        (EdgeSource::Model, false),
        (EdgeSource::ReviewedRule, true),
        (EdgeSource::Model, true),
        (EdgeSource::InferredExact, false),
    ];
    let second_order = [
        (EdgeSource::Model, true),
        (EdgeSource::InferredExact, false),
        (EdgeSource::ReviewedRule, true),
        (EdgeSource::Model, false),
        (EdgeSource::InferredExact, true),
        (EdgeSource::ReviewedRule, false),
    ];
    let first_edges = edge_permutation(&first_order)?;
    let second_edges = edge_permutation(&second_order)?;
    let nodes = [key("r1")?, key("r2")?];
    let target_endpoint = endpoint("r2")?;
    let first = CanonicalGraph::from_snapshot(&graph_input(&nodes, &first_edges, &[]))?;
    let second = CanonicalGraph::from_snapshot(&graph_input(&nodes, &second_edges, &[]))?;

    assert_unverified_provenance_order(&first, target_endpoint);
    assert_unverified_provenance_order(&second, target_endpoint);
    Ok(())
}

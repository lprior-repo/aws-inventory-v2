use super::*;
use proptest::prelude::*;

#[test]
fn input_permutation_produces_the_same_canonical_records() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("r1")?, key("r2")?];
    let keys_a = ["e7"];
    let keys_b = ["e8"];
    let edges = [
        observed_edge(endpoint("r1")?, endpoint("r2")?, "attaches", &keys_a)?,
        unresolved_edge(endpoint("r2")?, "missing", "references", &keys_b)?,
    ];
    let fact = [
        finding_for(b"same-source", 1)?,
        finding_for(b"different-source", 0)?,
        finding_for(b"same-source", 0)?,
        finding_for(b"different-source", 1)?,
    ];
    let reversed_nodes = [nodes[1].clone(), nodes[0].clone()];
    let reversed_edges = [edges[1].clone(), edges[0].clone()];
    let reversed_facts = [fact[3], fact[2], fact[1], fact[0]];
    let normal = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &fact))?;
    let reversed = CanonicalGraph::from_snapshot(&graph_input(
        &reversed_nodes,
        &reversed_edges,
        &reversed_facts,
    ))?;
    assert_eq!(normal, reversed);
    assert_eq!(reversed.evidence().len(), 4);
    let different_source = reversed
        .evidence()
        .iter()
        .filter(|finding| finding.subject_key() == b"different-source")
        .collect::<Vec<_>>();
    let same_source = reversed
        .evidence()
        .iter()
        .filter(|finding| finding.subject_key() == b"same-source")
        .collect::<Vec<_>>();
    assert_eq!(different_source.len(), 2);
    assert_eq!(
        different_source[0].stable_id(),
        different_source[1].stable_id()
    );
    assert_ne!(different_source[0].stable_id(), same_source[0].stable_id());
    assert_eq!(different_source[0].period(), 0);
    assert_eq!(different_source[1].period(), 1);
    assert_eq!(same_source.len(), 2);
    assert_eq!(same_source[0].stable_id(), same_source[1].stable_id());
    assert_eq!(same_source[0].period(), 0);
    assert_eq!(same_source[1].period(), 1);
    Ok(())
}

#[test]
fn same_subject_period_with_different_sources_survives_permutation()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let first = finding_with_fields(
        b"subject",
        b"source-a",
        0,
        CoverageClass::Fresh,
        ReasonCode::None,
        AmountBasis::KnownZero,
    )?;
    let second = finding_with_fields(
        b"subject",
        b"source-b",
        0,
        CoverageClass::Fresh,
        ReasonCode::None,
        AmountBasis::KnownZero,
    )?;
    assert_eq!(first.subject_key(), second.subject_key());
    assert_eq!(first.period(), second.period());
    assert_ne!(first.stable_id(), second.stable_id());
    assert_eq!(first.observation_key(), second.observation_key());

    let evidence = [first, second];
    let reversed_evidence = [second, first];
    let normal = CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &evidence))?;
    let permuted = CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &reversed_evidence))?;

    assert_eq!(normal, permuted);
    assert_eq!(permuted.evidence().len(), 2);
    assert!(
        permuted
            .evidence()
            .iter()
            .any(|finding| finding.evidence_source() == b"source-a")
    );
    assert!(
        permuted
            .evidence()
            .iter()
            .any(|finding| finding.evidence_source() == b"source-b")
    );
    Ok(())
}

#[test]
fn missing_edge_source_precedes_duplicate_evidence_error() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("r1")?];
    let edge_keys = ["e1"];
    let edges = [unresolved_edge(
        endpoint("r2")?,
        "missing",
        "references",
        &edge_keys,
    )?];
    let duplicate = finding_for(b"subject", 0)?;
    let evidence = [duplicate, duplicate];

    assert_eq!(
        CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &evidence)),
        Err(GraphError::EdgeSourceMissing)
    );
    Ok(())
}

#[test]
fn edge_order_uses_target_identity_after_shared_source_and_relation()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?, key("r2")?, key("r3")?, key("r4")?];
    let evidence_keys = ["e1"];
    let edges = [
        observed_edge(endpoint("r1")?, endpoint("r2")?, "attaches", &evidence_keys)?,
        observed_edge(endpoint("r1")?, endpoint("r3")?, "attaches", &evidence_keys)?,
        observed_edge(endpoint("r1")?, endpoint("r4")?, "attaches", &evidence_keys)?,
    ];
    let reversed = [edges[2].clone(), edges[1].clone(), edges[0].clone()];
    let normal = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    let permuted = CanonicalGraph::from_snapshot(&graph_input(&nodes, &reversed, &[]))?;

    assert_eq!(normal, permuted);
    assert_eq!(
        normal
            .edges()
            .iter()
            .map(|edge| edge.target().value())
            .collect::<Vec<_>>(),
        ["r2", "r3", "r4"]
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(1_719_000_001),
        cases: 1_000,
        ..ProptestConfig::default()
    })]
    #[test]
    fn canonical_graph_is_independent_of_varied_input_permutations(
        node_seed in prop::collection::vec(any::<u8>(), 8..9),
        edge_seed in prop::collection::vec(any::<u8>(), 9..10),
        evidence_seed in prop::collection::vec(any::<u8>(), 4..5),
        envelope_seed in prop::collection::vec(any::<u8>(), 2..3),
        period_seed in 0u64..1_000,
        account_variant in 0usize..2,
        region_variant in 0usize..2,
        kind_variant in 0usize..2,
        duplicate_node_index in 0usize..8,
        duplicate_edge_count in 1usize..4,
    ) {
        let nodes = [
            key("r1").map_err(|error| TestCaseError::fail(error.to_string()))?,
            key("r2").map_err(|error| TestCaseError::fail(error.to_string()))?,
            key("r3").map_err(|error| TestCaseError::fail(error.to_string()))?,
            key("r4").map_err(|error| TestCaseError::fail(error.to_string()))?,
            key_with(
                ["111111111111", "222222222222"][account_variant],
                "us-east-1",
                "aws::ec2::instance",
                "shared",
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?,
            key_with(
                ["222222222222", "111111111111"][account_variant],
                "us-west-2",
                "aws::ec2::instance",
                "shared",
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?,
            key_with(
                ["111111111111", "222222222222"][account_variant],
                ["us-west-2", "us-east-1"][region_variant],
                "aws::ec2::volume",
                "shared",
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?,
            key_with(
                ["222222222222", "111111111111"][account_variant],
                "us-east-1",
                ["aws::ec2::instance", "aws::ec2::volume"][kind_variant],
                "shared",
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        let edge_keys = [["e-a"], ["e-b"], ["e-c"], ["e-d"], ["e-e"], ["e-f"]];
        let mut edges = vec![
            observed_edge(endpoint("r1").map_err(|error| TestCaseError::fail(error.to_string()))?,
                endpoint("r2").map_err(|error| TestCaseError::fail(error.to_string()))?, "links",
                &edge_keys[0]).map_err(|error| TestCaseError::fail(error.to_string()))?,
            observed_edge(endpoint("r1").map_err(|error| TestCaseError::fail(error.to_string()))?,
                endpoint("r3").map_err(|error| TestCaseError::fail(error.to_string()))?, "links",
                &edge_keys[1]).map_err(|error| TestCaseError::fail(error.to_string()))?,
            observed_edge(endpoint("r1").map_err(|error| TestCaseError::fail(error.to_string()))?,
                endpoint("r4").map_err(|error| TestCaseError::fail(error.to_string()))?, "links",
                &edge_keys[2]).map_err(|error| TestCaseError::fail(error.to_string()))?,
            unresolved_edge(endpoint("r2").map_err(|error| TestCaseError::fail(error.to_string()))?,
                "missing-a", "references", &edge_keys[3])
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
            unresolved_edge(endpoint("r3").map_err(|error| TestCaseError::fail(error.to_string()))?,
                "missing-b", "references", &edge_keys[4])
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
            unresolved_edge(endpoint("r4").map_err(|error| TestCaseError::fail(error.to_string()))?,
                "missing-c", "references", &edge_keys[5])
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        for _ in 0..duplicate_edge_count {
            edges.push(edges[0].clone());
        }
        let evidence = [
            finding_with_subject_and_envelope(
                b"subject-a",
                period_seed + 3,
                CoverageClass::Partial,
                ReasonCode::PartialCoverage,
                AmountBasis::Incremental {
                    usd_micros: 25 + u64::from(envelope_seed[0]),
                },
            ).map_err(|error| TestCaseError::fail(error.to_string()))?,
            finding_with_subject_and_envelope(
                b"subject-b",
                period_seed + 1,
                CoverageClass::NoCoverage,
                ReasonCode::FieldAbsent,
                AmountBasis::Absent,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?,
            finding_with_subject_and_envelope(
                b"subject-a",
                period_seed,
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::KnownZero,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?,
            finding_with_subject_and_envelope(
                b"subject-b",
                period_seed + 4,
                CoverageClass::Partial,
                ReasonCode::PartialCoverage,
                AmountBasis::Incremental {
                    usd_micros: 41 + u64::from(envelope_seed[1]),
                },
            ).map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        prop_assert_eq!(evidence[0].stable_id(), evidence[2].stable_id());
        prop_assert_ne!(evidence[0].observation_key(), evidence[2].observation_key());
        prop_assert_ne!(evidence[0].envelope(), evidence[2].envelope());
        prop_assert_eq!(evidence[1].stable_id(), evidence[3].stable_id());
        prop_assert_ne!(evidence[1].observation_key(), evidence[3].observation_key());
        prop_assert_ne!(evidence[1].envelope(), evidence[3].envelope());
        let ordered_indexes = |seed: &[u8], length: usize| {
            let mut indexes = (0..length).collect::<Vec<_>>();
            indexes.sort_by_key(|index| (seed[*index], *index));
            indexes
        };
        let node_order = ordered_indexes(&node_seed, nodes.len());
        let edge_order = ordered_indexes(&edge_seed, edges.len());
        let evidence_order = ordered_indexes(&evidence_seed, evidence.len());
        let permuted_nodes = node_order.iter().map(|index| nodes[*index].clone()).collect::<Vec<_>>();
        let permuted_edges = edge_order.iter().map(|index| edges[*index].clone()).collect::<Vec<_>>();
        let permuted_evidence = evidence_order.iter().map(|index| evidence[*index]).collect::<Vec<_>>();
        let normal = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &evidence))
            .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
        let permuted = CanonicalGraph::from_snapshot(&graph_input(
            &permuted_nodes,
            &permuted_edges,
            &permuted_evidence,
        )).map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
        prop_assert_eq!(&normal, &permuted);
        prop_assert_eq!(permuted.nodes().len(), 8);
        prop_assert_eq!(permuted.nodes().iter().filter(|node| node.id.as_str() == "shared").count(), 4);
        for node in &nodes[4..] {
            prop_assert!(permuted.nodes().contains(&node));
        }
        let mut duplicate_nodes = nodes.to_vec();
        duplicate_nodes.push(nodes[duplicate_node_index].clone());
        let duplicate_node_error = GraphError::DuplicateNodeId(nodes[duplicate_node_index].clone());
        prop_assert_eq!(
            CanonicalGraph::from_snapshot(&graph_input(&duplicate_nodes, &[], &[])),
            Err(duplicate_node_error.clone())
        );
        duplicate_nodes.reverse();
        prop_assert_eq!(
            CanonicalGraph::from_snapshot(&graph_input(&duplicate_nodes, &[], &[])),
            Err(duplicate_node_error)
        );
        prop_assert_eq!(permuted.edges().len(), 6 + duplicate_edge_count);
        prop_assert_eq!(permuted.evidence().len(), 4);
        let expected_evidence = [
            (b"subject-a".as_slice(), period_seed),
            (b"subject-a".as_slice(), period_seed + 3),
            (b"subject-b".as_slice(), period_seed + 1),
            (b"subject-b".as_slice(), period_seed + 4),
        ];
        for (subject, period) in expected_evidence {
            let present = permuted.evidence().iter().any(|finding| {
                finding.subject_key() == subject && finding.period() == period
            });
            prop_assert!(present, "missing subject {:?} at period {}", subject, period);
        }
        for finding in &evidence {
            prop_assert!(permuted.evidence().contains(&finding));
        }
        prop_assert!(permuted.nodes().windows(2).all(|pair| pair[0] < pair[1]));
        let evidence_is_canonical = permuted.evidence().windows(2).all(|pair| {
            pair[0].stable_id().as_bytes() < pair[1].stable_id().as_bytes()
                || (pair[0].stable_id() == pair[1].stable_id()
                    && pair[0].period() < pair[1].period())
        });
        prop_assert!(evidence_is_canonical, "evidence order is not canonical");
        let mut actual_edge_multiset = permuted.edges().iter().map(|edge| (
            edge.from().id(),
            edge.relation(),
            edge.provenance().as_str(),
            edge.target().value(),
            edge.evidence_keys(),
            matches!(edge.claimed_resolution(), Resolution::Resolved(_)),
        )).collect::<Vec<_>>();
        let mut expected_edge_multiset = vec![
            ("r1", "links", EdgeSource::ReviewedRule.as_str(), "r2", &edge_keys[0][..], true),
            ("r1", "links", EdgeSource::ReviewedRule.as_str(), "r3", &edge_keys[1][..], true),
            ("r1", "links", EdgeSource::ReviewedRule.as_str(), "r4", &edge_keys[2][..], true),
            ("r2", "references", EdgeSource::Model.as_str(), "missing-a", &edge_keys[3][..], false),
            ("r3", "references", EdgeSource::Model.as_str(), "missing-b", &edge_keys[4][..], false),
            ("r4", "references", EdgeSource::Model.as_str(), "missing-c", &edge_keys[5][..], false),
        ];
        expected_edge_multiset.extend((0..duplicate_edge_count).map(|_| (
            "r1",
            "links",
            EdgeSource::ReviewedRule.as_str(),
            "r2",
            &edge_keys[0][..],
            true,
        )));
        actual_edge_multiset.sort_unstable();
        expected_edge_multiset.sort_unstable();
        prop_assert_eq!(actual_edge_multiset, expected_edge_multiset);
        let conflicting_evidence = [
            evidence[0],
            finding_with_subject_and_envelope(
                b"subject-a",
                period_seed + 3,
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::KnownZero,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        prop_assert_ne!(
            conflicting_evidence[0].envelope(),
            conflicting_evidence[1].envelope()
        );
        prop_assert_eq!(
            CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &conflicting_evidence)),
            Err(GraphError::DuplicateEvidence(
                conflicting_evidence[0].observation_key()
            ))
        );
    }
}

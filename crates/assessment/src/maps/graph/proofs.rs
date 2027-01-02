use super::{
    CanonicalGraph, GraphError, GraphPublication, MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE,
    MAX_GRAPH_NODES, SnapshotCoverage, SnapshotEvidence, check_limits,
    decision::{
        ResourceIdentity, admit_nodes, bounds_admitted, collect_borrowed, compare_node_identity,
        coverage_admitted,
    },
    node_identity,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EnvelopeInput, EvidenceContext,
    EvidenceReference, Finding, FindingInput, ReasonCode,
};
use crate::snapshot::s05::{
    CodecError, Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    Resolution,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};

fn expected_bounds_check(nodes: usize, edges: usize, evidence: usize) -> Result<(), GraphError> {
    if nodes > MAX_GRAPH_NODES {
        return Err(GraphError::NodeLimitExceeded {
            actual: nodes,
            limit: MAX_GRAPH_NODES,
        });
    }
    if edges > MAX_GRAPH_EDGES {
        return Err(GraphError::EdgeLimitExceeded {
            actual: edges,
            limit: MAX_GRAPH_EDGES,
        });
    }
    if evidence > MAX_GRAPH_EVIDENCE {
        return Err(GraphError::EvidenceLimitExceeded {
            actual: evidence,
            limit: MAX_GRAPH_EVIDENCE,
        });
    }
    Ok(())
}

#[kani::proof]
fn graph_bounds_admit_exactly_the_declared_limits() {
    let nodes: usize = kani::any();
    let edges: usize = kani::any();
    let evidence: usize = kani::any();
    let admitted = bounds_admitted(nodes, edges, evidence);
    assert_eq!(
        admitted,
        nodes <= MAX_GRAPH_NODES && edges <= MAX_GRAPH_EDGES && evidence <= MAX_GRAPH_EVIDENCE
    );
    let checked = check_limits(nodes, edges, evidence);
    let expected = expected_bounds_check(nodes, edges, evidence);
    assert_eq!(checked, expected);
    kani::cover!(
        nodes == 0 && edges == 0 && evidence == 0 && checked == Ok(()),
        "empty graph bounds accepted"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES
            && edges == MAX_GRAPH_EDGES
            && evidence == MAX_GRAPH_EVIDENCE
            && checked == Ok(()),
        "all exact upper bounds accepted"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES - 1
            && edges == MAX_GRAPH_EDGES
            && evidence == MAX_GRAPH_EVIDENCE
            && checked == Ok(()),
        "node max minus one accepted"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES + 1
            && edges == MAX_GRAPH_EDGES
            && evidence == MAX_GRAPH_EVIDENCE
            && checked
                == Err(GraphError::NodeLimitExceeded {
                    actual: MAX_GRAPH_NODES + 1,
                    limit: MAX_GRAPH_NODES,
                }),
        "node max plus one returns typed limit error"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES
            && edges == MAX_GRAPH_EDGES - 1
            && evidence == MAX_GRAPH_EVIDENCE
            && checked == Ok(()),
        "edge max minus one accepted"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES
            && edges == MAX_GRAPH_EDGES + 1
            && evidence == MAX_GRAPH_EVIDENCE
            && checked
                == Err(GraphError::EdgeLimitExceeded {
                    actual: MAX_GRAPH_EDGES + 1,
                    limit: MAX_GRAPH_EDGES,
                }),
        "edge max plus one returns typed limit error"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES
            && edges == MAX_GRAPH_EDGES
            && evidence == MAX_GRAPH_EVIDENCE - 1
            && checked == Ok(()),
        "evidence max minus one accepted"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES
            && edges == MAX_GRAPH_EDGES
            && evidence == MAX_GRAPH_EVIDENCE + 1
            && checked
                == Err(GraphError::EvidenceLimitExceeded {
                    actual: MAX_GRAPH_EVIDENCE + 1,
                    limit: MAX_GRAPH_EVIDENCE,
                }),
        "evidence max plus one returns typed limit error"
    );
}

#[kani::proof]
#[kani::unwind(3)]
fn empty_snapshot_accepts_only_observed_coverage() {
    let coverage = match (kani::any::<bool>(), kani::any::<bool>()) {
        (false, false) => SnapshotCoverage::Complete,
        (false, true) => SnapshotCoverage::Partial,
        (true, false) => SnapshotCoverage::Failed,
        (true, true) => SnapshotCoverage::Unobserved,
    };
    let admitted = coverage_admitted(coverage);
    assert_eq!(
        admitted,
        matches!(
            coverage,
            SnapshotCoverage::Complete | SnapshotCoverage::Partial
        )
    );
    let input = SnapshotEvidence {
        coverage,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&input);
    kani::cover!(
        matches!(&graph, Ok(value)
            if value.coverage() == SnapshotCoverage::Complete
                && value.nodes().is_empty()
                && value.edges().is_empty()
                && value.evidence().is_empty()),
        "complete empty snapshot projects to an observed empty graph"
    );
    kani::cover!(
        matches!(&graph, Ok(value)
            if value.coverage() == SnapshotCoverage::Partial
                && value.nodes().is_empty()
                && value.edges().is_empty()
                && value.evidence().is_empty()),
        "partial empty snapshot projects to an observed empty graph"
    );
    kani::cover!(
        graph == Err(GraphError::CoverageUnavailable(SnapshotCoverage::Failed)),
        "failed empty snapshot projects to its typed coverage error"
    );
    kani::cover!(
        graph
            == Err(GraphError::CoverageUnavailable(
                SnapshotCoverage::Unobserved
            )),
        "unobserved empty snapshot projects to its typed coverage error"
    );
    if admitted {
        assert!(matches!(&graph, Ok(value) if value.coverage() == coverage));
        assert!(matches!(&graph, Ok(value) if value.nodes().is_empty()));
        assert!(matches!(&graph, Ok(value) if value.edges().is_empty()));
        assert!(matches!(&graph, Ok(value) if value.evidence().is_empty()));
    } else {
        assert_eq!(graph, Err(GraphError::CoverageUnavailable(coverage)));
    }
}

fn key(id: &'static str) -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("aws::ec2::instance").ok()?,
        id: ResourceId::parse(id).ok()?,
    })
}

#[kani::proof]
#[kani::unwind(20)]
fn complete_snapshot_projects_zero_or_one_node() {
    let Some(node) = key("r1") else {
        assert!(false);
        return;
    };
    let nodes = [node];
    let include_node: bool = kani::any();
    let snapshot_nodes = if include_node {
        &nodes[..]
    } else {
        &nodes[..0]
    };
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: snapshot_nodes,
        edges: &[],
        evidence: &[],
    });
    let Ok(graph) = graph else {
        assert!(false);
        return;
    };
    if include_node {
        assert_eq!(graph.nodes(), &[&nodes[0]]);
        kani::cover!(
            graph.nodes() == &[&nodes[0]] && graph.coverage() == SnapshotCoverage::Complete,
            "populated snapshot projects to its complete graph"
        );
    } else {
        assert!(graph.nodes().is_empty());
        kani::cover!(graph.nodes().is_empty());
    }
    assert_eq!(graph.coverage(), SnapshotCoverage::Complete);
}

#[kani::proof]
#[kani::unwind(20)]
fn production_node_sort_orders_empty_identity_prefixes() {
    let (Some(prefix), Some(extended)) = (key("r1"), key("r1a")) else {
        assert!(false);
        return;
    };
    let nodes = [extended, prefix];
    let candidates = collect_borrowed(&nodes, Vec::new()).sort_nodes(node_identity);
    let Ok(sorted) = admit_nodes(candidates) else {
        assert!(false);
        return;
    };
    assert_eq!(sorted.as_slice(), &[&nodes[1], &nodes[0]]);
    kani::cover!(
        sorted.as_slice() == &[&nodes[1], &nodes[0]],
        "production sort orders a shorter resource identity before its extension"
    );

    let empty: &[u8] = &[];
    let suffix = [kani::any::<u8>()];
    let prefix_identity: ResourceIdentity<'_> = (empty, empty, empty, empty);
    let extended_identity = (empty, empty, empty, suffix.as_slice());
    let forward = compare_node_identity(prefix_identity, extended_identity);
    let reverse = compare_node_identity(extended_identity, prefix_identity);
    assert_eq!(forward, std::cmp::Ordering::Less);
    assert_eq!(reverse, std::cmp::Ordering::Greater);
    kani::cover!(
        forward == std::cmp::Ordering::Less
            && prefix_identity.3.is_empty()
            && extended_identity.3.len() == 1,
        "production identity comparator orders an empty prefix across unequal lengths"
    );
}

#[kani::proof]
fn invalid_endpoint_components_are_rejected() {
    let invalid_account = Endpoint::new("invalid-account", "us-east-1", "aws::ec2::instance", "r1");
    let invalid_region =
        Endpoint::new("123456789012", "invalid-region", "aws::ec2::instance", "r1");
    let invalid_kind = Endpoint::new("123456789012", "us-east-1", "invalid-kind", "r1");
    let invalid_id = Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", "");
    assert_eq!(invalid_account, Err(CodecError::Endpoint));
    assert_eq!(invalid_region, Err(CodecError::Endpoint));
    assert_eq!(invalid_kind, Err(CodecError::Endpoint));
    assert_eq!(invalid_id, Err(CodecError::Endpoint));
    kani::cover!(invalid_account == Err(CodecError::Endpoint));
    kani::cover!(invalid_region == Err(CodecError::Endpoint));
    kani::cover!(invalid_kind == Err(CodecError::Endpoint));
    kani::cover!(invalid_id == Err(CodecError::Endpoint));
}

fn endpoint(id: &'static str) -> Option<Endpoint<'static>> {
    Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", id).ok()
}

fn reference(id: &'static str) -> Option<Reference<'static>> {
    Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &["aws::ec2::instance"],
    )
    .ok()
}

#[kani::proof]
#[kani::unwind(20)]
fn duplicate_nodes_are_rejected_without_a_partial_graph() {
    let Some(duplicate) = key("r1") else {
        assert!(false);
        return;
    };
    let nodes = [duplicate.clone(), duplicate.clone()];
    let result = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    });
    assert_eq!(result, Err(GraphError::DuplicateNodeId(duplicate)));
    kani::cover!(matches!(result, Err(GraphError::DuplicateNodeId(_))));
}

fn publishes_single_node(
    publication: &GraphPublication<'_>,
    coverage: SnapshotCoverage,
    node: &ResourceKey,
) -> bool {
    publication.get().is_some_and(|graph| {
        graph.coverage() == coverage
            && graph.nodes() == &[node]
            && graph.edges().is_empty()
            && graph.evidence().is_empty()
    })
}

#[kani::proof]
#[kani::unwind(20)]
fn valid_single_node_then_duplicate_returns_typed_error() {
    let (Some(node), Some(replacement_node), Some(recovery_node)) =
        (key("r1"), key("r2"), key("r3"))
    else {
        kani::assert(false, "publication fixture resource keys are valid");
        return;
    };
    let valid_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: std::slice::from_ref(&node),
        edges: &[],
        evidence: &[],
    };
    let duplicate_nodes = [replacement_node.clone(), replacement_node];
    let [replacement_node, _] = &duplicate_nodes;
    let replacement_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: std::slice::from_ref(replacement_node),
        ..valid_input
    };
    let duplicate_input = SnapshotEvidence {
        nodes: &duplicate_nodes,
        ..valid_input
    };
    let recovery_input = SnapshotEvidence {
        nodes: std::slice::from_ref(&recovery_node),
        ..valid_input
    };
    let mut publication = GraphPublication::default();

    assert_eq!(publication.replace(&valid_input), Ok(()));
    let initial = publishes_single_node(&publication, SnapshotCoverage::Complete, &node);
    assert!(initial);
    kani::cover!(initial, "complete r1 graph is published");

    assert_eq!(publication.replace(&replacement_input), Ok(()));
    let replaced = publishes_single_node(&publication, SnapshotCoverage::Partial, replacement_node);
    assert!(replaced);
    kani::cover!(replaced, "partial r2 graph replaces complete r1 graph");

    let rejected = matches!(
        publication.replace(&duplicate_input),
        Err(GraphError::DuplicateNodeId(key)) if &key == replacement_node
    );
    assert!(rejected);
    let cleared = publication.get().is_none();
    assert!(cleared);
    kani::cover!(
        rejected && cleared,
        "duplicate r2 is rejected and publication is cleared"
    );

    assert_eq!(publication.replace(&recovery_input), Ok(()));
    let recovered = publishes_single_node(&publication, SnapshotCoverage::Complete, &recovery_node);
    assert!(recovered);
    kani::cover!(
        rejected && cleared && recovered,
        "complete r3 graph is published after rejection"
    );
}

fn example_edges(unresolved_source: &'static str) -> Option<[ReferenceOutcome<'static>; 2]> {
    let resolved = ReferenceOutcome::resolved(
        endpoint("r1")?,
        &ReferenceRelation::new("attaches", EdgeSource::ReviewedRule),
        reference("r2")?,
        endpoint("r2")?,
        &["fact-1"],
    )
    .ok()?;
    let unresolved = ReferenceOutcome::unresolved(
        endpoint(unresolved_source)?,
        &ReferenceRelation::new("references", EdgeSource::Model),
        reference("absent")?,
        &["fact-2"],
    )
    .ok()?;
    Some([resolved, unresolved])
}

fn finding() -> Option<Finding> {
    let envelope = Envelope::new(&EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012").ok()?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_700_000_000_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 100 },
    })
    .ok()?;
    Finding::new(&FindingInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"src",
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period: 7,
        envelope,
    })
    .ok()
}

fn finding_with_envelope(period: u64, envelope: Envelope) -> Option<Finding> {
    Finding::new(&FindingInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"src",
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period,
        envelope,
    })
    .ok()
}

fn multi_relationship_edges() -> Option<[ReferenceOutcome<'static>; 4]> {
    let later_source_later_relation = ReferenceOutcome::unresolved(
        endpoint("r2")?,
        &ReferenceRelation::new("z-references", EdgeSource::Model),
        reference("target-r2-z")?,
        &["fact-r2-z-1", "fact-r2-z-2"],
    )
    .ok()?;
    let earlier_source_later_relation = ReferenceOutcome::unresolved(
        endpoint("r1")?,
        &ReferenceRelation::new("z-references", EdgeSource::Model),
        reference("target-r1-z")?,
        &["fact-r1-z-1", "fact-r1-z-2"],
    )
    .ok()?;
    let later_source_earlier_relation = ReferenceOutcome::unresolved(
        endpoint("r2")?,
        &ReferenceRelation::new("a-attaches", EdgeSource::ReviewedRule),
        reference("target-r2-a")?,
        &["fact-r2-a-1", "fact-r2-a-2"],
    )
    .ok()?;
    let earlier_source_earlier_relation = ReferenceOutcome::unresolved(
        endpoint("r1")?,
        &ReferenceRelation::new("a-attaches", EdgeSource::ReviewedRule),
        reference("target-r1-a")?,
        &["fact-r1-a-1", "fact-r1-a-2"],
    )
    .ok()?;
    Some([
        later_source_later_relation,
        earlier_source_later_relation,
        later_source_earlier_relation,
        earlier_source_earlier_relation,
    ])
}

#[kani::proof]
#[kani::unwind(65)]
fn multi_relationship_projection_preserves_source_order_and_keys() {
    let (Some(first_node), Some(second_node), Some(edges)) =
        (key("r1"), key("r2"), multi_relationship_edges())
    else {
        assert!(false);
        return;
    };
    let nodes = [first_node, second_node];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    });
    let Ok(graph) = graph else {
        assert!(false);
        return;
    };
    assert_eq!(graph.edges(), &[&edges[3], &edges[1], &edges[2], &edges[0]]);
    let [first, second, third, fourth] = graph.edges() else {
        assert!(false);
        return;
    };
    assert_eq!((first.from().id(), first.relation()), ("r1", "a-attaches"));
    assert_eq!(first.target().value(), "target-r1-a");
    assert_eq!(first.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(first.evidence_keys(), &["fact-r1-a-1", "fact-r1-a-2"]);
    assert!(matches!(first.resolution(), Resolution::Unresolved));
    assert_eq!(
        (second.from().id(), second.relation()),
        ("r1", "z-references")
    );
    assert_eq!(second.target().value(), "target-r1-z");
    assert_eq!(second.provenance(), EdgeSource::Model);
    assert_eq!(second.evidence_keys(), &["fact-r1-z-1", "fact-r1-z-2"]);
    assert!(matches!(second.resolution(), Resolution::Unresolved));
    assert_eq!((third.from().id(), third.relation()), ("r2", "a-attaches"));
    assert_eq!(third.target().value(), "target-r2-a");
    assert_eq!(third.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(third.evidence_keys(), &["fact-r2-a-1", "fact-r2-a-2"]);
    assert!(matches!(third.resolution(), Resolution::Unresolved));
    assert_eq!(
        (fourth.from().id(), fourth.relation()),
        ("r2", "z-references")
    );
    assert_eq!(fourth.target().value(), "target-r2-z");
    assert_eq!(fourth.provenance(), EdgeSource::Model);
    assert_eq!(fourth.evidence_keys(), &["fact-r2-z-1", "fact-r2-z-2"]);
    assert!(matches!(fourth.resolution(), Resolution::Unresolved));
    kani::cover!(
        graph.edges() == &[&edges[3], &edges[1], &edges[2], &edges[0]]
            && first.evidence_keys() == &["fact-r1-a-1", "fact-r1-a-2"]
            && second.evidence_keys() == &["fact-r1-z-1", "fact-r1-z-2"]
            && third.evidence_keys() == &["fact-r2-a-1", "fact-r2-a-2"]
            && fourth.evidence_keys() == &["fact-r2-z-1", "fact-r2-z-2"]
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn partial_and_absent_envelopes_retain_period_identity_through_projection() {
    let Some(context) = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012").ok()
    else {
        assert!(false);
        return;
    };
    let Some(partial_envelope) = Envelope::new(&EnvelopeInput {
        context,
        coverage_class: CoverageClass::Partial,
        reason_code: ReasonCode::PartialCoverage,
        observed_at_ms: 100,
        confidence_permille: 700,
        amount_basis: AmountBasis::Incremental { usd_micros: 125 },
    })
    .ok() else {
        assert!(false);
        return;
    };
    let Some(absent_envelope) = Envelope::new(&EnvelopeInput {
        context,
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: 200,
        confidence_permille: 0,
        amount_basis: AmountBasis::Absent,
    })
    .ok() else {
        assert!(false);
        return;
    };
    let (Some(partial), Some(absent)) = (
        finding_with_envelope(7, partial_envelope),
        finding_with_envelope(8, absent_envelope),
    ) else {
        assert!(false);
        return;
    };
    assert_eq!(partial.stable_id(), absent.stable_id());
    assert_ne!(partial.observation_key(), absent.observation_key());
    let evidence = [absent, partial];
    let Ok(graph) = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &[],
        edges: &[],
        evidence: &evidence,
    }) else {
        assert!(false);
        return;
    };
    let [retained_partial, retained_absent] = graph.evidence() else {
        assert!(false);
        return;
    };
    assert_eq!(graph.coverage(), SnapshotCoverage::Partial);
    assert_eq!(graph.evidence(), &[&partial, &absent]);
    assert_eq!(
        retained_partial.observation_key(),
        partial.observation_key()
    );
    assert_eq!(retained_partial.period(), 7);
    assert_eq!(retained_partial.envelope(), &partial_envelope);
    assert_eq!(
        retained_partial.envelope().coverage_class(),
        CoverageClass::Partial
    );
    assert_eq!(
        retained_partial.envelope().reason_code(),
        ReasonCode::PartialCoverage
    );
    assert_eq!(
        retained_partial.envelope().amount_basis(),
        partial_envelope.amount_basis()
    );
    assert_eq!(retained_absent.observation_key(), absent.observation_key());
    assert_eq!(retained_absent.period(), 8);
    assert_eq!(retained_absent.envelope(), &absent_envelope);
    assert!(retained_absent.envelope().estimate_is_absent());
    assert!(!retained_absent.envelope().estimate_is_known_zero());
    kani::cover!(
        graph.evidence() == &[&partial, &absent]
            && retained_partial.period() == 7
            && retained_partial.envelope().coverage_class() == CoverageClass::Partial
            && retained_absent.period() == 8
            && retained_absent.envelope().estimate_is_absent()
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn mixed_resolved_and_unresolved_edges_are_preserved() {
    let (Some(left), Some(right), Some(edges), Some(observed)) =
        (key("r1"), key("r2"), example_edges("r2"), finding())
    else {
        assert!(false);
        return;
    };
    let expected = observed.observation_key();
    let nodes = [left, right];
    let evidence = [observed];
    let Ok(graph) = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &evidence,
    }) else {
        assert!(false);
        return;
    };
    let [first, second] = graph.edges() else {
        assert!(false);
        return;
    };
    assert_eq!(first.edge().map(|edge| edge.to().id()), Some("r2"));
    assert!(matches!(first.resolution(), Resolution::Resolved(_)));
    assert!(second.edge().is_none());
    assert!(matches!(second.resolution(), Resolution::Unresolved));
    assert_eq!(second.target().value(), "absent");
    let [retained] = graph.evidence() else {
        assert!(false);
        return;
    };
    assert_eq!(retained.observation_key(), expected);
    assert_eq!(retained.period(), 7);
    kani::cover!(graph.nodes().len() == 2 && graph.edges().len() == 2);
}

#[kani::proof]
#[kani::unwind(30)]
fn edge_membership_rejects_absent_source_and_resolved_target() {
    let (Some(left), Some(right), Some(edges)) = (key("r1"), key("r2"), example_edges("r2")) else {
        assert!(false);
        return;
    };
    let nodes_without_source = [right];
    let missing_source = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes_without_source,
        edges: &edges,
        evidence: &[],
    });
    assert_eq!(missing_source, Err(GraphError::EdgeSourceMissing));
    kani::cover!(missing_source == Err(GraphError::EdgeSourceMissing));

    let [resolved, _] = edges else {
        assert!(false);
        return;
    };
    let resolved_edges = [resolved];
    let nodes_without_target = [left];
    let missing_target = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes_without_target,
        edges: &resolved_edges,
        evidence: &[],
    });
    assert_eq!(missing_target, Err(GraphError::ResolvedTargetMissing));
    kani::cover!(missing_target == Err(GraphError::ResolvedTargetMissing));
}

#[kani::proof]
#[kani::unwind(30)]
fn source_error_precedes_missing_resolved_target_in_either_order() {
    let (Some(node), Some([resolved, unresolved])) = (key("r1"), example_edges("r3")) else {
        kani::assert(
            false,
            "edge precedence fixture has a valid resource key and typed edges",
        );
        return;
    };
    let nodes = [node];
    let missing_source_first: bool = kani::any();
    let edges = if missing_source_first {
        [unresolved, resolved]
    } else {
        [resolved, unresolved]
    };
    let result = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    });
    let source_error = matches!(result, Err(GraphError::EdgeSourceMissing));
    assert!(source_error);
    kani::cover!(
        !missing_source_first && source_error,
        "missing r3 source wins when missing r2 resolved target is first"
    );
    kani::cover!(
        missing_source_first && source_error,
        "missing r3 source wins when missing r3 source is first"
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn ambiguous_edge_and_candidates_are_retained() {
    let (Some(node), Some(target), Some(from), Some(candidate_a), Some(candidate_b)) = (
        key("r1"),
        Reference::new(
            &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
            RelationTargetMode::SelectedFields,
            &[1],
            "absent",
            &["aws::ec2::instance"],
        )
        .ok(),
        endpoint("r1"),
        endpoint("candidate-a"),
        endpoint("candidate-b"),
    ) else {
        assert!(false);
        return;
    };
    let candidates = [candidate_a, candidate_b];
    let evidence_keys = ["fact-ambiguous"];
    let Some(edge) = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new("references", EdgeSource::Model),
        target.clone(),
        &candidates,
        &evidence_keys,
    )
    .ok() else {
        assert!(false);
        return;
    };
    let nodes = [node];
    let edges = [edge];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    });
    let Ok(graph) = graph else {
        assert!(false);
        return;
    };
    let [retained] = graph.edges() else {
        assert!(false);
        return;
    };
    assert_eq!(retained.target(), &target);
    assert_eq!(retained.provenance(), EdgeSource::Model);
    assert_eq!(retained.evidence_keys(), &evidence_keys);
    assert_eq!(
        retained.resolution(),
        &Resolution::Ambiguous(candidates.into())
    );
    kani::cover!(matches!(retained.resolution(), Resolution::Ambiguous(_)));
}

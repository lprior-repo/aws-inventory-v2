#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "aiv16/boundaries.rs"]
mod boundaries;
#[path = "aiv16/rendered.rs"]
mod rendered;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::path::{
    MAX_PATH_DEPTH, MAX_PATH_EDGES, MAX_PATH_NODES, MAX_PATH_RESULTS, MAX_PATH_VISITS, PathBound,
    PathLimits, PathPublication, PathSearch, UnresolvedReason,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ResourceKey};
use inventory_core::record::Exclusions;

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "../test_support/reference_records.rs"]
mod reference_records;
fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    key_in("123456789012", "us-east-1", "aws::ec2::instance", id)
}

fn key_in(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, region, kind, id)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_endpoint(id)
}

fn endpoint_in<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::endpoint_with(account, region, kind, id)
}

fn verified_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    verified_edge_from(from, to, relation, EdgeSource::ReviewedRule, evidence_keys)
}

fn unverified_resolved_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    Ok(ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        target,
        to,
        evidence_keys,
    )?)
}

fn node_boundary_edges<'a>(
    nodes: &'a [ResourceKey],
) -> Result<Vec<ReferenceOutcome<'a>>, Box<dyn std::error::Error>> {
    let source = nodes.first().ok_or("node boundary source is absent")?;
    let from = Endpoint::new(
        source.account.as_str(),
        source.region.as_str(),
        source.kind.as_str(),
        source.id.as_str(),
    )?;
    static EVIDENCE: [&str; 1] = ["fanout-proof"];
    let branch_count = nodes
        .len()
        .checked_sub(2)
        .ok_or("node boundary needs source and target")?;
    let edge_count = branch_count
        .checked_add(1)
        .ok_or("node boundary edge count overflow")?;
    let mut edges = Vec::new();
    edges.try_reserve_exact(edge_count)?;
    for index in 0..branch_count {
        let branch = nodes
            .get(index + 1)
            .ok_or("node boundary branch is absent")?;
        let to = Endpoint::new(
            branch.account.as_str(),
            branch.region.as_str(),
            branch.kind.as_str(),
            branch.id.as_str(),
        )?;
        edges.push(verified_edge_from(
            from,
            to,
            "branch",
            EdgeSource::ReviewedRule,
            &EVIDENCE,
        )?);
    }
    let target = nodes.last().ok_or("node boundary target is absent")?;
    let to = Endpoint::new(
        target.account.as_str(),
        target.region.as_str(),
        target.kind.as_str(),
        target.id.as_str(),
    )?;
    edges.push(verified_edge_from(
        from,
        to,
        "selected",
        EdgeSource::ReviewedRule,
        &EVIDENCE,
    )?);
    Ok(edges)
}

fn verified_edge_from<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let edge = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, provenance),
        target.clone(),
        to,
        evidence_keys,
    )?;
    let observations = [
        reference_records::observation_for_endpoint(from, &target)?,
        reference_records::observation_for_endpoint(to, &target)?,
    ];
    let mut endpoint_rows = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    endpoint_rows.sort_unstable_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&endpoint_rows)?;
    let (directory, file) = reference_records::committed_file(
        &endpoint_rows,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&endpoint_rows, &directory, &file)?;
    Ok(edge.revalidate(&evidence)?)
}

fn unresolved_edge<'a>(
    from: Endpoint<'a>,
    target_id: &'a str,
    relation: &'a str,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let target = Reference::new(
        &ReferenceScope::new(from.account(), from.region(), from.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        target_id,
        &[from.kind()],
    )?;
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::Model),
        target,
        evidence_keys,
    )
}

fn make_graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, inventory_assessment::maps::graph::GraphError> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence: &[],
    })
}

fn limits(
    depth: usize,
    nodes: usize,
    visits: usize,
    results: usize,
) -> Result<PathLimits, inventory_assessment::maps::path::PathError> {
    PathLimits::new(depth, nodes, MAX_PATH_EDGES, visits, results)
}

#[test]
fn graph_consumer_returns_ordered_path_with_edge_provenance_and_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let evidence_keys = ["fact-17", "fact-42"];
    let edges = [verified_edge(
        endpoint("source")?,
        endpoint("target")?,
        "depends-on",
        &evidence_keys,
    )?];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;

    let result = graph.explain_paths(&nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    let [path] = result.paths() else {
        return Err("expected one graph path".into());
    };
    assert!(result.is_complete());
    assert_eq!(path.nodes(), &[&nodes[0], &nodes[1]]);
    let [edge] = path.edges() else {
        return Err("expected one edge".into());
    };
    assert_eq!(edge.relation(), "depends-on");
    assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(edge.evidence_keys(), &evidence_keys);
    assert_eq!(edge.resolution(), ResolutionStatus::VerifiedResolved);
    Ok(())
}

#[test]
fn directed_edges_and_full_identity_prevent_fabricated_routes()
-> Result<(), Box<dyn std::error::Error>> {
    let source = key_in("123456789012", "us-east-1", "aws::ec2::instance", "shared")?;
    let other = key_in("210987654321", "us-east-1", "aws::ec2::instance", "shared")?;
    let nodes = [source.clone(), other.clone()];
    let edge = verified_edge(
        endpoint_in("123456789012", "us-east-1", "aws::ec2::instance", "shared")?,
        endpoint_in("210987654321", "us-east-1", "aws::ec2::instance", "shared")?,
        "cross-account",
        &["cross-account-proof"],
    )?;
    let edges = [edge];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;

    let forward = graph.explain_paths(&source, &other, PathLimits::DEFAULT)?;
    assert_eq!(forward.paths().len(), 1);
    let reverse = graph.explain_paths(&other, &source, PathLimits::DEFAULT)?;
    assert!(matches!(reverse, PathSearch::NoKnownPath { .. }));
    assert!(reverse.paths().is_empty());
    assert!(reverse.is_complete());
    Ok(())
}

#[test]
fn missing_selected_endpoints_are_distinguished() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("present")?];
    let graph = make_graph(&nodes, &[], SnapshotCoverage::Complete)?;
    assert_eq!(
        graph.explain_paths(&key("missing-source")?, &nodes[0], PathLimits::DEFAULT),
        Err(inventory_assessment::maps::path::PathError::SourceMissing),
    );
    assert_eq!(
        graph.explain_paths(&nodes[0], &key("missing-target")?, PathLimits::DEFAULT),
        Err(inventory_assessment::maps::path::PathError::TargetMissing),
    );
    Ok(())
}

#[test]
fn cycles_are_skipped_and_multiple_routes_are_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [
        key("source")?,
        key("middle-a")?,
        key("middle-b")?,
        key("target")?,
    ];
    let rows = [
        verified_edge_from(
            endpoint("source")?,
            endpoint("middle-a")?,
            "branch-a",
            EdgeSource::ReviewedRule,
            &["branch-a-proof"],
        )?,
        verified_edge_from(
            endpoint("middle-a")?,
            endpoint("target")?,
            "finish-a",
            EdgeSource::Model,
            &["finish-a-proof"],
        )?,
        verified_edge_from(
            endpoint("source")?,
            endpoint("middle-b")?,
            "branch-b",
            EdgeSource::InferredExact,
            &["branch-b-proof"],
        )?,
        verified_edge_from(
            endpoint("middle-b")?,
            endpoint("target")?,
            "finish-b",
            EdgeSource::ReviewedRule,
            &["finish-b-proof"],
        )?,
        verified_edge_from(
            endpoint("middle-a")?,
            endpoint("source")?,
            "cycle",
            EdgeSource::Model,
            &["cycle-proof"],
        )?,
    ];
    let reversed = [
        rows[4].clone(),
        rows[3].clone(),
        rows[2].clone(),
        rows[1].clone(),
        rows[0].clone(),
    ];
    let forward_graph = make_graph(&nodes, &rows, SnapshotCoverage::Complete)?;
    let reverse_graph = make_graph(&nodes, &reversed, SnapshotCoverage::Complete)?;
    let bounded = limits(2, 4, 32, 4)?;
    let forward = forward_graph.explain_paths(&nodes[0], &nodes[3], bounded)?;
    let reverse = reverse_graph.explain_paths(&nodes[0], &nodes[3], bounded)?;

    assert_eq!(forward, reverse);
    assert_eq!(forward.paths().len(), 2);
    let route_nodes: Vec<Vec<&ResourceKey>> = forward
        .paths()
        .iter()
        .map(|path| path.nodes().to_vec())
        .collect();
    assert_eq!(
        route_nodes,
        [
            vec![&nodes[0], &nodes[1], &nodes[3]],
            vec![&nodes[0], &nodes[2], &nodes[3]],
        ],
    );
    let routes: Vec<Vec<&str>> = forward
        .paths()
        .iter()
        .map(|path| path.edges().iter().map(|edge| edge.relation()).collect())
        .collect();
    assert_eq!(
        routes,
        [vec!["branch-a", "finish-a"], vec!["branch-b", "finish-b"]]
    );
    let hop_evidence: Vec<Vec<&str>> = forward
        .paths()
        .iter()
        .map(|path| {
            path.edges()
                .iter()
                .map(|edge| edge.evidence_keys()[0])
                .collect()
        })
        .collect();
    assert_eq!(
        hop_evidence,
        [
            vec!["branch-a-proof", "finish-a-proof"],
            vec!["branch-b-proof", "finish-b-proof"]
        ]
    );
    let hop_sources: Vec<Vec<EdgeSource>> = forward
        .paths()
        .iter()
        .map(|path| path.edges().iter().map(|edge| edge.provenance()).collect())
        .collect();
    assert_eq!(
        hop_sources,
        [
            vec![EdgeSource::ReviewedRule, EdgeSource::Model],
            vec![EdgeSource::InferredExact, EdgeSource::ReviewedRule]
        ]
    );
    assert!(
        forward
            .paths()
            .iter()
            .flat_map(|path| path.edges())
            .all(|edge| edge.resolution() == ResolutionStatus::VerifiedResolved)
    );
    for path in forward.paths() {
        assert_eq!(path.nodes().len(), path.edges().len() + 1);
        for (edge_index, edge) in path.edges().iter().enumerate() {
            let source = path
                .nodes()
                .get(edge_index)
                .ok_or("path source is absent")?;
            let target_index = edge_index
                .checked_add(1)
                .ok_or("path edge index overflow")?;
            let target = path
                .nodes()
                .get(target_index)
                .ok_or("path target is absent")?;
            assert_eq!(edge.from().resource_key()?, (**source).clone());
            let inventory_assessment::snapshot::s05::Resolution::Resolved(endpoint) =
                edge.claimed_resolution()
            else {
                return Err("path contains an unresolved edge".into());
            };
            assert_eq!((*endpoint).resource_key()?, (**target).clone());
        }
    }
    Ok(())
}

#[test]
fn disconnected_complete_and_incomplete_graphs_are_distinguished()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let complete = make_graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let no_path = complete.explain_paths(&nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    assert!(matches!(no_path, PathSearch::NoKnownPath { .. }));
    assert!(no_path.is_complete());

    let partial = make_graph(&nodes, &[], SnapshotCoverage::Partial)?;
    let unknown = partial.explain_paths(&nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    assert!(matches!(unknown, PathSearch::Unknown { .. }));
    assert!(!unknown.is_complete());
    Ok(())
}

#[test]
fn unverified_resolved_claim_remains_unknown_through_report_consumer()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let evidence = ["unverified-edge-evidence"];
    let edges = [unverified_resolved_edge(
        endpoint("source")?,
        endpoint("target")?,
        "references",
        &evidence,
    )?];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let report = inventory_assessment::maps::path_report::PathReport::from_snapshot(
        &input,
        inventory_assessment::maps::path_report::SelectedPathEndpoints::new(&nodes[0], &nodes[1]),
        PathLimits::DEFAULT,
    )?;
    assert!(matches!(report.result(), PathSearch::Unknown { .. }));
    assert!(!report.has_known_path());
    assert!(report.paths().is_empty());
    assert!(!report.is_complete());
    let [step] = report.unresolved() else {
        return Err("unverified resolved edge was not explained".into());
    };
    assert_eq!(step.reason(), UnresolvedReason::UnverifiedClaim);
    assert_eq!(step.edge().relation(), "references");
    assert_eq!(step.edge().evidence_keys(), &evidence);
    assert!(step.known_prefix().edges().is_empty());
    assert_eq!(step.known_prefix().nodes(), &[&nodes[0]]);
    Ok(())
}

#[test]
fn complete_coverage_with_unresolved_claim_remains_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let edges = [unresolved_edge(
        endpoint("source")?,
        "outside",
        "references",
        &["unresolved-evidence"],
    )?];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let result = graph.explain_paths(&nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    assert!(matches!(result, PathSearch::Unknown { .. }));
    assert!(!result.is_complete());
    assert_eq!(result.unresolved().len(), 1);
    let target = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        "outside",
        &["aws::ec2::instance", "aws::lambda::function"],
    )?;
    let ambiguous = ReferenceOutcome::ambiguous(
        endpoint("source")?,
        &ReferenceRelation::new("references", EdgeSource::Model),
        target,
        &[
            endpoint("outside")?,
            endpoint_in(
                "123456789012",
                "us-east-1",
                "aws::lambda::function",
                "outside",
            )?,
        ],
        &["ambiguous-evidence"],
    )?;
    let ambiguous_edges = [ambiguous];
    let ambiguous_graph = make_graph(&nodes, &ambiguous_edges, SnapshotCoverage::Complete)?;
    let ambiguous_result =
        ambiguous_graph.explain_paths(&nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    assert!(matches!(ambiguous_result, PathSearch::Unknown { .. }));
    assert_eq!(
        ambiguous_result.unresolved()[0].reason(),
        UnresolvedReason::UnverifiedClaim
    );
    Ok(())
}

#[test]
fn verified_ambiguous_claim_remains_unknown() -> Result<(), Box<dyn std::error::Error>> {
    let source = endpoint("source")?;
    let candidate_a = endpoint("candidate-a")?;
    let target_endpoint = endpoint("target")?;
    let target = Reference::new(
        &ReferenceScope::new(source.account(), source.region(), source.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        "ambiguous-value",
        &[source.kind()],
    )?;
    let candidates = [candidate_a, target_endpoint];
    let ambiguous = ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        target.clone(),
        &candidates,
        &["ambiguous-evidence"],
    )?;
    let source_record = reference_records::record_for_term(
        RelationTargetMode::SelectedFields,
        &[101],
        "source-is-not-a-candidate",
    )?;
    let source_observation = Observation::new(
        source.resource_key()?,
        source_record,
        &Exclusions::none(),
        None,
    )?;
    let observations = [
        source_observation,
        reference_records::observation_for_endpoint(candidate_a, &target)?,
        reference_records::observation_for_endpoint(target_endpoint, &target)?,
    ];
    let mut endpoint_rows = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    endpoint_rows.sort_unstable_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&endpoint_rows)?;
    let (directory, file) = reference_records::committed_file(
        &endpoint_rows,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&endpoint_rows, &directory, &file)?;
    let edge = ambiguous.revalidate(&evidence)?;
    assert_eq!(edge.resolution(), ResolutionStatus::VerifiedAmbiguous);

    let nodes = [key("candidate-a")?, key("source")?, key("target")?];
    let edges = [edge];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let result = graph.explain_paths(&nodes[1], &nodes[0], PathLimits::DEFAULT)?;
    assert!(matches!(result, PathSearch::Unknown { .. }));
    assert_eq!(
        result.unresolved()[0].reason(),
        UnresolvedReason::AmbiguousClaim
    );
    Ok(())
}

#[test]
fn unresolved_claim_is_explained_without_becoming_a_path() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("source")?, key("target")?];
    let evidence = ["unresolved-fact"];
    let edges = [unresolved_edge(
        endpoint("source")?,
        "unobserved-outside",
        "references",
        &evidence,
    )?];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Partial)?;
    let result = graph.explain_paths(&nodes[0], &nodes[1], PathLimits::DEFAULT)?;

    assert!(matches!(result, PathSearch::Unknown { .. }));
    assert!(result.paths().is_empty());
    let [step] = result.unresolved() else {
        return Err("expected unresolved step".into());
    };
    assert_eq!(step.source(), &nodes[0]);
    assert_eq!(step.reason(), UnresolvedReason::UnresolvedClaim);
    assert_eq!(step.edge().relation(), "references");
    assert_eq!(step.edge().evidence_keys(), &evidence);
    assert_eq!(step.known_prefix().nodes(), &[&nodes[0]]);
    Ok(())
}

#[test]
fn partial_snapshot_publishes_known_path_and_recovers_omitted_target()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("middle")?, key("target")?];
    let omitted = key("omitted")?;
    let known_evidence = ["known-path-evidence"];
    let missing_evidence = ["omitted-target-evidence"];
    let known_edges = [
        verified_edge(
            endpoint("source")?,
            endpoint("middle")?,
            "depends-on",
            &known_evidence,
        )?,
        verified_edge(
            endpoint("middle")?,
            endpoint("target")?,
            "connects",
            &known_evidence,
        )?,
    ];
    let partial_edges = [
        known_edges[0].clone(),
        known_edges[1].clone(),
        unverified_resolved_edge(
            endpoint("source")?,
            endpoint("omitted")?,
            "references",
            &missing_evidence,
        )?,
    ];
    let mut publication = inventory_assessment::maps::path_report::PathReportPublication::default();
    let selected = inventory_assessment::maps::path_report::SelectedPathEndpoints::new(
        nodes.first().ok_or("source is absent")?,
        nodes.get(2).ok_or("target is absent")?,
    );
    let partial = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &partial_edges,
        evidence: &[],
    };
    publication.replace(&partial, selected, PathLimits::DEFAULT)?;
    let partial_report = publication
        .get()
        .ok_or("partial path report was not published")?;
    assert!(matches!(partial_report.result(), PathSearch::Paths { .. }));
    assert!(partial_report.has_known_path());
    assert_eq!(partial_report.coverage(), SnapshotCoverage::Partial);
    assert!(!partial_report.is_complete());
    assert_eq!(partial_report.truncation(), None);
    let [known_path] = partial_report.paths() else {
        return Err("partial report lost its known path".into());
    };
    assert_eq!(known_path.nodes(), &[&nodes[0], &nodes[1], &nodes[2]]);
    assert_eq!(known_path.edges()[0].relation(), "depends-on");
    assert_eq!(known_path.edges()[0].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(known_path.edges()[0].evidence_keys(), &known_evidence);
    assert_eq!(known_path.edges()[1].relation(), "connects");
    assert_eq!(known_path.edges()[1].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(known_path.edges()[1].evidence_keys(), &known_evidence);
    let [unresolved] = partial_report.unresolved() else {
        return Err("partial report lost its omitted-target explanation".into());
    };
    assert_eq!(unresolved.reason(), UnresolvedReason::UnverifiedClaim);
    assert_eq!(unresolved.edge().relation(), "references");
    assert_eq!(unresolved.edge().target().value(), "omitted");
    assert_eq!(unresolved.edge().provenance(), EdgeSource::ReviewedRule);
    assert_eq!(unresolved.edge().evidence_keys(), &missing_evidence);

    let rejected_edges = [unresolved_edge(
        endpoint("source")?,
        "omitted",
        "references",
        &missing_evidence,
    )?];
    let rejected = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &rejected_edges,
        evidence: &[],
    };
    publication.replace(&rejected, selected, PathLimits::DEFAULT)?;
    let rejected_report = publication
        .get()
        .ok_or("rejected path report was not published")?;
    assert!(matches!(
        rejected_report.result(),
        PathSearch::Unknown { .. }
    ));
    assert!(!rejected_report.has_known_path());
    assert!(rejected_report.paths().is_empty());
    assert!(!rejected_report.is_complete());
    let [rejected_step] = rejected_report.unresolved() else {
        return Err("rejected replay lost unresolved evidence".into());
    };
    assert_eq!(rejected_step.reason(), UnresolvedReason::UnresolvedClaim);
    assert_eq!(rejected_step.edge().evidence_keys(), &missing_evidence);

    let recovered_nodes = [
        nodes[0].clone(),
        nodes[1].clone(),
        nodes[2].clone(),
        omitted,
    ];
    let recovered_edges = [
        known_edges[0].clone(),
        known_edges[1].clone(),
        verified_edge(
            endpoint("source")?,
            endpoint("omitted")?,
            "references",
            &missing_evidence,
        )?,
        verified_edge(
            endpoint("omitted")?,
            endpoint("target")?,
            "connects",
            &missing_evidence,
        )?,
    ];
    let recovered = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &recovered_nodes,
        edges: &recovered_edges,
        evidence: &[],
    };
    publication.replace(&recovered, selected, PathLimits::DEFAULT)?;
    let recovered_report = publication
        .get()
        .ok_or("recovered path report was not published")?;
    assert!(matches!(
        recovered_report.result(),
        PathSearch::Paths { .. }
    ));
    assert_eq!(recovered_report.paths().len(), 2);
    assert!(recovered_report.unresolved().is_empty());
    assert!(recovered_report.has_known_path());
    assert_eq!(recovered_report.coverage(), SnapshotCoverage::Complete);
    assert!(recovered_report.is_complete());
    assert_eq!(recovered_report.truncation(), None);
    Ok(())
}

#[test]
fn unresolved_hop_preserves_ordered_known_prefix_and_provenance()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("middle")?, key("target")?];
    let known_evidence = ["known-hop-proof"];
    let missing_evidence = ["unresolved-hop-proof"];
    let missing = unresolved_edge(
        endpoint("middle")?,
        "missing",
        "references",
        &missing_evidence,
    )?;
    let edges = [
        verified_edge(
            endpoint("source")?,
            endpoint("middle")?,
            "depends-on",
            &known_evidence,
        )?,
        missing,
    ];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let result = graph.explain_paths(&nodes[0], &nodes[2], PathLimits::DEFAULT)?;
    assert!(matches!(result, PathSearch::Unknown { .. }));
    let [step] = result.unresolved() else {
        return Err("expected unresolved final hop".into());
    };
    assert_eq!(step.reason(), UnresolvedReason::UnresolvedClaim);
    assert_eq!(step.known_prefix().nodes(), &[&nodes[0], &nodes[1]]);
    let [known] = step.known_prefix().edges() else {
        return Err("known path prefix missing".into());
    };
    assert_eq!(known.relation(), "depends-on");
    assert_eq!(known.evidence_keys(), &known_evidence);
    assert_eq!(step.edge().relation(), "references");
    assert_eq!(step.edge().evidence_keys(), &missing_evidence);
    Ok(())
}

#[test]
fn depth_boundaries_and_frontier_completion() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [
        key("source")?,
        key("one")?,
        key("two")?,
        key("three")?,
        key("target")?,
    ];
    let evidence = ["depth-proof"];
    let edges = [
        verified_edge(endpoint("source")?, endpoint("one")?, "first", &evidence)?,
        verified_edge(endpoint("one")?, endpoint("two")?, "second", &evidence)?,
        verified_edge(endpoint("two")?, endpoint("three")?, "third", &evidence)?,
        verified_edge(endpoint("three")?, endpoint("target")?, "fourth", &evidence)?,
    ];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let exact = graph.explain_paths(&nodes[0], &nodes[3], limits(3, 5, 4, 1)?)?;
    assert_eq!(exact.paths().len(), 1);
    assert_eq!(exact.paths()[0].edges().len(), 3);
    let depth_truncated = graph.explain_paths(&nodes[0], &nodes[4], limits(3, 5, 4, 1)?)?;
    assert!(matches!(
        depth_truncated,
        PathSearch::Truncated {
            bound: PathBound::Depth,
            ..
        }
    ));
    assert!(!depth_truncated.is_complete());
    let beyond_cap = graph.explain_paths(&nodes[0], &nodes[4], limits(2, 5, 4, 1)?)?;
    assert!(matches!(
        beyond_cap,
        PathSearch::Truncated {
            bound: PathBound::Depth,
            ..
        }
    ));
    assert!(!beyond_cap.is_complete());
    let irrelevant_branch = [verified_edge(
        endpoint("two")?,
        endpoint("side")?,
        "not-a-route",
        &evidence,
    )?];
    let target_branch_nodes = [
        key("source")?,
        key("one")?,
        key("two")?,
        key("target")?,
        key("side")?,
    ];
    let target_branch_edges = [
        verified_edge(endpoint("source")?, endpoint("one")?, "first", &evidence)?,
        verified_edge(endpoint("one")?, endpoint("two")?, "second", &evidence)?,
        irrelevant_branch[0].clone(),
    ];
    let target_branch_graph = make_graph(
        &target_branch_nodes,
        &target_branch_edges,
        SnapshotCoverage::Complete,
    )?;
    let under_cap = target_branch_graph.explain_paths(
        &target_branch_nodes[0],
        &target_branch_nodes[3],
        limits(2, 4, 3, 1)?,
    )?;
    assert!(matches!(under_cap, PathSearch::NoKnownPath { .. }));
    assert!(under_cap.is_complete());
    Ok(())
}

#[test]
fn result_count_caps_are_explicit() -> Result<(), Box<dyn std::error::Error>> {
    let evidence = ["result-cap-proof"];
    let bypass_nodes = [key("source")?, key("side")?, key("target")?];
    let bypass_edges = [
        verified_edge(
            endpoint("source")?,
            endpoint("target")?,
            "target-shortcut-a",
            &evidence,
        )?,
        verified_edge(
            endpoint("source")?,
            endpoint("target")?,
            "target-shortcut-b",
            &evidence,
        )?,
        verified_edge(
            endpoint("source")?,
            endpoint("side")?,
            "zz-side-branch",
            &evidence,
        )?,
    ];
    let bypass_graph = make_graph(&bypass_nodes, &bypass_edges, SnapshotCoverage::Complete)?;
    let report = inventory_assessment::maps::path_report::PathReport::from_snapshot(
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &bypass_nodes,
            edges: &bypass_edges,
            evidence: &[],
        },
        inventory_assessment::maps::path_report::SelectedPathEndpoints::new(
            &bypass_nodes[0],
            &bypass_nodes[2],
        ),
        limits(1, 3, 5, 1)?,
    )?;
    assert!(matches!(
        report.result(),
        PathSearch::Truncated {
            bound: PathBound::Results,
            ..
        }
    ));
    let result_limit =
        bypass_graph.explain_paths(&bypass_nodes[0], &bypass_nodes[2], limits(1, 3, 5, 1)?)?;
    assert!(matches!(
        result_limit,
        PathSearch::Truncated {
            bound: PathBound::Results,
            ..
        }
    ));

    let fifteen_edges = vec![bypass_edges[0].clone(); MAX_PATH_RESULTS - 1];
    let fifteen_graph = make_graph(&bypass_nodes, &fifteen_edges, SnapshotCoverage::Complete)?;
    let fifteen = fifteen_graph.explain_paths(
        &bypass_nodes[0],
        &bypass_nodes[2],
        limits(1, 2, MAX_PATH_RESULTS - 1, MAX_PATH_RESULTS)?,
    )?;
    assert!(matches!(fifteen, PathSearch::Paths { .. }));
    assert_eq!(fifteen.paths().len(), MAX_PATH_RESULTS - 1);
    assert!(fifteen.is_complete());

    let sixteen_edges = vec![bypass_edges[0].clone(); MAX_PATH_RESULTS];
    let sixteen_graph = make_graph(&bypass_nodes, &sixteen_edges, SnapshotCoverage::Complete)?;
    let sixteen = sixteen_graph.explain_paths(
        &bypass_nodes[0],
        &bypass_nodes[2],
        limits(1, 2, MAX_PATH_RESULTS, MAX_PATH_RESULTS)?,
    )?;
    assert!(matches!(sixteen, PathSearch::Paths { .. }));
    assert_eq!(sixteen.paths().len(), MAX_PATH_RESULTS);
    assert!(sixteen.is_complete());
    let seventeen_edges = vec![bypass_edges[0].clone(); MAX_PATH_RESULTS + 1];
    let seventeen_graph = make_graph(&bypass_nodes, &seventeen_edges, SnapshotCoverage::Complete)?;
    let seventeen = seventeen_graph.explain_paths(
        &bypass_nodes[0],
        &bypass_nodes[2],
        limits(1, 2, MAX_PATH_RESULTS + 1, MAX_PATH_RESULTS)?,
    )?;
    assert!(matches!(
        seventeen,
        PathSearch::Truncated {
            bound: PathBound::Results,
            ..
        }
    ));
    assert_eq!(seventeen.paths().len(), MAX_PATH_RESULTS);
    assert!(!seventeen.is_complete());
    Ok(())
}

#[test]
fn node_visit_work_limits_are_explicit() -> Result<(), Box<dyn std::error::Error>> {
    let evidence = ["node-cap-proof"];
    let direct_nodes = [key("source")?, key("target")?];
    let direct_edges = [verified_edge(
        endpoint("source")?,
        endpoint("target")?,
        "direct",
        &evidence,
    )?];
    let direct_graph = make_graph(&direct_nodes, &direct_edges, SnapshotCoverage::Complete)?;
    let visits =
        direct_graph.explain_paths(&direct_nodes[0], &direct_nodes[1], limits(1, 2, 0, 1)?)?;
    assert!(matches!(
        visits,
        PathSearch::Truncated {
            bound: PathBound::Visits,
            ..
        }
    ));
    let nodes_cap =
        direct_graph.explain_paths(&direct_nodes[0], &direct_nodes[1], limits(1, 1, 1, 1)?)?;
    assert!(matches!(
        nodes_cap,
        PathSearch::Truncated {
            bound: PathBound::Nodes,
            ..
        }
    ));
    let node_exact =
        direct_graph.explain_paths(&direct_nodes[0], &direct_nodes[1], limits(1, 2, 1, 1)?)?;
    assert!(matches!(node_exact, PathSearch::Paths { .. }));
    let chain_nodes = [
        key("chain-source")?,
        key("chain-middle")?,
        key("chain-target")?,
    ];
    let chain_edges = [
        verified_edge(
            endpoint("chain-source")?,
            endpoint("chain-middle")?,
            "first",
            &["visit-proof"],
        )?,
        verified_edge(
            endpoint("chain-middle")?,
            endpoint("chain-target")?,
            "second",
            &["visit-proof"],
        )?,
    ];
    let chain_graph = make_graph(&chain_nodes, &chain_edges, SnapshotCoverage::Complete)?;
    let exact_visits =
        chain_graph.explain_paths(&chain_nodes[0], &chain_nodes[2], limits(2, 3, 2, 1)?)?;
    assert!(matches!(exact_visits, PathSearch::Paths { .. }));
    assert!(exact_visits.is_complete());
    let one_short =
        chain_graph.explain_paths(&chain_nodes[0], &chain_nodes[2], limits(2, 3, 1, 1)?)?;
    assert!(matches!(
        one_short,
        PathSearch::Truncated {
            bound: PathBound::Visits,
            ..
        }
    ));
    assert!(!one_short.is_complete());
    let paths_cap =
        direct_graph.explain_paths(&direct_nodes[0], &direct_nodes[1], limits(1, 2, 1, 0)?)?;
    assert!(matches!(
        paths_cap,
        PathSearch::Truncated {
            bound: PathBound::Results,
            ..
        }
    ));
    assert!(paths_cap.paths().is_empty());
    let nodes_cap_zero =
        direct_graph.explain_paths(&direct_nodes[0], &direct_nodes[1], limits(1, 0, 1, 1)?)?;
    assert!(matches!(
        nodes_cap_zero,
        PathSearch::Truncated {
            bound: PathBound::Nodes,
            ..
        }
    ));
    Ok(())
}

#[test]
fn sparse_node_count_does_not_consume_search_work() -> Result<(), Box<dyn std::error::Error>> {
    let evidence = ["sparse-proof"];
    let sparse_nodes: Vec<ResourceKey> = (0..MAX_PATH_NODES + 1)
        .map(|index| key(&format!("sparse-{index:04}")))
        .collect::<Result<_, _>>()?;
    let sparse_edges = [verified_edge(
        endpoint("sparse-0000")?,
        endpoint("sparse-0001")?,
        "direct",
        &evidence,
    )?];
    let sparse_graph = make_graph(&sparse_nodes, &sparse_edges, SnapshotCoverage::Complete)?;
    let sparse_route =
        sparse_graph.explain_paths(&sparse_nodes[0], &sparse_nodes[1], limits(1, 2, 1, 1)?)?;
    assert!(matches!(sparse_route, PathSearch::Paths { .. }));
    assert!(sparse_route.is_complete());
    Ok(())
}

fn node_boundary_fixture(
    visited_count: usize,
) -> Result<Vec<ResourceKey>, Box<dyn std::error::Error>> {
    let branch_count = visited_count
        .checked_sub(2)
        .ok_or("node boundary needs at least two nodes")?;
    let mut nodes = Vec::new();
    nodes.try_reserve_exact(visited_count)?;
    nodes.push(key("a-source")?);
    for index in 0..branch_count {
        nodes.push(key(&format!("b-branch-{index:04}"))?);
    }
    nodes.push(key("zz-final")?);
    Ok(nodes)
}

fn assert_visited_node_boundary(
    visited_count: usize,
    should_truncate: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let nodes = node_boundary_fixture(visited_count)?;
    let edges = node_boundary_edges(&nodes)?;
    let source = nodes.first().ok_or("node boundary source is absent")?;
    let target = nodes.last().ok_or("node boundary target is absent")?;
    assert!(edges.len() < MAX_PATH_EDGES);
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    assert_eq!(graph.nodes().len(), visited_count);
    assert_eq!(graph.edges().len(), edges.len());
    assert_eq!(
        graph.edges().last().map(|edge| edge.target().value()),
        Some("zz-final")
    );
    let search_limits = PathLimits::new(
        MAX_PATH_DEPTH,
        MAX_PATH_NODES,
        MAX_PATH_EDGES,
        MAX_PATH_VISITS,
        MAX_PATH_RESULTS,
    )?;
    let result = graph.explain_paths(source, target, search_limits)?;
    assert_eq!(
        matches!(
            result,
            PathSearch::Truncated {
                bound: PathBound::Nodes,
                ..
            }
        ),
        should_truncate
    );
    assert_eq!(result.paths().len(), usize::from(!should_truncate));
    assert_eq!(result.is_complete(), !should_truncate);
    if !should_truncate {
        let path = result.paths().first().ok_or("expected one direct path")?;
        assert_eq!(path.edges().len(), 1);
        assert_eq!(path.nodes(), &[source, target]);
    }
    Ok(())
}

#[test]
fn distinct_visited_node_cap_accepts_limit_and_rejects_one_over()
-> Result<(), Box<dyn std::error::Error>> {
    for (visited_count, should_truncate) in [
        (MAX_PATH_NODES - 1, false),
        (MAX_PATH_NODES, false),
        (MAX_PATH_NODES + 1, true),
    ] {
        assert_visited_node_boundary(visited_count, should_truncate)?;
    }
    assert!(matches!(
        PathLimits::new(MAX_PATH_DEPTH, MAX_PATH_NODES + 1, MAX_PATH_EDGES, MAX_PATH_VISITS, MAX_PATH_RESULTS),
        Err(inventory_assessment::maps::path::PathError::InvalidLimit {
            bound: PathBound::Nodes,
            actual,
            maximum,
        }) if actual == MAX_PATH_NODES + 1 && maximum == MAX_PATH_NODES
    ));
    Ok(())
}

#[test]
fn graph_edge_admission_cap_is_distinct_from_traversal_work()
-> Result<(), Box<dyn std::error::Error>> {
    let direct_nodes = [key("source")?, key("target")?];
    let evidence = ["edge-cap-proof"];
    let direct_edges = [verified_edge(
        endpoint("source")?,
        endpoint("target")?,
        "direct",
        &evidence,
    )?];
    let exact_edge_cap = vec![direct_edges[0].clone(); MAX_PATH_EDGES];
    let exact_edge_graph = make_graph(&direct_nodes, &exact_edge_cap, SnapshotCoverage::Complete)?;
    let exact_edge_result =
        exact_edge_graph.explain_paths(&direct_nodes[0], &direct_nodes[1], PathLimits::DEFAULT)?;
    assert!(matches!(
        exact_edge_result,
        PathSearch::Truncated {
            bound: PathBound::Results,
            ..
        }
    ));
    let too_many_edges = vec![direct_edges[0].clone(); MAX_PATH_EDGES + 1];
    let edge_overflow_graph =
        make_graph(&direct_nodes, &too_many_edges, SnapshotCoverage::Complete)?;
    let edge_overflow = edge_overflow_graph.explain_paths(
        &direct_nodes[0],
        &direct_nodes[1],
        PathLimits::DEFAULT,
    )?;
    assert!(matches!(
        edge_overflow,
        PathSearch::Truncated {
            bound: PathBound::Edges,
            ..
        }
    ));
    assert!(matches!(
        PathLimits::new(MAX_PATH_DEPTH, MAX_PATH_NODES, MAX_PATH_EDGES + 1, MAX_PATH_VISITS, MAX_PATH_RESULTS),
        Err(inventory_assessment::maps::path::PathError::InvalidLimit {
            bound: PathBound::Edges,
            actual,
            maximum,
        }) if actual == MAX_PATH_EDGES + 1 && maximum == MAX_PATH_EDGES
    ));
    assert!(matches!(
        PathLimits::new(MAX_PATH_DEPTH + 1, MAX_PATH_NODES, MAX_PATH_EDGES, MAX_PATH_VISITS, MAX_PATH_RESULTS),
        Err(inventory_assessment::maps::path::PathError::InvalidLimit {
            bound: PathBound::Depth,
            actual,
            maximum,
        }) if actual == MAX_PATH_DEPTH + 1 && maximum == MAX_PATH_DEPTH
    ));
    Ok(())
}

#[test]
fn accepted_then_no_path_replay_replaces_published_result() -> Result<(), Box<dyn std::error::Error>>
{
    let nodes = [key("source")?, key("target")?];
    let evidence = ["replay-proof"];
    let accepted_edges = [verified_edge(
        endpoint("source")?,
        endpoint("target")?,
        "connects",
        &evidence,
    )?];
    let accepted = make_graph(&nodes, &accepted_edges, SnapshotCoverage::Complete)?;
    let rejected = make_graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let mut publication = PathPublication::default();

    publication.replace(&accepted, &nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    assert!(publication.get().is_some_and(PathSearch::has_known_path));
    publication.replace(&rejected, &nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    let result = publication
        .get()
        .ok_or("no-path decision was not published")?;
    assert!(matches!(result, PathSearch::NoKnownPath { .. }));
    assert!(result.paths().is_empty());
    assert!(result.is_complete());
    let accepted_target = nodes.get(1).ok_or("accepted target is absent")?;
    let failed = publication.replace(
        &accepted,
        &key("missing-source")?,
        accepted_target,
        PathLimits::DEFAULT,
    );
    assert!(failed.is_err());
    assert!(publication.get().is_none());
    publication.replace(&accepted, &nodes[0], &nodes[1], PathLimits::DEFAULT)?;
    assert!(publication.get().is_some_and(PathSearch::has_known_path));

    report_publication_failure_recovery_preserves_explanation()?;
    Ok(())
}

fn report_publication_failure_recovery_preserves_explanation()
-> Result<(), Box<dyn std::error::Error>> {
    assert_path_report_replaces_success_with_no_path()?;
    assert_path_report_clears_failed_replacements()?;
    assert_path_report_explains_adverse_recovery()?;
    Ok(())
}

fn assert_path_report_replaces_success_with_no_path() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let source = nodes.first().ok_or("report source is absent")?;
    let target = nodes.get(1).ok_or("report target is absent")?;
    let evidence = ["published-audit", "published-path"];
    let edges = [verified_edge(
        endpoint("source")?,
        endpoint("target")?,
        "connects",
        &evidence,
    )?];
    let accepted = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let disconnected = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let selected =
        inventory_assessment::maps::path_report::SelectedPathEndpoints::new(source, target);
    let mut publication = inventory_assessment::maps::path_report::PathReportPublication::default();
    publication.replace(&accepted, selected, PathLimits::DEFAULT)?;
    let report = publication
        .get()
        .ok_or("accepted path report was not published")?;
    let [path] = report.paths() else {
        return Err("accepted report did not contain exactly one path".into());
    };
    assert_eq!(path.nodes(), &[&nodes[0], &nodes[1]]);
    let [edge] = path.edges() else {
        return Err("accepted report lost edge evidence".into());
    };
    assert_eq!(edge.relation(), "connects");
    assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(edge.evidence_keys(), &evidence);

    publication.replace(&disconnected, selected, PathLimits::DEFAULT)?;
    let next_report = publication
        .get()
        .ok_or("no-path report was not published")?;
    assert!(matches!(
        next_report.result(),
        PathSearch::NoKnownPath { .. }
    ));
    assert!(next_report.paths().is_empty());
    assert!(next_report.unresolved().is_empty());
    assert!(next_report.is_complete());
    publication.replace(&accepted, selected, PathLimits::DEFAULT)?;
    assert!(
        publication
            .get()
            .is_some_and(|item_report| item_report.has_known_path())
    );
    Ok(())
}

fn assert_path_report_clears_failed_replacements() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let selected =
        inventory_assessment::maps::path_report::SelectedPathEndpoints::new(&nodes[0], &nodes[1]);
    let mut publication = inventory_assessment::maps::path_report::PathReportPublication::default();
    let accepted = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    publication.replace(&accepted, selected, PathLimits::DEFAULT)?;
    for coverage in [SnapshotCoverage::Failed, SnapshotCoverage::Unobserved] {
        let rejected = SnapshotEvidence {
            coverage,
            nodes: &nodes,
            edges: &[],
            evidence: &[],
        };
        assert!(
            publication
                .replace(&rejected, selected, PathLimits::DEFAULT)
                .is_err()
        );
        assert!(publication.get().is_none());
    }
    Ok(())
}

fn assert_path_report_explains_adverse_recovery() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("middle")?, key("target")?];
    let (source, middle, target) = (&nodes[0], &nodes[1], &nodes[2]);
    let known_evidence = ["known-hop-proof"];
    let unresolved_evidence = ["unresolved-hop-proof"];
    let edges = [
        verified_edge(
            endpoint("source")?,
            endpoint("middle")?,
            "depends-on",
            &known_evidence,
        )?,
        unresolved_edge(
            endpoint("middle")?,
            "missing",
            "references",
            &unresolved_evidence,
        )?,
    ];
    let recovery = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let selected =
        inventory_assessment::maps::path_report::SelectedPathEndpoints::new(source, target);
    let mut publication = inventory_assessment::maps::path_report::PathReportPublication::default();
    publication.replace(&recovery, selected, PathLimits::DEFAULT)?;
    let report = publication
        .get()
        .ok_or("recovered path report was not published")?;
    assert!(matches!(report.result(), PathSearch::Unknown { .. }));
    assert!(report.paths().is_empty());
    let [step] = report.unresolved() else {
        return Err("recovered report lost unresolved step".into());
    };
    assert_eq!(step.source(), middle);
    assert_eq!(step.reason(), UnresolvedReason::UnresolvedClaim);
    assert_eq!(step.known_prefix().nodes(), &[source, middle]);
    let [known] = step.known_prefix().edges() else {
        return Err("recovered report lost known prefix edge".into());
    };
    assert_eq!(known.relation(), "depends-on");
    assert_eq!(known.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(known.evidence_keys(), &known_evidence);
    assert_eq!(step.edge().relation(), "references");
    assert_eq!(step.edge().evidence_keys(), &unresolved_evidence);
    Ok(())
}

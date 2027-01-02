use super::*;
use inventory_assessment::maps::layout::Position;
use inventory_assessment::maps::scene::ExportScene;
use inventory_assessment::snapshot::s01::SectionDirectory;
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, EvidenceEdge, Reference, ReferenceRelation,
    ReferenceScope, ReferenceSection, ReferenceTerm, Resolution, ResolutionStatus,
};
use inventory_core::inventory::EdgeSource;

type PositionSignature<'a> = ((&'a str, &'a str, &'a str, &'a str), usize, usize);

#[derive(Debug, PartialEq, Eq)]
struct RouteSignature<'s, 'g> {
    from: Endpoint<'g>,
    relation: &'g str,
    provenance: EdgeSource,
    evidence_keys: &'s [&'g str],
    claimed_resolution: &'s Resolution<'g>,
    target: &'s Reference<'g>,
    components: &'s [ReferenceTerm<'g>],
    standalone_edge: Option<VerifiedEdgeSignature<'g>>,
    status: ResolutionStatus,
    source: Option<PositionSignature<'g>>,
    destination: Option<PositionSignature<'g>>,
}

#[derive(Debug, PartialEq, Eq)]
struct VerifiedEdgeSignature<'a> {
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    evidence_keys: &'a [&'a str],
}

fn verified_edge_signature<'a>(edge: EvidenceEdge<'a>) -> VerifiedEdgeSignature<'a> {
    VerifiedEdgeSignature {
        from: edge.from(),
        to: edge.to(),
        relation: edge.relation(),
        provenance: edge.provenance(),
        evidence_keys: edge.evidence_keys(),
    }
}

fn position_signature<'a>(position: &Position<'a>) -> PositionSignature<'a> {
    let node = position.node();
    (
        (
            node.account.as_str(),
            node.region.as_str(),
            node.kind.as_str(),
            node.id.as_str(),
        ),
        position.x(),
        position.y(),
    )
}

fn fixture_error(stage: &str, error: impl std::fmt::Debug) -> std::io::Error {
    std::io::Error::other(format!("{stage}: {error:?}"))
}

fn published_route_signature<'s, 'g>(scene: &'s ExportScene<'g>) -> Vec<RouteSignature<'s, 'g>> {
    scene
        .routes()
        .map(|route| {
            let edge = route.edge();
            RouteSignature {
                from: edge.from(),
                relation: edge.relation(),
                provenance: edge.provenance(),
                evidence_keys: edge.evidence_keys(),
                claimed_resolution: edge.claimed_resolution(),
                target: edge.target(),
                components: edge.target().components(),
                standalone_edge: edge.edge().map(verified_edge_signature),
                status: route.resolution(),
                source: route.source().map(position_signature),
                destination: route.destination().map(position_signature),
            }
        })
        .collect()
}

fn mixed_verified_wires() -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
    const RELATION: &str = "same-relation";
    const OTHER_RELATION: &str = "same-relation-independent";
    const EVIDENCE_KEYS: &[&str] = &["verified-evidence"];
    let from = endpoint("r-a")?;
    let to = endpoint("r-b")?;
    let target = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId,
        &[],
        "r-b",
        &["aws::ec2::instance"],
    )?;
    let standalone_wire = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(RELATION, EdgeSource::ReviewedRule),
        target.clone(),
        to,
        EVIDENCE_KEYS,
    )?
    .encode_to_vec()?;
    let mut claims = vec![
        ReferenceOutcome::resolved(
            from,
            &ReferenceRelation::new(RELATION, EdgeSource::ReviewedRule),
            target.clone(),
            to,
            EVIDENCE_KEYS,
        )?,
        ReferenceOutcome::resolved(
            from,
            &ReferenceRelation::new(OTHER_RELATION, EdgeSource::ReviewedRule),
            target,
            to,
            EVIDENCE_KEYS,
        )?,
    ];
    claims.sort_unstable_by(|left, right| left.relation().cmp(right.relation()));
    let batch = ReferenceSection::new(claims)
        .map_err(|error| fixture_error("constructing canonical two-claim wire section", error))?
        .encode_to_vec()
        .map_err(|error| fixture_error("encoding canonical two-claim wire section", error))?;
    Ok((standalone_wire, batch))
}

fn assert_mixed_route_identity<'a, 'b, 'g>(
    standalone_routes: &[RouteSignature<'a, 'g>],
    batch_routes: &[RouteSignature<'b, 'g>],
) -> Result<(), Box<dyn std::error::Error>> {
    let standalone_route = standalone_routes
        .first()
        .ok_or("standalone route is missing")?;
    let grant_route = batch_routes
        .iter()
        .find(|route| {
            route.from == standalone_route.from && route.relation == standalone_route.relation
        })
        .ok_or("grant-backed route is missing")?;
    assert!(standalone_route.standalone_edge.is_some());
    assert!(grant_route.standalone_edge.is_none());
    assert_eq!(standalone_route.from, grant_route.from);
    assert_eq!(standalone_route.relation, grant_route.relation);
    assert_eq!(standalone_route.provenance, grant_route.provenance);
    assert_eq!(standalone_route.evidence_keys, grant_route.evidence_keys);
    assert_eq!(standalone_route.target, grant_route.target);
    assert_eq!(standalone_route.components, grant_route.components);
    assert_eq!(standalone_route.status, ResolutionStatus::VerifiedResolved);
    assert_eq!(grant_route.status, ResolutionStatus::VerifiedResolved);
    assert_eq!(
        standalone_route.claimed_resolution,
        grant_route.claimed_resolution
    );
    assert_eq!(standalone_route.destination, grant_route.destination);
    let edge = standalone_route
        .standalone_edge
        .as_ref()
        .ok_or("standalone edge projection disappeared")?;
    assert_eq!(edge.from, endpoint("r-a")?);
    assert_eq!(edge.to, endpoint("r-b")?);
    assert_eq!(edge.relation, "same-relation");
    assert_eq!(edge.provenance, EdgeSource::ReviewedRule);
    assert_eq!(edge.evidence_keys, &["verified-evidence"]);
    Ok(())
}

fn assert_mixed_route_results(
    nodes: &[ResourceKey],
    standalone_wire: &[u8],
    batch_wire: &[u8],
    evidence_rows: &[EndpointEvidence<'_>],
    directory: &SectionDirectory,
    file: &[u8],
    granted: &EndpointEvidenceSet<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ungranted = EndpointEvidenceSet::new(evidence_rows, directory, file)
        .map_err(|error| std::io::Error::other(format!("loading ungranted evidence: {error:?}")))?;
    let standalone = ReferenceOutcome::decode_with_evidence(standalone_wire, &ungranted)
        .map_err(|error| fixture_error("verifying standalone claim", error))?;
    let batch = ReferenceSection::decode_with_evidence(batch_wire, granted)
        .map_err(|error| fixture_error("revalidating canonical-order grant claim batch", error))?;
    let permuted_claims = batch
        .entries()
        .iter()
        .rev()
        .map(|claim| {
            let Resolution::Resolved(endpoint) = claim.claimed_resolution() else {
                return Err(inventory_assessment::snapshot::s05::CodecError::Resolution);
            };
            ReferenceOutcome::resolved(
                claim.from(),
                &ReferenceRelation::new(claim.relation(), claim.provenance()),
                claim.target().clone(),
                *endpoint,
                claim.evidence_keys(),
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| fixture_error("reconstructing reversed grant claim order", error))?;
    let permuted_batch = ReferenceSection::new(permuted_claims)
        .map_err(|error| fixture_error("constructing reversed grant claim batch", error))?
        .revalidate(granted)
        .map_err(|error| fixture_error("revalidating reversed grant claim batch", error))?;
    let standalone_edges = std::slice::from_ref(&standalone);
    let standalone_evidence =
        snapshot_evidence(nodes, standalone_edges, SnapshotCoverage::Complete);
    let batch_evidence = snapshot_evidence(nodes, batch.entries(), SnapshotCoverage::Complete);
    let permuted_evidence =
        snapshot_evidence(nodes, permuted_batch.entries(), SnapshotCoverage::Complete);
    let standalone_graph =
        inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&standalone_evidence)
            .map_err(|error| {
                std::io::Error::other(format!("building standalone graph: {error:?}"))
            })?;
    let batch_graph = inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(
        &batch_evidence,
    )
    .map_err(|error| std::io::Error::other(format!("building canonical grant graph: {error:?}")))?;
    let permuted_graph =
        inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&permuted_evidence)
            .map_err(|error| {
                std::io::Error::other(format!("building reversed grant graph: {error:?}"))
            })?;
    let standalone_scene = prepare_scene(&standalone_graph)
        .map_err(|error| std::io::Error::other(format!("preparing standalone scene: {error:?}")))?;
    let batch_scene = prepare_scene(&batch_graph).map_err(|error| {
        std::io::Error::other(format!("preparing grant-backed scene: {error:?}"))
    })?;
    let permuted_scene = prepare_scene(&permuted_graph).map_err(|error| {
        std::io::Error::other(format!("preparing reversed grant scene: {error:?}"))
    })?;
    let standalone_routes = published_route_signature(&standalone_scene);
    let batch_routes = published_route_signature(&batch_scene);
    assert_eq!(standalone_routes.len(), 1);
    assert_eq!(batch_routes.len(), 2);
    assert_eq!(batch_routes, published_route_signature(&permuted_scene));
    assert_mixed_route_identity(&standalone_routes, &batch_routes)
}

#[test]
fn standalone_edge_projection_stays_associated_across_mixed_route_permutations()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-b")?, key("r-a")?];
    let from = endpoint("r-a")?;
    let to = endpoint("r-b")?;
    let target = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId,
        &[],
        "r-b",
        &["aws::ec2::instance"],
    )?;
    let observations = [
        edge_verification_fixtures::observation_for_endpoint(from, &target)?,
        edge_verification_fixtures::observation_for_endpoint(to, &target)?,
    ];
    let evidence_rows = observations
        .each_ref()
        .map(|observation| edge_verification_fixtures::endpoint_evidence(observation, &[]));
    let (directory, file) = edge_verification_fixtures::legacy_snapshot(&evidence_rows, 0, &[])?;
    let mut grants = [
        edge_verification_fixtures::wildcard_grant(
            from,
            "same-relation",
            EdgeSource::ReviewedRule,
            &target,
        )?,
        edge_verification_fixtures::wildcard_grant(
            from,
            "same-relation-independent",
            EdgeSource::ReviewedRule,
            &target,
        )?,
    ];
    grants.sort_unstable_by_key(|grant| grant.key);
    let first_grant = grants.first().ok_or("missing first grant fixture")?;
    let second_grant = grants.get(1).ok_or("missing second grant fixture")?;
    assert!(first_grant.key < second_grant.key);
    let records = edge_verification_fixtures::committed(&evidence_rows, &grants)
        .map_err(|error| fixture_error("committing both grant fixtures", error))?;
    let granted = records
        .evidence(&evidence_rows)
        .map_err(|error| fixture_error("loading both authorized grants", error))?;
    let (standalone_wire, batch_wire) = mixed_verified_wires()?;
    assert_mixed_route_results(
        &nodes,
        &standalone_wire,
        &batch_wire,
        &evidence_rows,
        &directory,
        &file,
        &granted,
    )?;
    Ok(())
}

#[test]
fn unresolved_routes_keep_distinct_targets_across_permuted_published_scenes()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-c")?, key("r-b")?, key("r-a")?];
    let permuted_nodes = [nodes[2].clone(), nodes[0].clone(), nodes[1].clone()];
    let base_target = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields,
        &[2, 4],
        "same-target",
        &["aws::ec2::instance"],
    )?;
    let target_b = base_target
        .clone()
        .with_components(vec![ReferenceTerm::new(
            inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields,
            &[4],
            "namespace-b",
        )?])?;
    let target_a = base_target.with_components(vec![ReferenceTerm::new(
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields,
        &[4],
        "namespace-a",
    )?])?;
    let first_edges = [
        ReferenceOutcome::unresolved(
            endpoint("r-a")?,
            &ReferenceRelation::new("links", EdgeSource::Model),
            target_b,
            &["instance-id"],
        )?,
        ReferenceOutcome::unresolved(
            endpoint("r-a")?,
            &ReferenceRelation::new("links", EdgeSource::Model),
            target_a,
            &["instance-id"],
        )?,
    ];
    let edges = [first_edges[0].clone(), first_edges[1].clone()];
    let permuted_edges = [edges[1].clone(), edges[0].clone()];
    let evidence_one = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let evidence_two =
        snapshot_evidence(&permuted_nodes, &permuted_edges, SnapshotCoverage::Complete);
    let mut first_publication = GraphPublication::default();
    let mut second_publication = GraphPublication::default();
    first_publication.replace(&evidence_one)?;
    second_publication.replace(&evidence_two)?;
    let first_scene = prepare_published_scene(&first_publication)?
        .ok_or("first accepted publication produced no scene")?;
    let second_scene = prepare_published_scene(&second_publication)?
        .ok_or("permuted accepted publication produced no scene")?;
    let first = published_route_signature(&first_scene);
    assert_eq!(first, published_route_signature(&second_scene));
    assert_eq!(first.len(), 2);
    assert!(
        first
            .iter()
            .all(|route| route.status == ResolutionStatus::Unresolved)
    );
    assert!(first.iter().all(|route| route.destination.is_none()));
    let first_route = first.first().ok_or("missing first compound route")?;
    let second_route = first.get(1).ok_or("missing second compound route")?;
    assert_eq!(first_route.from, second_route.from);
    assert_eq!(first_route.relation, second_route.relation);
    assert_eq!(first_route.provenance, second_route.provenance);
    assert_eq!(first_route.evidence_keys, second_route.evidence_keys);
    assert_eq!(first_route.target.account(), second_route.target.account());
    assert_eq!(first_route.target.region(), second_route.target.region());
    assert_eq!(first_route.target.kind(), second_route.target.kind());
    assert_eq!(first_route.target.mode(), second_route.target.mode());
    assert_eq!(first_route.target.path(), second_route.target.path());
    assert_eq!(first_route.target.value(), second_route.target.value());
    assert_eq!(
        first_route.target.candidate_kinds(),
        second_route.target.candidate_kinds()
    );
    assert_ne!(first_route.components, second_route.components);
    Ok(())
}

#[test]
fn layout_bytes_match_after_node_and_edge_permutations_and_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r-c")?, key("r-a")?, key("r-b")?];
    let permuted_nodes = [nodes[1].clone(), nodes[2].clone(), nodes[0].clone()];
    let edges = [edge("r-a", "r-b", "links")?, edge("r-b", "r-c", "links")?];
    let permuted_edges = [edges[1].clone(), edges[0].clone()];

    let evidence_one = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let evidence_two =
        snapshot_evidence(&permuted_nodes, &permuted_edges, SnapshotCoverage::Complete);
    let first = layout(&evidence_one)?;
    let second = layout(&evidence_two)?;
    let replay = layout(&evidence_one)?;

    let expected = positions_bytes(&first)?;
    assert_eq!(expected, positions_bytes(&second)?);
    assert_eq!(expected, positions_bytes(&replay)?);
    let first_graph =
        inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&evidence_one)?;
    let second_graph =
        inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&evidence_two)?;
    let first_scene = prepare_scene(&first_graph)?;
    let second_scene = prepare_scene(&second_graph)?;
    assert_eq!(expected, positions_bytes(first_scene.layout())?);
    assert_eq!(expected, positions_bytes(second_scene.layout())?);
    assert_eq!(
        published_route_signature(&first_scene),
        published_route_signature(&second_scene)
    );
    assert_eq!(
        first
            .positions()
            .iter()
            .map(|position| position.node().id.as_str())
            .collect::<Vec<_>>(),
        ["r-a", "r-b", "r-c"]
    );
    Ok(())
}

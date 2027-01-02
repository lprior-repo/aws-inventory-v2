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

use inventory_assessment::maps::data::{
    DataLinkResolution, DataPublication, DataRelation, DataTopology, DataView,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{EdgeSource, ResourceKey};

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv09/support.rs"]
mod support;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const STORE_KIND: &str = "aws::efs::filesystem";

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn endpoint(id: &str) -> TestResult<Endpoint<'_>> {
    Ok(aiv_common::endpoint_with(ACCOUNT, REGION, STORE_KIND, id)?)
}

fn key_at(account: &str, region: &str, kind: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(aiv_common::key_with(account, region, kind, id)?)
}

fn target<'a>(endpoint: Endpoint<'a>) -> TestResult<Reference<'a>> {
    Ok(Reference::new(
        &ReferenceScope::new(endpoint.account(), endpoint.region(), endpoint.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        endpoint.id(),
        &[endpoint.kind()],
    )?)
}

fn nodes(ids: &[&str]) -> TestResult<Vec<ResourceKey>> {
    ids.iter()
        .map(|id| endpoint(id).and_then(|row| row.resource_key().map_err(Into::into)))
        .collect()
}

fn load_catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../catalog/aws-api.catalog"
    ))?)
}

fn input<'a>(
    coverage: SnapshotCoverage,
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> SnapshotEvidence<'a> {
    aiv_common::snapshot_evidence(nodes, edges, coverage)
}

#[test]
fn observed_replication_is_directional_and_keeps_both_store_keys() -> TestResult {
    let destination = endpoint("destination-store")?;
    let source = endpoint("source-store")?;
    let nodes = nodes(&["source-store", "destination-store"])?;
    let edge = support::verified_relation(
        destination,
        source,
        "REPLICATES_FROM",
        EdgeSource::ReviewedRule,
    )?;
    let edges = [edge];
    let snapshot = input(SnapshotCoverage::Complete, &nodes, &edges);
    let catalog = load_catalog()?;
    let mut graph_publication = GraphPublication::default();
    graph_publication.replace(&snapshot)?;
    let mut data_publication = DataPublication::default();
    data_publication.replace_graph_publication(&graph_publication, &catalog)?;
    let view = data_publication
        .get()
        .ok_or("data view was not published")?;

    let [source_key, destination_key] = nodes.as_slice() else {
        return Err("two store keys were not constructed".into());
    };
    assert_eq!(view.stores().len(), 2);
    assert!(view.stores().contains(&source_key));
    assert!(view.stores().contains(&destination_key));
    let mut observed_edges = view.resolved_replications();
    let observed = observed_edges
        .next()
        .ok_or("verified replication was not projected")?;
    assert!(observed_edges.next().is_none());
    assert_eq!(observed.from(), destination);
    assert_eq!(observed.to(), source);
    assert_eq!(observed.relation(), "REPLICATES_FROM");
    assert_eq!(view.resolved_accesses().count(), 0);
    let reversed = support::verified_relation(
        source,
        destination,
        "REPLICATES_FROM",
        EdgeSource::ReviewedRule,
    )?;
    let reversed_snapshot = input(
        SnapshotCoverage::Complete,
        &nodes,
        std::slice::from_ref(&reversed),
    );
    let reversed_view = DataView::from_snapshot(&reversed_snapshot, &catalog)?;
    let mut reversed_edges = reversed_view.resolved_replications();
    let reversed_edge = reversed_edges
        .next()
        .ok_or("reversed directed replication was not projected")?;
    assert!(reversed_edges.next().is_none());
    assert_eq!(reversed_edge.from(), source);
    assert_eq!(reversed_edge.to(), destination);
    Ok(())
}

#[test]
fn replication_configuration_is_not_projected_as_a_store() -> TestResult {
    let store = endpoint("filesystem")?;
    let configuration = Endpoint::new(
        ACCOUNT,
        REGION,
        "aws::apionly::efsreplicationconfiguration",
        "replication-configuration",
    )?;
    let nodes = [configuration.resource_key()?, store.resource_key()?];
    let edge = support::verified_relation(
        configuration,
        store,
        "REPLICATES_FROM",
        EdgeSource::ReviewedRule,
    )?;
    let edges = [edge];
    let mut graph_publication = GraphPublication::default();
    graph_publication.replace(&input(SnapshotCoverage::Complete, &nodes, &edges))?;
    let catalog = load_catalog()?;
    let mut data_publication = DataPublication::default();
    data_publication.replace_graph_publication(&graph_publication, &catalog)?;
    let view = data_publication
        .get()
        .ok_or("unsupported data view was not published")?;

    let [_, store_key] = nodes.as_slice() else {
        return Err("store and replication configuration keys were not constructed".into());
    };
    assert_eq!(view.stores(), std::slice::from_ref(&store_key));
    assert_eq!(view.replication_links().count(), 0);
    let [link] = view.links() else {
        return Err("unsupported replication evidence was not retained".into());
    };
    assert_eq!(link.relation(), DataRelation::Unsupported);
    assert!(matches!(
        link.resolution(),
        DataLinkResolution::Unsupported {
            evidence: Some(_),
            status: inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved,
        }
    ));
    assert_eq!(
        link.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    );
    assert_eq!(
        view.resolved_replications().count() + view.resolved_accesses().count(),
        0
    );
    assert_eq!(
        link.evidence_keys(),
        &["data-topology-source", "data-topology-target"]
    );
    assert!(link.typed_edge().is_none());
    assert!(
        view.links()
            .iter()
            .all(|item_link| item_link.typed_edge().is_none())
    );
    assert_eq!(view.topology(store_key)?, DataTopology::Unknown);
    Ok(())
}

fn assert_ambiguous_projection(view: &DataView<'_>, candidates: &[Endpoint<'_>]) -> TestResult {
    let link = view
        .replication_links()
        .next()
        .ok_or("ambiguous replication link was not retained")?;
    assert!(view.replication_links().nth(1).is_none());
    assert!(link.typed_edge().is_none());
    assert!(matches!(
        link.resolution(),
        DataLinkResolution::Ambiguous(actual) if *actual == candidates
    ));
    assert_eq!(
        link.resolution_status(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedAmbiguous
    );
    assert_eq!(link.source(), endpoint("source-store")?);
    assert_eq!(view.resolved_replications().count(), 0);
    for store in view.stores() {
        assert_eq!(view.topology(store)?, DataTopology::Unknown);
    }
    Ok(())
}

#[test]
fn ambiguous_replication_keeps_authenticated_candidates_without_inventing_edges() -> TestResult {
    let source = endpoint("source-store")?;
    let first = endpoint("candidate-a")?;
    let second = endpoint("candidate-b")?;
    let candidates = [first, second];
    let nodes = nodes(&["candidate-a", "candidate-b", "source-store"])?;
    let reference = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, STORE_KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "shared-target-value",
        &[STORE_KIND],
    )?;
    let ambiguous = support::ambiguous_relation(
        source,
        reference,
        &candidates,
        "REPLICATES_FROM",
        EdgeSource::ReviewedRule,
        &["ambiguous-store-source", "ambiguous-store-target"],
    )?;
    assert_eq!(
        ambiguous.resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedAmbiguous
    );
    let catalog = load_catalog()?;
    let mut publication = GraphPublication::default();
    publication.replace(&input(
        SnapshotCoverage::Complete,
        &nodes,
        std::slice::from_ref(&ambiguous),
    ))?;
    let mut data_publication = DataPublication::default();
    data_publication.replace_graph_publication(&publication, &catalog)?;
    let view = data_publication
        .get()
        .ok_or("ambiguous data view was not published")?;
    assert_ambiguous_projection(view, &candidates)
}

#[test]
fn explicit_access_preserves_direction_without_synthesizing_reverse_edge() -> TestResult {
    let reader = endpoint("reader-store")?;
    let source = endpoint("source-store")?;
    let nodes = nodes(&["reader-store", "source-store"])?;
    let edge = support::verified_relation(reader, source, "ACCESSES", EdgeSource::Model)?;
    let edges = [edge];
    let catalog = load_catalog()?;
    let view =
        DataView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges), &catalog)?;

    assert_eq!(view.access_links().count(), 1);
    let mut observed_edges = view.resolved_accesses();
    let observed_edge = observed_edges
        .next()
        .ok_or("verified access was not projected")?;
    assert!(observed_edges.next().is_none());
    assert_eq!(observed_edge.from(), reader);
    assert_eq!(observed_edge.to(), source);
    assert_eq!(observed_edge.relation(), "ACCESSES");
    assert!(view.resolved_replications().next().is_none());
    Ok(())
}

#[test]
fn unverified_or_unresolved_links_never_become_successful_relationships() -> TestResult {
    let source = endpoint("source-store")?;
    let target_endpoint = endpoint("target-store")?;
    let nodes = nodes(&["source-store", "target-store"])?;
    let source_key = nodes
        .iter()
        .find(|key| key.id.as_str() == "source-store")
        .ok_or("source key missing")?;
    let target_key = nodes
        .iter()
        .find(|key| key.id.as_str() == "target-store")
        .ok_or("target key missing")?;
    let unverified = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("REPLICATES_FROM", EdgeSource::ReviewedRule),
        target(target_endpoint)?,
        target_endpoint,
        &["claim-only"],
    )?;
    let graph = CanonicalGraph::from_snapshot(&input(
        SnapshotCoverage::Complete,
        &nodes,
        std::slice::from_ref(&unverified),
    ))?;
    let catalog = load_catalog()?;
    let view = DataView::from_graph(&graph, &catalog)?;
    assert!(matches!(
        view.replication_links()
            .next()
            .map(|link| link.resolution()),
        Some(DataLinkResolution::UnverifiedClaim)
    ));
    assert_eq!(view.resolved_replications().count(), 0);
    assert_eq!(view.topology(source_key)?, DataTopology::Unknown);

    let unresolved = ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new("ACCESSES", EdgeSource::Model),
        target(target_endpoint)?,
        &["unresolved-access"],
    )?;
    let next_graph = CanonicalGraph::from_snapshot(&input(
        SnapshotCoverage::Complete,
        &nodes,
        std::slice::from_ref(&unresolved),
    ))?;
    let resolved_catalog = load_catalog()?;
    let resolved_view = DataView::from_graph(&next_graph, &resolved_catalog)?;
    assert_eq!(resolved_view.access_links().count(), 1);
    assert_eq!(resolved_view.resolved_accesses().count(), 0);
    assert_eq!(resolved_view.topology(source_key)?, DataTopology::Unknown);
    assert_eq!(resolved_view.topology(target_key)?, DataTopology::Unknown);
    Ok(())
}

#[test]
fn only_complete_empty_relationships_prove_isolation_and_foreign_identity_is_not_a_match()
-> TestResult {
    let foreign = key_at("210987654321", "us-west-2", STORE_KIND, "shared-id")?;
    let local = key_at(ACCOUNT, REGION, STORE_KIND, "shared-id")?;
    let nodes = [foreign, local];
    let graph = CanonicalGraph::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &[]))?;
    let catalog = load_catalog()?;
    let view = DataView::from_graph(&graph, &catalog)?;
    let [foreign_key, local_key] = nodes.as_slice() else {
        return Err("two store keys were not constructed".into());
    };
    assert_eq!(view.topology(foreign_key)?, DataTopology::Isolated);
    assert_eq!(view.topology(local_key)?, DataTopology::Isolated);

    let partial = CanonicalGraph::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &[]))?;
    let resolved_view = DataView::from_graph(&partial, &load_catalog()?)?;
    assert_eq!(resolved_view.coverage(), SnapshotCoverage::Partial);
    assert!(!resolved_view.relationships_complete());
    assert_eq!(resolved_view.topology(foreign_key)?, DataTopology::Unknown);
    Ok(())
}

#[test]
fn equal_ids_in_other_account_and_region_do_not_connect_local_stores() -> TestResult {
    let foreign_source = Endpoint::new("210987654321", "eu-west-1", STORE_KIND, "foreign-source")?;
    let foreign_target = Endpoint::new("210987654321", "eu-west-1", STORE_KIND, "shared-id")?;
    let local_target = key_at(ACCOUNT, REGION, STORE_KIND, "shared-id")?;
    let foreign_source_key = foreign_source.resource_key()?;
    let foreign_target_key = foreign_target.resource_key()?;
    let nodes = [foreign_source_key, foreign_target_key, local_target.clone()];
    let reference = Reference::new(
        &ReferenceScope::new(
            foreign_target.account(),
            foreign_target.region(),
            foreign_target.kind(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        foreign_target.id(),
        &[foreign_target.kind()],
    )?;
    let claim = ReferenceOutcome::resolved(
        foreign_source,
        &ReferenceRelation::new("REPLICATES_FROM", EdgeSource::ReviewedRule),
        reference,
        foreign_target,
        &["unverified-foreign-claim"],
    )?;
    let edges = [claim];
    let graph = CanonicalGraph::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;
    let catalog = load_catalog()?;
    let view = DataView::from_graph(&graph, &catalog)?;

    let [next_foreign_source_key, _, local_key] = nodes.as_slice() else {
        return Err("foreign and local store keys were not constructed".into());
    };
    assert_eq!(view.topology(local_key)?, DataTopology::Isolated);
    assert_eq!(
        view.topology(next_foreign_source_key)?,
        DataTopology::Unknown
    );
    assert_eq!(view.resolved_replications().count(), 0);
    Ok(())
}

#[test]
fn graph_publication_consumes_data_view_and_clears_stale_projection_on_rejection() -> TestResult {
    let store_nodes = nodes(&["isolated-store"])?;
    let store_node = store_nodes.first().ok_or("store key was not constructed")?;
    let snapshot = input(SnapshotCoverage::Complete, &store_nodes, &[]);
    let mut graph_publication = GraphPublication::default();
    graph_publication.replace(&snapshot)?;
    let catalog = load_catalog()?;
    let mut data_publication = DataPublication::default();
    data_publication.replace_graph_publication(&graph_publication, &catalog)?;
    assert_eq!(
        data_publication.topology(store_node)?,
        Some(DataTopology::Isolated)
    );

    let store = endpoint("isolated-store")?;
    let unverified = ReferenceOutcome::resolved(
        store,
        &ReferenceRelation::new("ACCESSES", EdgeSource::Model),
        target(store)?,
        store,
        &["unverified-access"],
    )?;
    let unverified_edges = [unverified];
    let unverified_snapshot = input(SnapshotCoverage::Complete, &store_nodes, &unverified_edges);
    graph_publication.replace(&unverified_snapshot)?;
    data_publication.replace_graph_publication(&graph_publication, &catalog)?;
    let view = data_publication
        .get()
        .ok_or("unverified view was not published")?;
    assert_eq!(view.access_links().count(), 1);
    assert_eq!(view.resolved_accesses().count(), 0);
    assert_eq!(view.topology(store_node)?, DataTopology::Unknown);
    assert!(matches!(
        view.access_links().next().map(|link| link.resolution()),
        Some(DataLinkResolution::UnverifiedClaim)
    ));

    let absent_source = endpoint("absent-source")?;
    let invalid = ReferenceOutcome::unresolved(
        absent_source,
        &ReferenceRelation::new("ACCESSES", EdgeSource::Model),
        target(endpoint("isolated-store")?)?,
        &["source-not-in-snapshot"],
    )?;
    let invalid_edges = [invalid];
    let invalid_snapshot = input(SnapshotCoverage::Complete, &store_nodes, &invalid_edges);
    assert_eq!(
        graph_publication.replace(&invalid_snapshot),
        Err(GraphError::EdgeSourceMissing)
    );
    assert!(matches!(
        data_publication.replace_graph_publication(&graph_publication, &catalog),
        Err(inventory_assessment::maps::data::ProjectionError::GraphNotPublished)
    ));
    assert_eq!(data_publication.get(), None);

    let partial_snapshot = input(SnapshotCoverage::Partial, &store_nodes, &[]);
    graph_publication.replace(&partial_snapshot)?;
    data_publication.replace_graph_publication(&graph_publication, &catalog)?;
    assert_eq!(
        data_publication.topology(store_node)?,
        Some(DataTopology::Unknown)
    );

    graph_publication.replace(&snapshot)?;
    data_publication.replace_graph_publication(&graph_publication, &catalog)?;
    assert_eq!(
        data_publication.topology(store_node)?,
        Some(DataTopology::Isolated)
    );
    Ok(())
}

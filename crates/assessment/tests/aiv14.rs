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

use inventory_assessment::maps::aggregation::{
    AGGREGATION_MEMBER_THRESHOLD, AggregateError, AggregatedItem, AggregationPolicy, aggregate_view,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage};
use inventory_assessment::maps::layout::{Layout, layout_graph};
use inventory_assessment::maps::scene::{
    ExportScene, prepare_aggregated_scene, prepare_published_aggregated_scene, prepare_scene,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "ais05/support.rs"]
mod edge_verification_fixtures;

const CANDIDATE_KINDS: &[&str] = &["aws::ec2::instance"];
const MULTI_CANDIDATE_KINDS: &[&str] = &["aws::ec2::instance", "aws::s3::bucket"];

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    key_in_scope(
        edge_verification_fixtures::ACCOUNT,
        edge_verification_fixtures::REGION,
        edge_verification_fixtures::KIND,
        id,
    )
}

fn key_in_scope(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, region, kind, id)
}
fn endpoint_in_scope<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::endpoint_with(account, region, kind, id)
}

fn fixture_context<T, E: std::fmt::Display>(
    result: Result<T, E>,
    context: &'static str,
) -> Result<T, std::io::Error> {
    result.map_err(|error| std::io::Error::other(format!("{context}: {error}")))
}

fn ambiguous_candidate_edge<'a>(
    from: Endpoint<'a>,
    target_region: &'a str,
    candidate_a: Endpoint<'a>,
    candidate_b: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let target = Reference::new(
        &ReferenceScope::new("123456789012", target_region, "aws::s3::bucket"),
        RelationTargetMode::SelectedFields,
        &[101],
        "selected-value",
        &["aws::s3::bucket"],
    )?;
    let source_record = edge_verification_fixtures::record_for_term(
        RelationTargetMode::SelectedFields,
        &[101],
        "source-value",
    )?;
    let source_observation = inventory_core::inventory::Observation::new(
        from.resource_key()?,
        source_record,
        &inventory_core::record::Exclusions::none(),
        None,
    )?;
    let observations = [
        fixture_context(
            edge_verification_fixtures::observation_for_endpoint(candidate_a, &target),
            "candidate A observation",
        )?,
        fixture_context(
            edge_verification_fixtures::observation_for_endpoint(candidate_b, &target),
            "candidate B observation",
        )?,
        source_observation,
    ];
    let mut entries = observations
        .each_ref()
        .map(|observation| edge_verification_fixtures::endpoint_evidence(observation, &[]));
    entries.sort_unstable_by_key(|entry| entry.endpoint());
    let grants = [fixture_context(
        edge_verification_fixtures::wildcard_grant(
            from,
            "links",
            EdgeSource::ReviewedRule,
            &target,
        ),
        "ambiguous wildcard grant",
    )?];
    let records = fixture_context(
        edge_verification_fixtures::committed(&entries, &grants),
        "ambiguous committed records",
    )?;
    let evidence = fixture_context(records.evidence(&entries), "ambiguous endpoint evidence")?;
    Ok(fixture_context(
        ReferenceOutcome::ambiguous_with_evidence(
            from,
            &ReferenceRelation::new("links", EdgeSource::ReviewedRule),
            target,
            &[candidate_a, candidate_b],
            &(&evidence, &["proof-a", "proof-b"]),
        ),
        "ambiguous claim validation",
    )?)
}

fn compound_canonical_component_edge<'a>(
    from: Endpoint<'a>,
    target_region: &'a str,
    target_id: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let target = Reference::new(
        &ReferenceScope::new("123456789012", target_region, "aws::ec2::instance"),
        RelationTargetMode::BoundContextFields,
        &[101],
        "selector-value",
        MULTI_CANDIDATE_KINDS,
    )?
    .with_components(vec![
        inventory_assessment::snapshot::s05::ReferenceTerm::new(
            RelationTargetMode::CanonicalId,
            &[],
            target_id,
        )?,
    ])?;
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new("links", EdgeSource::ReviewedRule),
        target,
        &["instance-id"],
    )
}

fn multi_candidate_target_incoming_edge<'a>(
    from: Endpoint<'a>,
    target_region: &'a str,
    target_id: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    unresolved_edge_with_candidates(
        from,
        "123456789012",
        target_region,
        "aws::ec2::instance",
        target_id,
        MULTI_CANDIDATE_KINDS,
    )
}

fn unresolved_edge_with_candidates<'a>(
    from: Endpoint<'a>,
    target_account: &'a str,
    target_region: &'a str,
    target_kind: &'a str,
    target_id: &'a str,
    candidate_kinds: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let target = Reference::new(
        &ReferenceScope::new(target_account, target_region, target_kind),
        RelationTargetMode::SelectedFields,
        &[101],
        "selector-value",
        candidate_kinds,
    )?
    .with_components(vec![
        inventory_assessment::snapshot::s05::ReferenceTerm::new(
            RelationTargetMode::CanonicalId,
            &[],
            target_id,
        )?,
    ])?;
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new("links", EdgeSource::ReviewedRule),
        target,
        &["instance-id"],
    )
}

fn unresolved_edge_in_scope<'a>(
    from: Endpoint<'a>,
    target_account: &'a str,
    target_region: &'a str,
    target_kind: &'a str,
    target_id: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let target = Reference::new(
        &ReferenceScope::new(target_account, target_region, target_kind),
        RelationTargetMode::CanonicalId,
        &[],
        target_id,
        &[target_kind],
    )?;
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new("links", EdgeSource::ReviewedRule),
        target,
        &["instance-id"],
    )
}

fn resolved_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let target = Reference::new(
        &ReferenceScope::new(from.account(), from.region(), from.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        CANDIDATE_KINDS,
    )?;
    edge_verification_fixtures::resolved_outcome_for(
        from,
        "links",
        EdgeSource::ReviewedRule,
        target,
        to,
        &["proof-a", "proof-b"],
    )
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, Box<dyn std::error::Error>> {
    Ok(aiv_common::canonical_graph(nodes, edges, coverage)?)
}

fn layout_signature(layout: &Layout<'_>) -> Vec<(String, usize, usize)> {
    layout
        .positions()
        .iter()
        .map(|position| {
            (
                position.node().id.as_str().to_owned(),
                position.x(),
                position.y(),
            )
        })
        .collect()
}

fn scene_signature(scene: &ExportScene<'_>) -> Vec<(String, usize, usize)> {
    scene
        .nodes()
        .map(|node| (node.identity().id.as_str().to_owned(), node.x(), node.y()))
        .collect()
}

fn generated_nodes(
    count: usize,
) -> Result<Vec<ResourceKey>, inventory_core::inventory::InventoryError> {
    (0..count)
        .rev()
        .map(|index| key(&format!("r-{index:04}")))
        .collect()
}

fn endpoint_for_key(
    key: &ResourceKey,
) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
}

#[test]
fn aggregation_threshold_319_320_321_preserves_every_sorted_identity()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(AGGREGATION_MEMBER_THRESHOLD, 320);
    let separate_scope = [
        key_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "a")?,
        key_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "b")?,
        key_in_scope("123456789013", "us-east-1", "aws::ec2::instance", "a")?,
        key_in_scope("123456789012", "eu-west-1", "aws::ec2::instance", "a")?,
        key_in_scope("123456789012", "us-east-1", "aws::s3::bucket", "a")?,
    ];
    let scoped = graph(&separate_scope, &[], SnapshotCoverage::Complete)?;
    let scoped_output = aggregate_view(
        &scoped,
        &AggregationPolicy {
            member_threshold: 2,
            ..AggregationPolicy::default()
        },
    )?;
    let scoped_scene = prepare_aggregated_scene(&scoped_output)?;
    assert_eq!(scoped_scene.nodes().len(), 4);
    let cross_identity_edge = unresolved_edge_in_scope(
        endpoint_in_scope("123456789013", "us-east-1", "aws::ec2::instance", "a")?,
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "a",
    )?;
    let cross_identity_edges = [cross_identity_edge];
    let route_graph = graph(
        &separate_scope,
        &cross_identity_edges,
        SnapshotCoverage::Complete,
    )?;
    let route_output = aggregate_view(
        &route_graph,
        &AggregationPolicy {
            member_threshold: 2,
            ..AggregationPolicy::default()
        },
    )?;
    let route_scene = prepare_aggregated_scene(&route_output)?;
    let cross_route = route_scene
        .routes()
        .first()
        .ok_or("cross-scope route missing")?;
    assert_eq!(cross_route.destination_index(), None);
    assert_eq!(cross_route.source_index(), 3);
    assert_eq!(cross_route.edge().from().account(), "123456789013");
    assert_eq!(cross_route.edge().from().id(), "a");
    assert_eq!(cross_route.edge().target().account(), "123456789012");
    assert_eq!(cross_route.edge().target().value(), "a");
    assert_eq!(scoped_output.items().len(), 4);
    assert!(
        matches!(scoped_output.items().get(1), Some(AggregatedItem::Aggregate(group)) if group.count() == 2)
    );
    assert!(
        matches!(scoped_output.items().first(), Some(AggregatedItem::Individual(node)) if node.region.as_str() == "eu-west-1")
    );
    assert!(
        matches!(scoped_output.items().get(2), Some(AggregatedItem::Individual(node)) if node.kind.as_str() == "aws::s3::bucket")
    );
    assert!(
        matches!(scoped_output.items().get(3), Some(AggregatedItem::Individual(node)) if node.account.as_str() == "123456789013")
    );
    let same_scope_group = scoped_output
        .items()
        .iter()
        .find_map(|item| match item {
            AggregatedItem::Aggregate(group) if group.count() == 2 => Some(group),
            AggregatedItem::Individual(_) | AggregatedItem::Aggregate(_) => None,
        })
        .ok_or("expected same-scope group")?;
    assert!(
        same_scope_group
            .members()
            .windows(2)
            .all(|members| members[0] < members[1])
    );
    assert!(
        same_scope_group
            .members()
            .iter()
            .all(|member| member.account.as_str() == "123456789012"
                && member.region.as_str() == "us-east-1"
                && member.kind.as_str() == "aws::ec2::instance")
    );
    assert_eq!(
        scoped_output
            .items()
            .iter()
            .filter(|item| matches!(item, AggregatedItem::Aggregate(_)))
            .count(),
        1
    );
    assert_eq!(
        scoped_output
            .items()
            .iter()
            .filter(|item| matches!(item, AggregatedItem::Individual(_)))
            .count(),
        3
    );
    let ids: Vec<_> = same_scope_group
        .members()
        .iter()
        .map(|member| member.id.as_str())
        .collect();
    assert_eq!(ids, ["a", "b"]);
    let separated_keys: std::collections::BTreeSet<_> = scoped_output
        .items()
        .iter()
        .filter_map(|item| match item {
            AggregatedItem::Individual(key) => Some((
                key.account.as_str(),
                key.region.as_str(),
                key.kind.as_str(),
                key.id.as_str(),
            )),
            AggregatedItem::Aggregate(_) => None,
        })
        .collect();
    assert_eq!(separated_keys.len(), 3);
    for (count, expected_items) in [(319, 319), (320, 1), (321, 1)] {
        let nodes = generated_nodes(count)?;
        let source = graph(&nodes, &[], SnapshotCoverage::Complete)?;
        let original_nodes = source.nodes().to_vec();
        let original_edges = source.edges().to_vec();
        let output = aggregate_view(&source, &AggregationPolicy::default())?;
        assert_eq!(output.items().len(), expected_items);
        assert_eq!(output.member_count(), count);
        assert_eq!(output.members().len(), source.nodes().len());
        assert!(
            output
                .members()
                .iter()
                .zip(source.nodes())
                .all(|(left, right)| std::ptr::eq(*left, *right))
        );
        assert_eq!(source.nodes(), original_nodes);
        assert_eq!(source.edges(), original_edges);
        let boundary_scene = prepare_aggregated_scene(&output)?;
        assert_eq!(boundary_scene.nodes().len(), expected_items);
        assert_eq!(boundary_scene.coverage(), SnapshotCoverage::Complete);
        match output.items().first() {
            Some(AggregatedItem::Aggregate(group)) if count >= AGGREGATION_MEMBER_THRESHOLD => {
                assert_eq!(group.count(), count);
                assert!(!group.summary().incomplete_coverage);
                assert_eq!(
                    group
                        .members()
                        .iter()
                        .map(|member| member.id.as_str())
                        .collect::<Vec<_>>(),
                    source
                        .nodes()
                        .iter()
                        .map(|member| member.id.as_str())
                        .collect::<Vec<_>>(),
                );
                assert!(group.members().windows(2).all(|pair| pair[0] < pair[1]));
            }
            Some(AggregatedItem::Individual(_)) if count < AGGREGATION_MEMBER_THRESHOLD => {}
            other => return Err(format!("unexpected aggregate boundary output: {other:?}").into()),
        }
        let mut projected_ids = Vec::new();
        let mut projected_set = std::collections::BTreeSet::new();
        for node in boundary_scene.nodes() {
            match node.item() {
                AggregatedItem::Aggregate(group) => {
                    for member in group.members() {
                        assert!(projected_set.insert(member.id.as_str()));
                        projected_ids.push(member.id.as_str());
                    }
                }
                AggregatedItem::Individual(member) => {
                    assert!(projected_set.insert(member.id.as_str()));
                    projected_ids.push(member.id.as_str());
                }
            }
        }
        assert_eq!(
            projected_ids,
            source
                .nodes()
                .iter()
                .map(|member| member.id.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(projected_set.len(), count);
    }
    Ok(())
}

#[test]
fn aggregate_is_not_the_original_graph_projection() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = generated_nodes(AGGREGATION_MEMBER_THRESHOLD)?;
    let source = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let original_layout = layout_graph(&source)?;
    let original_scene = prepare_scene(&source)?;
    let aggregated = aggregate_view(&source, &AggregationPolicy::default())?;
    assert_eq!(source.nodes().len(), AGGREGATION_MEMBER_THRESHOLD);
    assert_eq!(
        original_layout.positions().len(),
        AGGREGATION_MEMBER_THRESHOLD
    );
    assert_eq!(original_scene.nodes().count(), AGGREGATION_MEMBER_THRESHOLD);
    assert_eq!(aggregated.items().len(), 1);
    let projected = prepare_aggregated_scene(&aggregated)?;
    assert_eq!(projected.nodes().len(), 1);
    let aggregate_ids: Vec<_> = match projected.nodes()[0].item() {
        AggregatedItem::Aggregate(group) => group
            .members()
            .iter()
            .map(|member| member.id.as_str())
            .collect(),
        AggregatedItem::Individual(_) => Vec::new(),
    };
    let expected_ids: Vec<_> = source
        .nodes()
        .iter()
        .map(|member| member.id.as_str())
        .collect();
    assert_eq!(aggregate_ids, expected_ids);
    assert_eq!(
        aggregate_ids
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        expected_ids.len()
    );
    let aggregate_nodes = aggregated
        .items()
        .iter()
        .map(|item| match item {
            AggregatedItem::Aggregate(group) => group.count(),
            AggregatedItem::Individual(_) => 1,
        })
        .sum::<usize>();
    assert_eq!(aggregate_nodes, AGGREGATION_MEMBER_THRESHOLD);
    assert_eq!(aggregated.edges(), source.edges());
    Ok(())
}

#[test]
fn permutations_have_equal_aggregate_and_actual_projection_outputs()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = generated_nodes(AGGREGATION_MEMBER_THRESHOLD)?;
    let mut reversed = nodes.clone();
    reversed.reverse();
    let first = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let second = graph(&reversed, &[], SnapshotCoverage::Complete)?;
    let first_aggregate = aggregate_view(&first, &AggregationPolicy::default())?;
    let second_aggregate = aggregate_view(&second, &AggregationPolicy::default())?;
    let first_projection = prepare_aggregated_scene(&first_aggregate)?;
    let second_projection = prepare_aggregated_scene(&second_aggregate)?;
    let projection_signature =
        |scene: &inventory_assessment::maps::scene::AggregationScene<'_, '_, '_>| {
            scene
                .nodes()
                .iter()
                .map(|node| {
                    let members = match node.item() {
                        AggregatedItem::Aggregate(group) => group
                            .members()
                            .iter()
                            .map(|member| member.id.as_str().to_owned())
                            .collect(),
                        AggregatedItem::Individual(member) => vec![member.id.as_str().to_owned()],
                    };
                    (members, node.x(), node.y())
                })
                .collect::<Vec<_>>()
        };
    assert_eq!(
        projection_signature(&first_projection),
        projection_signature(&second_projection)
    );
    let first_members: Vec<_> = first_aggregate
        .members()
        .iter()
        .map(|member| member.id.as_str())
        .collect();
    let second_members: Vec<_> = second_aggregate
        .members()
        .iter()
        .map(|member| member.id.as_str())
        .collect();
    assert_eq!(first_members, second_members);
    assert_eq!(
        first_aggregate.items().len(),
        second_aggregate.items().len()
    );
    assert_eq!(
        layout_signature(&layout_graph(&first)?),
        layout_signature(&layout_graph(&second)?)
    );
    assert_eq!(
        scene_signature(&prepare_scene(&first)?),
        scene_signature(&prepare_scene(&second)?)
    );
    Ok(())
}

#[test]
fn consumer_publication_rejects_after_success_then_replays_exact_aggregate_members()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_assessment::maps::aggregation::AggregationPublication;

    let nodes = generated_nodes(AGGREGATION_MEMBER_THRESHOLD)?;
    let source = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let mut publication = AggregationPublication::default();
    publication.replace(&source, &AggregationPolicy::default())?;
    let first_projection = prepare_published_aggregated_scene(&publication)?
        .ok_or("successful aggregate was not published")?;
    assert_eq!(first_projection.nodes().len(), 1);
    let first_ids: Vec<_> = match first_projection.nodes()[0].item() {
        AggregatedItem::Aggregate(group) => group
            .members()
            .iter()
            .map(|member| member.id.as_str())
            .collect(),
        AggregatedItem::Individual(_) => Vec::new(),
    };
    let projected_member_count: usize = first_projection
        .nodes()
        .iter()
        .map(|node| match node.item() {
            AggregatedItem::Aggregate(group) => group.members().len(),
            AggregatedItem::Individual(_) => 1,
        })
        .sum();
    assert_eq!(projected_member_count, source.nodes().len());
    let expected_ids: Vec<_> = source
        .nodes()
        .iter()
        .map(|member| member.id.as_str())
        .collect();
    assert_eq!(first_ids, expected_ids);
    assert_eq!(
        first_ids
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        expected_ids.len()
    );
    let rejected_policy = AggregationPolicy {
        budget_limits: inventory_assessment::maps::budget::BudgetLimits {
            max_nodes: 0,
            ..AggregationPolicy::default().budget_limits
        },
        ..AggregationPolicy::default()
    };
    assert!(publication.replace(&source, &rejected_policy).is_err());
    assert!(publication.get().is_none());
    assert!(prepare_published_aggregated_scene(&publication)?.is_none());
    publication.replace(&source, &AggregationPolicy::default())?;
    let replay = prepare_published_aggregated_scene(&publication)?
        .ok_or("valid replay was not published")?;
    let replay_ids: Vec<_> = match replay.nodes().first().map(|node| node.item()) {
        Some(AggregatedItem::Aggregate(group)) => group
            .members()
            .iter()
            .map(|member| member.id.as_str())
            .collect(),
        _ => Vec::new(),
    };
    assert_eq!(replay_ids, expected_ids);
    assert_eq!(
        replay_ids
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        expected_ids.len()
    );
    Ok(())
}

#[test]
fn unresolved_routes_and_partial_coverage_are_not_aggregated_as_known()
-> Result<(), Box<dyn std::error::Error>> {
    let mut nodes = generated_nodes(AGGREGATION_MEMBER_THRESHOLD)?;
    let foreign_source = key_in_scope(
        "210987654321",
        "us-east-1",
        "aws::ec2::instance",
        "foreign-source",
    )?;
    let source_endpoint = endpoint_for_key(&foreign_source)?;
    nodes.push(foreign_source.clone());
    let in_scope_source = nodes
        .iter()
        .find(|node| node.id.as_str() == "r-0000")
        .ok_or("generated source node missing")?;
    let in_scope_endpoint = endpoint_for_key(in_scope_source)?;
    let edges = [
        fixture_context(
            unresolved_edge_in_scope(
                in_scope_endpoint,
                "123456789012",
                "us-east-1",
                edge_verification_fixtures::KIND,
                "missing-target",
            ),
            "in-scope unresolved fixture",
        )?,
        fixture_context(
            unresolved_edge_in_scope(
                source_endpoint,
                "123456789012",
                "us-east-1",
                edge_verification_fixtures::KIND,
                "r-0001",
            ),
            "foreign-source exact-identity unresolved fixture",
        )?,
        fixture_context(
            unresolved_edge_in_scope(
                source_endpoint,
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                "r-0001",
            ),
            "foreign-source case-mismatched unresolved fixture",
        )?,
    ];
    let partial = graph(&nodes, &edges, SnapshotCoverage::Partial)?;
    let extra_nodes = [
        key_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0000")?,
        key_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0001")?,
        key_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0002")?,
        key_in_scope(
            "210987654321",
            "us-east-1",
            "aws::ec2::instance",
            "foreign-source",
        )?,
        key_in_scope("123456789012", "global", "aws::s3::bucket", "bucket-0000")?,
        key_in_scope("123456789012", "global", "aws::s3::bucket", "bucket-0001")?,
    ];
    let incoming_candidate = fixture_context(
        multi_candidate_target_incoming_edge(source_endpoint, "global", "bucket-0000"),
        "selected-fields incoming unresolved fixture",
    )?;
    let candidate_nodes = extra_nodes;
    let bound_source =
        endpoint_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0000")?;
    let compound_component = fixture_context(
        compound_canonical_component_edge(bound_source, "global", "bucket-0000"),
        "bound-context canonical-component fixture",
    )?;
    let ambiguous_source =
        endpoint_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0000")?;
    let ambiguous_incoming = fixture_context(
        ambiguous_candidate_edge(
            ambiguous_source,
            "global",
            endpoint_in_scope("123456789012", "global", "aws::s3::bucket", "bucket-0000")?,
            endpoint_in_scope("123456789012", "global", "aws::s3::bucket", "bucket-0001")?,
        ),
        "ambiguous incoming fixture",
    )?;
    let verified_candidate = fixture_context(
        resolved_edge(
            endpoint_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0000")?,
            endpoint_in_scope("123456789012", "us-east-1", "aws::ec2::instance", "r-0001")?,
        ),
        "verified resolved candidate fixture",
    )?;
    let candidate_edges = [
        incoming_candidate,
        verified_candidate,
        compound_component,
        ambiguous_incoming,
    ];
    let candidate_graph = fixture_context(
        graph(
            &candidate_nodes,
            &candidate_edges,
            SnapshotCoverage::Partial,
        ),
        "partial canonical candidate graph",
    )?;
    let candidate_output = aggregate_view(
        &candidate_graph,
        &AggregationPolicy {
            member_threshold: 2,
            ..AggregationPolicy::default()
        },
    )?;
    let candidate_scene = fixture_context(
        prepare_aggregated_scene(&candidate_output),
        "candidate aggregated scene projection",
    )?;
    assert_eq!(candidate_scene.nodes().len(), 3);
    assert_eq!(candidate_scene.routes().len(), 4);
    assert_eq!(candidate_scene.coverage(), SnapshotCoverage::Partial);
    let unresolved_routes: Vec<_> = candidate_scene
        .routes()
        .iter()
        .filter(|route| {
            route.edge().resolution()
                != inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
        })
        .collect();
    assert_eq!(unresolved_routes.len(), 3);
    assert!(
        unresolved_routes
            .iter()
            .all(|route| route.destination_index().is_none())
    );
    assert_eq!(
        unresolved_routes
            .iter()
            .filter(|route| route.source_index() == 1)
            .count(),
        2
    );
    assert_eq!(
        unresolved_routes
            .iter()
            .filter(|route| route.source_index() == 2)
            .count(),
        1
    );
    let verified_route = candidate_scene
        .routes()
        .iter()
        .find(|route| {
            route.edge().resolution()
                == inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
        })
        .ok_or("verified candidate route missing")?;
    assert_eq!(verified_route.destination_index(), Some(1));
    assert_eq!(
        verified_route.destination_index(),
        Some(verified_route.source_index())
    );
    assert_eq!(candidate_output.unresolved_edges(), 3);
    let bucket_group = candidate_output.items().iter().find_map(|item| match item {
        AggregatedItem::Aggregate(group)
            if group
                .members()
                .iter()
                .any(|member| member.kind.as_str() == "aws::s3::bucket") =>
        {
            Some(group)
        }
        AggregatedItem::Individual(_) | AggregatedItem::Aggregate(_) => None,
    });
    assert!(bucket_group.is_some_and(|group| group.count() == 2));
    assert!(bucket_group.is_some_and(|group| group.summary().unresolved_edges == 0));
    assert!(bucket_group.is_some_and(|group| group.summary().incomplete_coverage));
    let ec2_group = candidate_output.items().iter().find_map(|item| match item {
        AggregatedItem::Aggregate(group)
            if group
                .members()
                .iter()
                .any(|member| member.kind.as_str() == "aws::ec2::instance") =>
        {
            Some(group)
        }
        AggregatedItem::Individual(_) | AggregatedItem::Aggregate(_) => None,
    });
    assert!(ec2_group.is_some_and(|group| group.count() == 3));
    assert!(ec2_group.is_some_and(|group| group.summary().unresolved_edges == 2));
    assert!(ec2_group.is_some_and(|group| group.summary().incomplete_coverage));
    let mut candidate_publication =
        inventory_assessment::maps::aggregation::AggregationPublication::default();
    candidate_publication.replace(
        &candidate_graph,
        &AggregationPolicy {
            member_threshold: 2,
            ..AggregationPolicy::default()
        },
    )?;
    let published_candidate = prepare_published_aggregated_scene(&candidate_publication)?
        .ok_or("accepted edge aggregation was not published")?;
    let published_unresolved = published_candidate
        .routes()
        .iter()
        .find(|route| {
            route.edge().resolution()
                != inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
        })
        .ok_or("published unresolved route missing")?;
    assert_eq!(published_unresolved.destination_index(), None);
    assert!(
        published_candidate
            .routes()
            .iter()
            .filter(|route| {
                route.edge().resolution()
                    != inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
            })
            .all(|route| route.destination_index().is_none())
    );
    let published_verified = published_candidate
        .routes()
        .iter()
        .find(|route| {
            route.edge().resolution()
                == inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
        })
        .ok_or("published verified route missing")?;
    assert_eq!(
        published_verified.edge().resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    );
    assert_eq!(published_verified.source_index(), 1);
    assert_eq!(published_verified.destination_index(), Some(1));
    let Some(AggregatedItem::Aggregate(published_ec2_group)) =
        published_candidate.nodes().get(1).map(|node| node.item())
    else {
        return Err("verified edge did not join to EC2 aggregate".into());
    };
    assert!(
        published_ec2_group
            .members()
            .iter()
            .any(|member| member.id.as_str() == "r-0000")
    );
    assert!(
        published_ec2_group
            .members()
            .iter()
            .any(|member| member.id.as_str() == "r-0001")
    );
    let missing_source_key = key_in_scope(
        "123456789014",
        "us-east-1",
        "aws::ec2::instance",
        "missing-source",
    )?;
    let missing_source = endpoint_for_key(&missing_source_key)?;
    let missing_source_edge = fixture_context(
        unresolved_edge_in_scope(
            missing_source,
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "r-0002",
        ),
        "missing source edge fixture",
    )?;
    assert!(graph(&nodes, &[missing_source_edge], SnapshotCoverage::Partial).is_err());
    let output = aggregate_view(&partial, &AggregationPolicy::default())?;
    assert_eq!(output.coverage(), SnapshotCoverage::Partial);
    assert_eq!(output.unresolved_edges(), 3);
    let Some(AggregatedItem::Aggregate(group)) = output.items().first() else {
        return Err("threshold-sized eligible set did not aggregate".into());
    };
    assert!(group.summary().incomplete_coverage);
    assert_eq!(group.summary().unresolved_edges, 1);
    assert_eq!(output.edges().len(), 3);
    let foreign_unresolved: Vec<_> = output
        .edges()
        .iter()
        .filter(|edge| edge.from().account() == "210987654321")
        .collect();
    assert_eq!(foreign_unresolved.len(), 2);
    assert!(foreign_unresolved.iter().all(|edge| {
        edge.resolution() == inventory_assessment::snapshot::s05::ResolutionStatus::Unresolved
            && matches!(
                edge.claimed_resolution(),
                inventory_assessment::snapshot::s05::Resolution::Unresolved
            )
            && edge.target().value() == "r-0001"
    }));
    assert!(foreign_unresolved.iter().any(|edge| {
        edge.target().kind() == edge_verification_fixtures::KIND
            && edge.target().candidate_kinds() == [edge_verification_fixtures::KIND]
    }));
    assert!(foreign_unresolved.iter().any(|edge| {
        edge.target().kind() == "aws::ec2::instance"
            && edge.target().candidate_kinds() == ["aws::ec2::instance"]
    }));
    let mut publication =
        inventory_assessment::maps::aggregation::AggregationPublication::default();
    publication.replace(&partial, &AggregationPolicy::default())?;
    let published_scene = prepare_published_aggregated_scene(&publication)?
        .ok_or("accepted aggregation was not published")?;
    assert_eq!(published_scene.routes().len(), 3);
    assert!(
        published_scene
            .routes()
            .iter()
            .all(|route| route.destination_index().is_none())
    );
    assert_eq!(published_scene.coverage(), SnapshotCoverage::Partial);
    assert_eq!(published_scene.unresolved_edges(), 3);
    let single_node = [key("partial-single")?];
    let single_partial = graph(&single_node, &[], SnapshotCoverage::Partial)?;
    publication.replace(&single_partial, &AggregationPolicy::default())?;
    let single_scene = prepare_published_aggregated_scene(&publication)?
        .ok_or("single-node partial aggregate was not published")?;
    assert_eq!(single_scene.coverage(), SnapshotCoverage::Partial);
    assert!(
        single_scene
            .nodes()
            .iter()
            .all(|node| matches!(node.item(), AggregatedItem::Individual(_)))
    );
    assert!(output.edges().iter().all(|edge| {
        edge.resolution() != inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    }));
    assert!(matches!(
        aggregate_view(
            &partial,
            &AggregationPolicy {
                member_threshold: 0,
                ..AggregationPolicy::default()
            }
        ),
        Err(AggregateError::ZeroThreshold)
    ));
    let capped_policy = AggregationPolicy {
        budget_limits: inventory_assessment::maps::budget::BudgetLimits {
            max_output_items: 1,
            ..AggregationPolicy::default().budget_limits
        },
        ..AggregationPolicy::default()
    };
    assert!(matches!(
        aggregate_view(&partial, &capped_policy),
        Err(AggregateError::Budget(
            inventory_assessment::maps::budget::BudgetResource::OutputItems
        ))
    ));
    Ok(())
}

#[test]
fn verified_incoming_target_projects_to_aggregate_without_becoming_unresolved()
-> Result<(), Box<dyn std::error::Error>> {
    let first = key("resolved-target-0000")?;
    let second = key("resolved-target-0001")?;
    let source_key = key_in_scope(
        "210987654321",
        "us-east-1",
        edge_verification_fixtures::KIND,
        "resolved-source",
    )?;
    let nodes = [first.clone(), second.clone(), source_key.clone()];
    let source = endpoint_for_key(&source_key)?;
    let target = endpoint_for_key(&second)?;
    let reference = Reference::new(
        &ReferenceScope::new(
            second.account.as_str(),
            second.region.as_str(),
            second.kind.as_str(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        second.id.as_str(),
        &[second.kind.as_str()],
    )?;
    let edge = edge_verification_fixtures::resolved_outcome_for(
        source,
        "links",
        EdgeSource::ReviewedRule,
        reference,
        target,
        &["proof-a", "proof-b"],
    )?;
    let edge_rows = [edge];
    let source_graph = graph(&nodes, &edge_rows, SnapshotCoverage::Complete)?;
    let output = aggregate_view(
        &source_graph,
        &AggregationPolicy {
            member_threshold: 2,
            ..AggregationPolicy::default()
        },
    )?;
    let scene = prepare_aggregated_scene(&output)?;
    let route = scene
        .routes()
        .first()
        .ok_or("verified incoming route missing")?;
    assert_eq!(
        route.edge().resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    );
    assert_eq!(route.source_index(), 1);
    assert_ne!(route.destination_index(), Some(route.source_index()));
    assert_eq!(route.destination_index(), Some(0));
    assert_eq!(output.unresolved_edges(), 0);
    assert!(
        matches!(output.items().first(), Some(AggregatedItem::Aggregate(group)) if group.summary().unresolved_edges == 0)
    );
    assert_eq!(
        output.items().first().map(|item| match item {
            AggregatedItem::Aggregate(group) => group.count(),
            AggregatedItem::Individual(_) => 0,
        }),
        Some(2)
    );
    Ok(())
}

#[test]
fn bounded_production_projection_is_deterministic_for_generated_scopes() {
    use proptest::prelude::*;

    proptest!(|(counts in prop::collection::vec(1usize..=400, 1..5))| {
        let built = (|| -> Result<(), proptest::test_runner::TestCaseError> {
            let count = counts.iter().sum::<usize>();
            let nodes = generated_nodes(count).map_err(edge_verification_fixtures::prop_failure)?;
            let source = graph(&nodes, &[], SnapshotCoverage::Complete)
                .map_err(edge_verification_fixtures::prop_failure)?;
            let projected = aggregate_view(&source, &AggregationPolicy::default())
                .map_err(edge_verification_fixtures::prop_failure)?;
            prop_assert_eq!(projected.member_count(), count);
            prop_assert!(projected.members().iter().zip(source.nodes()).all(|(left, right)| std::ptr::eq(*left, *right)));
            let mut reversed = nodes.clone();
            reversed.reverse();
            let alternate = graph(&reversed, &[], SnapshotCoverage::Complete)
                .map_err(edge_verification_fixtures::prop_failure)?;
            let alternate_output = aggregate_view(&alternate, &AggregationPolicy::default())
                .map_err(edge_verification_fixtures::prop_failure)?;
            let first_scene = prepare_aggregated_scene(&projected)
                .map_err(edge_verification_fixtures::prop_failure)?;
            let alternate_scene = prepare_aggregated_scene(&alternate_output)
                .map_err(edge_verification_fixtures::prop_failure)?;
            let signature = |scene: &inventory_assessment::maps::scene::AggregationScene<'_, '_, '_>| {
                scene.nodes().iter().map(|node| {
                    let ids = match node.item() {
                        AggregatedItem::Aggregate(group) => group.members().iter().map(|member| member.id.as_str().to_owned()).collect(),
                        AggregatedItem::Individual(member) => vec![member.id.as_str().to_owned()],
                    };
                    (ids, node.x(), node.y())
                }).collect::<Vec<_>>()
            };
            prop_assert_eq!(signature(&first_scene), signature(&alternate_scene));
            let mut projected_members = Vec::new();
            for node in first_scene.nodes() {
                match node.item() {
                    AggregatedItem::Aggregate(group) => projected_members.extend(group.members().iter().copied()),
                    AggregatedItem::Individual(member) => projected_members.push(*member),
                }
            }
            prop_assert_eq!(projected_members.len(), count);
            prop_assert!(projected_members.windows(2).all(|pair| pair[0] < pair[1]));
            let projected_ids = projected_members.iter().map(|member| member.id.as_str()).collect::<Vec<_>>();
            let source_ids = source.nodes().iter().map(|member| member.id.as_str()).collect::<Vec<_>>();
            prop_assert_eq!(projected_ids, source_ids);
            let first: Vec<_> = projected.members().iter().map(|node| node.id.as_str()).collect();
            let second: Vec<_> = alternate_output.members().iter().map(|node| node.id.as_str()).collect();
            prop_assert_eq!(first, second);
            let first_layout = layout_graph(&source)
                .map_err(edge_verification_fixtures::prop_failure)?;
            let second_layout = layout_graph(&alternate)
                .map_err(edge_verification_fixtures::prop_failure)?;
            prop_assert_eq!(layout_signature(&first_layout), layout_signature(&second_layout));
            Ok(())
        })();
        built?;
    });
}

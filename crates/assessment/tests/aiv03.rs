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

use inventory_assessment::maps::global::{EdgeTopology, GlobalView, edge_topology, project_global};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, Resolution, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ResourceKey};
use inventory_core::record::Exclusions;

#[path = "../test_support/reference_records.rs"]
mod reference_records;

#[path = "aiv03/acceptance.rs"]
mod acceptance;
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv03/replay.rs"]
mod replay;

fn key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, region, kind, id)
}

fn endpoint<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::endpoint_with(account, region, kind, id)
}

fn reference<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Reference<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::reference_with(account, region, kind, id)
}

fn missing_resolved_claim_edge()
-> Result<ReferenceOutcome<'static>, inventory_assessment::snapshot::s05::CodecError> {
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let to = endpoint("222222222222", "eu-west-1", "aws::ec2::volume", "missing")?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("attaches", EdgeSource::Model),
        reference("222222222222", "eu-west-1", "aws::ec2::volume", "missing")?,
        to,
        &["unknown-target-fixture"],
    )
}

fn cross_region_edge()
-> Result<ReferenceOutcome<'static>, inventory_assessment::snapshot::s05::CodecError> {
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let to = endpoint("210987654321", "us-east-1", "aws::ec2::volume", "target")?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("attaches", EdgeSource::ReviewedRule),
        reference("210987654321", "us-east-1", "aws::ec2::volume", "target")?,
        to,
        &["cross-region-fixture"],
    )
}

fn verified_cross_region_edge() -> Result<ReferenceOutcome<'static>, Box<dyn std::error::Error>> {
    verified_cross_region_edge_with("attaches", "cross-region-fixture")
}

fn verified_same_region_edge() -> Result<ReferenceOutcome<'static>, Box<dyn std::error::Error>> {
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let to = endpoint("123456789012", "us-west-2", "aws::ec2::volume", "target")?;
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        "target-value",
        &[to.kind()],
    )?;
    let source_record =
        reference_records::record_for_term(RelationTargetMode::SelectedRootText, &[], "source")?;
    let target_record = reference_records::record_for_term(
        RelationTargetMode::SelectedFields,
        &[101],
        "target-value",
    )?;
    let observations = [
        Observation::new(
            from.resource_key()?,
            source_record,
            &Exclusions::none(),
            None,
        )?,
        Observation::new(to.resource_key()?, target_record, &Exclusions::none(), None)?,
    ];
    let mut entries = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    entries.sort_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new("attaches", EdgeSource::ReviewedRule),
        target,
        to,
        &(&evidence, &["same-region-fixture"]),
    )?)
}

fn verified_ambiguous_edge(
    from: Endpoint<'static>,
    target: Reference<'static>,
    candidates: &[Endpoint<'static>],
) -> Result<ReferenceOutcome<'static>, Box<dyn std::error::Error>> {
    let [first, second] = candidates else {
        return Err("ambiguous evidence requires two target candidates".into());
    };
    let observations = [
        reference_records::observation_for_endpoint(*first, &target)?,
        reference_records::observation_for_endpoint(*second, &target)?,
        reference_records::observation_for_endpoint(from, &target)?,
    ];
    let mut entries = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    entries.sort_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::ambiguous_with_evidence(
        from,
        &ReferenceRelation::new("attaches", EdgeSource::Model),
        target,
        candidates,
        &(&evidence, &["ambiguous-target-fixture"]),
    )?)
}

fn verified_cross_region_edge_with(
    relation: &'static str,
    evidence_key: &'static str,
) -> Result<ReferenceOutcome<'static>, Box<dyn std::error::Error>> {
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let to = endpoint("210987654321", "us-east-1", "aws::ec2::volume", "target")?;
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        "target-value",
        &[to.kind()],
    )?;
    let source_record =
        reference_records::record_for_term(RelationTargetMode::SelectedRootText, &[], "source")?;
    let target_record = reference_records::record_for_term(
        RelationTargetMode::SelectedFields,
        &[101],
        "target-value",
    )?;
    let source_observation = Observation::new(
        from.resource_key()?,
        source_record,
        &Exclusions::none(),
        None,
    )?;
    let target_observation =
        Observation::new(to.resource_key()?, target_record, &Exclusions::none(), None)?;
    let mut entries = [
        EndpointEvidence::new(&source_observation, &[]),
        EndpointEvidence::new(&target_observation, &[]),
    ];
    entries.sort_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        target,
        to,
        &(&evidence, &[evidence_key]),
    )?)
}

fn unknown_edge()
-> Result<ReferenceOutcome<'static>, inventory_assessment::snapshot::s05::CodecError> {
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new("attaches", EdgeSource::Model),
        reference("222222222222", "eu-west-1", "aws::ec2::volume", "missing")?,
        &["unknown-target-fixture"],
    )
}

fn cross_region_nodes() -> Result<[ResourceKey; 3], inventory_core::inventory::InventoryError> {
    Ok([
        key("123456789012", "us-west-2", "aws::ec2::instance", "source")?,
        key("210987654321", "us-east-1", "aws::ec2::volume", "target")?,
        key(
            "333333333333",
            "eu-west-1",
            "aws::s3::bucket",
            "unconnected",
        )?,
    ])
}

fn assert_cross_region_projection(
    view: &GlobalView<'_, '_>,
    expected_edges: &[(&str, &str)],
) -> Result<(), Box<dyn std::error::Error>> {
    let nodes = view.nodes().collect::<Vec<_>>();
    assert_eq!(nodes.len(), 3);
    assert_eq!(
        nodes
            .iter()
            .map(|node| (
                node.resource().account.as_str(),
                node.region().as_str(),
                node.resource().kind.as_str(),
                node.resource().id.as_str(),
            ))
            .collect::<Vec<_>>(),
        [
            ("123456789012", "us-west-2", "aws::ec2::instance", "source"),
            ("210987654321", "us-east-1", "aws::ec2::volume", "target"),
            (
                "333333333333",
                "eu-west-1",
                "aws::s3::bucket",
                "unconnected"
            ),
        ]
    );
    let edges = view.edges().collect::<Vec<_>>();
    assert_eq!(edges.len(), expected_edges.len());
    let from = endpoint("123456789012", "us-west-2", "aws::ec2::instance", "source")?;
    let to = endpoint("210987654321", "us-east-1", "aws::ec2::volume", "target")?;
    let mut unmatched = expected_edges.to_vec();
    for edge in &edges {
        assert_eq!(edge.topology(), EdgeTopology::CrossRegion);
        assert_eq!(edge.resolution_status(), ResolutionStatus::VerifiedResolved);
        let relationship = edge.relationship();
        let Some(evidence_key) = relationship.evidence_keys().first().copied() else {
            return Err("projected relation has no evidence identity".into());
        };
        let key = (relationship.relation(), evidence_key);
        let Some(position) = unmatched.iter().position(|expected| *expected == key) else {
            return Err("projected relation differs from the expected edge identity".into());
        };
        let (expected_relation, expected_evidence) = unmatched.remove(position);
        assert_eq!(relationship.from(), from);
        assert_eq!(relationship.relation(), expected_relation);
        assert_eq!(relationship.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(relationship.evidence_keys(), &[expected_evidence]);
        assert_eq!(relationship.claimed_resolution(), &Resolution::Resolved(to));
        assert_eq!(
            (
                relationship.target().account(),
                relationship.target().region(),
                relationship.target().kind(),
                relationship.target().value(),
                relationship.target().mode(),
                relationship.target().path(),
            ),
            (
                "210987654321",
                "us-east-1",
                "aws::ec2::volume",
                "target-value",
                RelationTargetMode::SelectedFields,
                &[101][..],
            )
        );
        let Some(projected) = relationship.edge() else {
            return Err("verified relation has no evidence-backed edge".into());
        };
        assert_eq!(projected.from(), from);
        assert_eq!(projected.to(), to);
        assert_eq!(projected.relation(), expected_relation);
        assert_eq!(projected.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(projected.evidence_keys(), &[expected_evidence]);
    }
    assert!(unmatched.is_empty());
    Ok(())
}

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

use inventory_assessment::maps::application::{
    ApplicationDependencyStatus, ApplicationResourceStatus, ApplicationView,
    ApplicationViewCoverage, ApplicationViewError,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage};
use inventory_assessment::ownership::app::{
    ApplicationEvidenceSource, ApplicationId, ApplicationMembershipEvidence,
    ApplicationMembershipInput, ApplicationProvenance, ApplicationRejection, ApplicationTarget,
    ApprovedMapping, CatalogCoverage, CatalogEntry, EvidenceCoverage, ServiceCatalogId,
    ServiceCatalogRef, ServiceId, SourceRef,
};
use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidenceSet, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "../test_support/reference_records.rs"]
mod reference_records;

const EDGE_KEYS: &[&str] = &["dependency-evidence-a", "dependency-evidence-b"];

type TestResult = Result<(), Box<dyn Error>>;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::instance_key(id)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_endpoint(id)
}

fn policy() -> Result<OwnershipPolicy, inventory_assessment::ownership::u01::PolicyError> {
    let configured = [
        ("ExplicitOverride", 0),
        ("Directory", 1),
        ("Iac", 2),
        ("Tags", 3),
        ("Stack", 4),
        ("Application", 5),
        ("DedicatedAccount", 6),
        ("OptInNaming", 7),
    ]
    .into_iter()
    .map(|(strategy, priority)| ConfiguredStrategy {
        strategy: strategy.to_owned(),
        priority,
    })
    .collect::<Vec<_>>();
    OwnershipPolicy::parse(&configured, "owner")
}

fn app_entry() -> Result<CatalogEntry, inventory_assessment::ownership::app::AppError> {
    Ok(CatalogEntry::new(
        ServiceCatalogId::parse("catalog:payments")?,
        ServiceId::parse("payments")?,
        ApplicationId::parse("application:payments")?,
        None,
        SourceRef::parse("catalog://payments")?,
    ))
}

fn catalog(
    entries: Vec<CatalogEntry>,
) -> Result<ServiceCatalogRef, inventory_assessment::ownership::app::AppError> {
    ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:payments")?,
        entries,
        CatalogCoverage::Complete,
    )
}

fn membership_input(
    resource: ResourceKey,
    entries: Vec<CatalogEntry>,
    mapping_coverage: EvidenceCoverage,
    stack_coverage: EvidenceCoverage,
) -> Result<ApplicationMembershipInput, inventory_assessment::ownership::app::AppError> {
    ApplicationMembershipInput::new(
        resource,
        "payments".to_owned(),
        ApplicationMembershipEvidence::new(
            entries,
            Vec::new(),
            Vec::new(),
            mapping_coverage,
            stack_coverage,
        ),
    )
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, inventory_assessment::maps::graph::GraphError> {
    aiv_common::canonical_graph(nodes, edges, coverage)
}

fn verified_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let observations = [
        reference_records::observation_for_endpoint(from, &target)?,
        reference_records::observation_for_endpoint(to, &target)?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| reference_records::endpoint_evidence(observation, &[]));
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
        &(&evidence, EDGE_KEYS),
    )?)
}

fn unverified_claim_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("calls", EdgeSource::Model),
        target,
        to,
        &["unverified-claim"],
    )
}

fn unresolved_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new("calls", EdgeSource::Model),
        target,
        &["unresolved-evidence"],
    )
}

#[test]
fn application_view_retains_membership_identity_and_verified_direction() -> TestResult {
    let app = app_entry()?;
    let catalog = catalog(vec![app.clone()])?;
    let nodes = [key("payments-a")?, key("payments-b")?, key("unknown-c")?];
    let inputs = [
        membership_input(
            nodes[0].clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            nodes[1].clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            nodes[2].clone(),
            Vec::new(),
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
    ];
    let forward = verified_edge(endpoint("payments-a")?, endpoint("payments-b")?, "calls")?;
    let unresolved = unresolved_edge(endpoint("unknown-c")?, endpoint("payments-a")?)?;
    let unverified = unverified_claim_edge(endpoint("payments-b")?, endpoint("unknown-c")?)?;
    let edges = [forward, unresolved, unverified];
    let canonical_graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let view = ApplicationView::from_inputs(
        &canonical_graph,
        &inputs,
        SnapshotCoverage::Complete,
        &catalog,
        &[],
        &[],
        &policy()?,
    )?;

    assert_eq!(view.coverage(), ApplicationViewCoverage::Complete);
    let membership = view.membership_edges().collect::<Vec<_>>();
    assert_eq!(membership.len(), 2);
    let mapping = ApprovedMapping::new(
        "mapping:appview".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("application:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("mapping://payments")?,
        true,
    )?;
    let mixed_nodes = [key("mapping-owner")?, key("catalog-only")?];
    let mixed_inputs = [
        ApplicationMembershipInput::new(
            mixed_nodes[0].clone(),
            "payments".to_owned(),
            ApplicationMembershipEvidence::new(
                Vec::new(),
                vec![mapping.clone()],
                Vec::new(),
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
        membership_input(
            mixed_nodes[1].clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
    ];
    let mixed_graph = graph(&mixed_nodes, &[], SnapshotCoverage::Complete)?;
    let mixed_view = ApplicationView::from_inputs(
        &mixed_graph,
        &mixed_inputs,
        SnapshotCoverage::Complete,
        &catalog,
        &[mapping],
        &[],
        &policy()?,
    )?;
    assert!(matches!(
        mixed_view.repository_ownership_for(&mixed_nodes[0], None, None),
        Some(
            inventory_assessment::ownership::u04::RepositoryOwnership::Assigned {
                application_id: "application:payments",
                provenance: ApplicationProvenance::ApprovedTagMapping {
                    mapping_id,
                    source_ref,
                },
                ..
            }
        ) if mapping_id == "mapping:appview" && source_ref.as_str() == "mapping://payments"
    ));
    assert_eq!(
        mixed_view.repository_ownership_for(
            &mixed_nodes[1],
            Some("application:forged"),
            Some("alice"),
        ),
        Some(
            inventory_assessment::ownership::u04::RepositoryOwnership::Unknown {
                tag: Some("application:forged"),
                author: Some("alice"),
            }
        )
    );
    assert_eq!(
        mixed_view.repository_ownership_for(&key("outside-graph")?, None, None),
        None
    );
    let unverified_mapping = ApprovedMapping::new(
        "mapping:appview".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("application:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("mapping://payments")?,
        false,
    )?;
    let unverified_inputs = [
        ApplicationMembershipInput::new(
            mixed_nodes[0].clone(),
            "payments".to_owned(),
            ApplicationMembershipEvidence::new(
                Vec::new(),
                vec![unverified_mapping.clone()],
                Vec::new(),
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
        mixed_inputs[1].clone(),
    ];
    let unverified_mapping_view = ApplicationView::from_inputs(
        &mixed_graph,
        &unverified_inputs,
        SnapshotCoverage::Complete,
        &catalog,
        std::slice::from_ref(&unverified_mapping),
        &[],
        &policy()?,
    )?;
    assert!(
        unverified_mapping_view
            .grouping()
            .rejected()
            .iter()
            .any(|rejection| {
                matches!(
                    rejection,
                    ApplicationRejection::UnverifiedMapping { resource, mapping_id }
                        if resource == &mixed_nodes[0] && mapping_id == "mapping:appview"
                )
            })
    );
    for resource in &mixed_nodes {
        assert_eq!(
            unverified_mapping_view.repository_ownership_for(
                resource,
                Some("forged"),
                Some("alice"),
            ),
            Some(
                inventory_assessment::ownership::u04::RepositoryOwnership::Unknown {
                    tag: Some("forged"),
                    author: Some("alice"),
                }
            )
        );
    }
    let catalog_only_mapping_view = ApplicationView::from_inputs(
        &mixed_graph,
        &mixed_inputs,
        SnapshotCoverage::Complete,
        &catalog,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(
        catalog_only_mapping_view.repository_ownership_for(&mixed_nodes[1], Some("forged"), None,),
        Some(
            inventory_assessment::ownership::u04::RepositoryOwnership::Unknown {
                tag: Some("forged"),
                author: None,
            }
        )
    );
    let partially_unobserved_nodes = [key("observed-a")?, key("unobserved-b")?];
    let partially_unobserved_inputs = [membership_input(
        partially_unobserved_nodes[0].clone(),
        Vec::new(),
        EvidenceCoverage::Complete,
        EvidenceCoverage::Complete,
    )?];
    let partially_unobserved_graph =
        graph(&partially_unobserved_nodes, &[], SnapshotCoverage::Complete)?;
    let partially_unobserved_view = ApplicationView::from_inputs(
        &partially_unobserved_graph,
        &partially_unobserved_inputs,
        SnapshotCoverage::Partial,
        &self::catalog(Vec::new())?,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(
        partially_unobserved_view.repository_ownership_for(
            &partially_unobserved_nodes[0],
            None,
            None,
        ),
        Some(
            inventory_assessment::ownership::u04::RepositoryOwnership::Unknown {
                tag: None,
                author: None,
            }
        )
    );
    assert_eq!(
        partially_unobserved_view.repository_ownership_for(
            &partially_unobserved_nodes[1],
            None,
            None,
        ),
        None
    );
    assert!(matches!(
        partially_unobserved_view.status_for(&partially_unobserved_nodes[1]),
        Some(ApplicationResourceStatus::NotObserved)
    ));
    let evaluated_unknown_node = key("evaluated-unknown")?;
    let evaluated_unknown_nodes = [evaluated_unknown_node.clone()];
    let evaluated_unknown_graph = graph(&evaluated_unknown_nodes, &[], SnapshotCoverage::Complete)?;
    let evaluated_unknown_input = [membership_input(
        evaluated_unknown_node.clone(),
        Vec::new(),
        EvidenceCoverage::Complete,
        EvidenceCoverage::Complete,
    )?];
    let evaluated_unknown_view = ApplicationView::from_inputs(
        &evaluated_unknown_graph,
        &evaluated_unknown_input,
        SnapshotCoverage::Complete,
        &self::catalog(Vec::new())?,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(
        evaluated_unknown_view.repository_ownership_for(
            &evaluated_unknown_node,
            Some("application:ambiguous"),
            Some("alice"),
        ),
        Some(
            inventory_assessment::ownership::u04::RepositoryOwnership::Unknown {
                tag: Some("application:ambiguous"),
                author: Some("alice"),
            }
        )
    );
    assert!(membership.iter().any(|edge| {
        edge.resource() == &nodes[0]
            && edge.member().resource() == &nodes[0]
            && edge.group().application_id().as_str() == "application:payments"
            && matches!(
                edge.provenance(),
                ApplicationProvenance::DeclaredServiceCatalog { .. }
            )
    }));
    assert!(membership.iter().any(|edge| edge.resource() == &nodes[1]));
    assert!(matches!(
        view.status_for(&nodes[2]),
        Some(ApplicationResourceStatus::OutsideApplicationGroups)
    ));

    let dependencies = view.dependency_edges().collect::<Vec<_>>();
    let references = view.dependencies().collect::<Vec<_>>();
    assert!(
        references.iter().any(|dependency| {
            dependency.status() == ApplicationDependencyStatus::UnverifiedClaim
        })
    );
    assert_eq!(references.len(), 3);
    let verified_reference = references
        .iter()
        .find(|dependency| dependency.status() == ApplicationDependencyStatus::Verified)
        .ok_or("verified reference missing")?;
    assert_eq!(verified_reference.source().id(), "payments-a");
    assert_eq!(verified_reference.target().value(), "payments-b");
    assert_eq!(
        verified_reference.edge().map(|edge| edge.to().id()),
        Some("payments-b")
    );
    let unresolved_reference = references
        .iter()
        .find(|dependency| dependency.status() == ApplicationDependencyStatus::Unresolved)
        .ok_or("unresolved reference missing")?;
    assert_eq!(unresolved_reference.source().id(), "unknown-c");
    assert_eq!(unresolved_reference.target().value(), "payments-a");
    let unverified_reference = references
        .iter()
        .find(|dependency| dependency.status() == ApplicationDependencyStatus::UnverifiedClaim)
        .ok_or("unverified claim missing")?;
    assert_eq!(unverified_reference.source().id(), "payments-b");
    assert_eq!(unverified_reference.target().value(), "unknown-c");
    assert_eq!(dependencies.len(), 1);
    let dependency = dependencies.first().ok_or("verified edge missing")?;
    assert_eq!(dependency.from().id(), "payments-a");
    assert_eq!(dependency.to().id(), "payments-b");
    assert_eq!(dependency.relation(), "calls");
    assert_eq!(dependency.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(dependency.evidence_keys(), EDGE_KEYS);
    Ok(())
}

#[test]
fn verified_dependency_preserves_full_identity_across_colliding_resource_ids() -> TestResult {
    let from = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("shared-id")?,
    };
    let to = ResourceKey {
        account: AccountId::parse("210987654321")?,
        region: Region::parse("eu-west-1")?,
        kind: Kind::parse("aws::s3::bucket")?,
        id: ResourceId::parse("shared-id")?,
    };
    let app = app_entry()?;
    let catalog = catalog(vec![app.clone()])?;
    let inputs = [
        membership_input(
            from.clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            to.clone(),
            vec![app],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
    ];
    let edge = verified_edge(
        Endpoint::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "shared-id",
        )?,
        Endpoint::new("210987654321", "eu-west-1", "aws::s3::bucket", "shared-id")?,
        "calls",
    )?;
    let edges = [edge];
    let nodes = [from, to];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let view = ApplicationView::from_inputs(
        &graph,
        &inputs,
        SnapshotCoverage::Complete,
        &catalog,
        &[],
        &[],
        &policy()?,
    )?;

    let dependencies = view.dependency_edges().collect::<Vec<_>>();
    assert_eq!(dependencies.len(), 1);
    let dependency = dependencies.first().ok_or("verified edge missing")?;
    let source = dependency.from();
    assert_eq!(source.account(), "123456789012");
    assert_eq!(source.region(), "us-east-1");
    assert_eq!(source.kind(), "aws::ec2::instance");
    assert_eq!(source.id(), "shared-id");
    let target = dependency.to();
    assert_eq!(target.account(), "210987654321");
    assert_eq!(target.region(), "eu-west-1");
    assert_eq!(target.kind(), "aws::s3::bucket");
    assert_eq!(target.id(), "shared-id");
    assert_eq!(dependency.relation(), "calls");
    Ok(())
}

#[test]
fn partial_membership_evidence_is_indeterminate_not_a_nonmember() -> TestResult {
    let app = app_entry()?;
    let catalog = catalog(vec![app.clone()])?;
    let nodes = [key("payments-a")?, key("payments-b")?, key("unknown-c")?];
    let inputs = [
        membership_input(
            nodes[0].clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            nodes[1].clone(),
            vec![app],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            nodes[2].clone(),
            Vec::new(),
            EvidenceCoverage::Partial,
            EvidenceCoverage::Complete,
        )?,
    ];
    let edges = [];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let view = ApplicationView::from_inputs(
        &graph,
        &inputs,
        SnapshotCoverage::Complete,
        &catalog,
        &[],
        &[],
        &policy()?,
    )?;

    assert_eq!(view.coverage(), ApplicationViewCoverage::Partial);
    assert_eq!(
        view.evidence_coverage(ApplicationEvidenceSource::ApprovedTagMapping),
        EvidenceCoverage::Partial
    );
    assert!(matches!(
        view.status_for(&nodes[2]),
        Some(ApplicationResourceStatus::Indeterminate)
    ));
    assert!(view.has_evidence_gaps_for(&nodes[2]));
    assert_eq!(view.membership_edges().count(), 2);
    Ok(())
}

#[test]
fn valid_grouping_then_rejected_catalog_claim_is_indeterminate_without_stale_membership()
-> TestResult {
    let app = app_entry()?;
    let catalog = catalog(vec![app.clone()])?;
    let nodes = [key("payments-a")?, key("payments-b")?, key("payments-c")?];
    let valid = [
        membership_input(
            nodes[0].clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            nodes[1].clone(),
            vec![app.clone()],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
    ];
    let rejected = [membership_input(
        nodes[2].clone(),
        vec![app.clone()],
        EvidenceCoverage::Complete,
        EvidenceCoverage::Complete,
    )?];
    let graph = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let approved = ApplicationView::from_inputs(
        &graph,
        &valid,
        SnapshotCoverage::Partial,
        &catalog,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(approved.membership_edges().count(), 2);
    assert!(matches!(
        approved.status_for(&nodes[0]),
        Some(ApplicationResourceStatus::Grouped(_))
    ));
    assert!(matches!(
        ApplicationView::from_inputs(
            &graph,
            &valid,
            SnapshotCoverage::Complete,
            &catalog,
            &[],
            &[],
            &policy()?,
        ),
        Err(ApplicationViewError::MissingInput(resource)) if resource == nodes[2]
    ));

    let rejected_catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:payments")?,
        Vec::new(),
        CatalogCoverage::Complete,
    )?;
    let adverse = ApplicationView::from_inputs(
        &graph,
        &rejected,
        SnapshotCoverage::Partial,
        &rejected_catalog,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(adverse.membership_edges().count(), 0);
    assert_eq!(adverse.catalog_coverage(), CatalogCoverage::Complete);
    assert_eq!(
        adverse.evidence_coverage(ApplicationEvidenceSource::ServiceCatalog),
        EvidenceCoverage::Complete
    );
    assert!(matches!(
        adverse.status_for(&nodes[2]),
        Some(ApplicationResourceStatus::Indeterminate)
    ));
    assert_eq!(adverse.grouping().groups().len(), 0);
    assert!(matches!(
        adverse.grouping().rejected().first(),
        Some(ApplicationRejection::UndeclaredCatalogEntry { resource, .. }) if resource == &nodes[2]
    ));
    Ok(())
}

#[test]
fn complete_empty_membership_is_distinct_from_omitted_input() -> TestResult {
    let nodes = [key("outside-a")?, key("outside-b")?];
    let inputs = [
        membership_input(
            nodes[0].clone(),
            Vec::new(),
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
        membership_input(
            nodes[1].clone(),
            Vec::new(),
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
    ];
    let complete_catalog = catalog(Vec::new())?;
    let edges = [];
    let complete_graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let complete = ApplicationView::from_inputs(
        &complete_graph,
        &inputs,
        SnapshotCoverage::Complete,
        &complete_catalog,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(complete.groups().len(), 0);
    assert_eq!(complete.nonmembers().count(), 2);
    assert_eq!(complete.coverage(), ApplicationViewCoverage::Complete);

    let empty_nodes = [];
    let empty_inputs = [];
    let empty_graph = graph(&empty_nodes, &edges, SnapshotCoverage::Complete)?;
    let empty_catalog = catalog(Vec::new())?;
    let empty = ApplicationView::from_inputs(
        &empty_graph,
        &empty_inputs,
        SnapshotCoverage::Complete,
        &empty_catalog,
        &[],
        &[],
        &policy()?,
    )?;
    assert!(empty.groups().is_empty());
    assert_eq!(empty.coverage(), ApplicationViewCoverage::Complete);
    assert_eq!(empty.nonmembers().count(), 0);

    let omitted = [inputs[0].clone()];
    assert!(matches!(
        ApplicationView::from_inputs(
            &complete_graph,
            &omitted,
            SnapshotCoverage::Complete,
            &complete_catalog,
            &[],
            &[],
            &policy()?,
        ),
        Err(ApplicationViewError::MissingInput(_))
    ));
    let partial = ApplicationView::from_inputs(
        &complete_graph,
        &omitted,
        SnapshotCoverage::Partial,
        &complete_catalog,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(partial.coverage(), ApplicationViewCoverage::Partial);
    assert!(matches!(
        partial.status_for(&nodes[1]),
        Some(ApplicationResourceStatus::NotObserved)
    ));
    assert!(matches!(
        partial.status_for(&nodes[0]),
        Some(ApplicationResourceStatus::Indeterminate)
    ));
    Ok(())
}

#[test]
fn conflicting_service_membership_is_indeterminate_not_nonmembership() -> TestResult {
    let first_mapping = ApprovedMapping::new(
        "mapping:left".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("application:left")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("mapping://left")?,
        true,
    )?;
    let second_mapping = ApprovedMapping::new(
        "mapping:right".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("application:right")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("mapping://right")?,
        true,
    )?;
    let mappings = [first_mapping.clone(), second_mapping.clone()];
    let nodes = [key("conflict-a")?, key("conflict-b")?, key("outside-c")?];
    let inputs = [
        ApplicationMembershipInput::new(
            nodes[0].clone(),
            "payments".to_owned(),
            ApplicationMembershipEvidence::new(
                Vec::new(),
                vec![first_mapping],
                Vec::new(),
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
        ApplicationMembershipInput::new(
            nodes[1].clone(),
            "payments".to_owned(),
            ApplicationMembershipEvidence::new(
                Vec::new(),
                vec![second_mapping],
                Vec::new(),
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
        membership_input(
            nodes[2].clone(),
            Vec::new(),
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        )?,
    ];
    let graph = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let view = ApplicationView::from_inputs(
        &graph,
        &inputs,
        SnapshotCoverage::Complete,
        &catalog(Vec::new())?,
        &mappings,
        &[],
        &policy()?,
    )?;

    assert!(view.grouping().groups().is_empty());
    assert!(view.grouping().rejected().iter().any(|rejection| matches!(
        rejection,
        ApplicationRejection::ConflictingServiceMembership { resources, .. }
            if resources.iter().any(|resource| resource == &nodes[0])
                && resources.iter().any(|resource| resource == &nodes[1])
    )));
    assert!(matches!(
        view.status_for(&nodes[0]),
        Some(ApplicationResourceStatus::Indeterminate)
    ));
    assert!(matches!(
        view.status_for(&nodes[1]),
        Some(ApplicationResourceStatus::Indeterminate)
    ));
    assert!(matches!(
        view.status_for(&nodes[2]),
        Some(ApplicationResourceStatus::OutsideApplicationGroups)
    ));
    assert_eq!(view.repository_ownership_for(&nodes[0], None, None), None);
    assert_eq!(view.repository_ownership_for(&nodes[1], None, None), None);
    assert_eq!(view.coverage(), ApplicationViewCoverage::Partial);
    Ok(())
}

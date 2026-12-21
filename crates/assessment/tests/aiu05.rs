use inventory_assessment::evidence::fact::Eligibility;
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::inherited_ownership::{
    InheritedOwnershipPublication, InheritedOwnershipQuery, InheritedOwnershipStatus,
};
use inventory_assessment::ownership::app::{
    ApplicationId, ApplicationMembershipInput, ApprovedMapping, CatalogCoverage, CatalogEntry,
    EvidenceCoverage, ServiceCatalogId, ServiceCatalogRef, ServiceId, SourceRef,
    group_applications,
};
use inventory_assessment::ownership::report::{CoverageAsset, CoverageClass, OwnershipReport};
use inventory_assessment::report::compose::compose_report_with_ownership;
use inventory_assessment::report::filter::{ReportFilter, ResourceMetadata};
use inventory_assessment::report::ownership_coverage::OwnershipCoverageBinding;
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;

use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::ownership::u02::{DirectOwnerQuery, OwnerId, TagKey, TagObservationRef};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, DirectoryScope, InheritanceEdge, InheritanceRelation,
    ServiceOwnerDirectoryFact, SharedAccountOptIn,
};
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey, ScopeOutcome, Tag, TagCoverage,
    TagObservation,
};
use std::error::Error;

fn resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("111122223333")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn policy() -> Result<OwnershipPolicy, Box<dyn Error>> {
    let names = [
        "ExplicitOverride",
        "Directory",
        "Iac",
        "Tags",
        "Stack",
        "Application",
        "DedicatedAccount",
        "OptInNaming",
    ];
    let entries = names
        .iter()
        .enumerate()
        .map(|(priority, strategy)| ConfiguredStrategy {
            strategy: (*strategy).to_owned(),
            priority: u8::try_from(priority).expect("bounded fixture rank"),
        })
        .collect::<Vec<_>>();
    Ok(OwnershipPolicy::parse(&entries, "owner")?)
}

#[test]
fn shared_service_coverage_is_stable_and_failed_tag_evidence_is_unavailable()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "payments-svc")?;
    let owner_resource = resource("aws::team::owner", "payments-owner")?;
    let nodes = [service.clone(), owner_resource.clone()];
    let graph_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&graph_input)?;
    let edges = [InheritanceEdge::new(
        service.clone(),
        owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )];
    let facts = [ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        owner_resource.clone(),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:payments")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let complete_observation =
        TagObservation::dedicated(service.clone(), TagCoverage::Complete, Vec::<Tag>::new())?;
    let failed_observation =
        TagObservation::dedicated(service.clone(), TagCoverage::Failed, Vec::<Tag>::new())?;
    let conflicting_observation = TagObservation::dedicated(
        service.clone(),
        TagCoverage::Complete,
        vec![
            Tag::new("owner", "team-blue")?,
            Tag::new("team", "team-green")?,
        ],
    )?;
    let keys = [TagKey::parse("owner")?];
    let complete_direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: Vec::from(keys.clone()).into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&complete_observation)),
    }];
    let failed_direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: Vec::from(keys).into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&failed_observation)),
    }];
    let conflicting_keys = [TagKey::parse("owner")?, TagKey::parse("team")?];
    let conflicting_direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: Vec::from(conflicting_keys).into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&conflicting_observation)),
    }];
    let opt_in = SharedAccountOptIn::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("shared-opt-in:approved")?,
        ScopeOutcome::Complete,
    )?;
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let good = InheritedOwnershipQuery {
        resource: &service,
        account_class: AccountClass::Shared,
        allowed_relations: &allowed,
        graph_coverage: ScopeOutcome::Complete,
        max_hops: 1,
        policy: &policy,
        edges: &edges,
        direct_owner_queries: &complete_direct,
        directory_facts: &facts,
        shared_opt_in: Some(&opt_in),
    };
    let adverse = InheritedOwnershipQuery {
        direct_owner_queries: &failed_direct,
        ..good
    };
    let conflicting_query = InheritedOwnershipQuery {
        account_class: AccountClass::Dedicated,
        direct_owner_queries: &conflicting_direct,
        edges: &[],
        directory_facts: &[],
        shared_opt_in: None,
        ..good
    };
    let unavailable_query = InheritedOwnershipQuery {
        account_class: AccountClass::Dedicated,
        direct_owner_queries: &failed_direct,
        shared_opt_in: None,
        ..good
    };
    let not_assigned_query = InheritedOwnershipQuery {
        account_class: AccountClass::Shared,
        shared_opt_in: None,
        ..good
    };
    let unowned_query = InheritedOwnershipQuery {
        account_class: AccountClass::Dedicated,
        edges: &[],
        directory_facts: &[],
        shared_opt_in: None,
        ..good
    };
    let mut publication = InheritedOwnershipPublication::default();
    publication.replace(&graph, &good)?;
    let accepted = publication.get().expect("accepted view").clone();
    assert_eq!(accepted.status(), InheritedOwnershipStatus::Assigned);
    let service_id = ServiceId::parse("payments")?;
    let app_id = ApplicationId::parse("app:payments")?;
    let catalog_id = ServiceCatalogId::parse("catalog:payments")?;
    let app_source = SourceRef::parse("catalog:payments")?;
    let declaration = CatalogEntry::new(
        catalog_id.clone(),
        service_id.clone(),
        app_id.clone(),
        None,
        app_source.clone(),
    );
    let mapping = ApprovedMapping::new(
        "mapping:payments".to_owned(),
        app_id,
        service_id.clone(),
        None,
        app_source,
        true,
    )?;
    let membership = ApplicationMembershipInput::new(
        service.clone(),
        "payments-service".to_owned(),
        vec![declaration.clone()],
        vec![mapping],
        vec![],
        EvidenceCoverage::Complete,
        EvidenceCoverage::Complete,
    )?;
    let app_catalog =
        ServiceCatalogRef::new(catalog_id, vec![declaration], CatalogCoverage::Complete)?;
    let application_groups = group_applications(&[membership], &app_catalog, &[], &[], &policy()?)?;
    let service_group = application_groups
        .groups()
        .first()
        .ok_or("missing service group")?;
    let inventory_coverage = [ResourceCoverageEvidence::new(
        &service,
        Eligibility::Eligible,
        true,
        b"inventory://service",
    )];
    let mut report_builder = ViewBuilder::new();
    report_builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &inventory_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let report_view = report_builder.finish();
    let metadata = [ResourceMetadata::new(&service, Some(&service_id), None)];
    let report_accounts = [service.account.clone()];
    let report_resources = [service.id.clone()];
    let redaction = RedactionPolicy::new(&report_accounts, &report_resources, &[]);
    let inventory_template = Template::parse(&["inventory"])?;
    let accepted_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    let composed = compose_report_with_ownership(
        &report_view,
        &inventory_template,
        ReportFilter::default(),
        &metadata,
        &redaction,
        &[accepted_binding],
    )?;
    let composed_coverage = composed
        .ownership_coverage()
        .ok_or("missing ownership coverage")?;
    let accepted_report = OwnershipReport::from_assets(&[CoverageAsset {
        service: &service_id,
        deployed: true,
        eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(accepted_report.coverage().total.inferred, 1);
    assert_eq!(accepted_report.coverage().services.len(), 1);
    assert_eq!(
        accepted_report
            .coverage()
            .teams
            .iter()
            .map(|team| team.team.as_str())
            .collect::<Vec<_>>(),
        ["team-blue"]
    );
    assert_eq!(
        accepted_report.coverage().services[0].service.as_str(),
        "payments"
    );
    assert_eq!(
        accepted_report.coverage().total.denominator,
        accepted_report.coverage().total.known
            + accepted_report.coverage().total.inferred
            + accepted_report.coverage().total.conflicting
            + accepted_report.coverage().total.unmapped
            + accepted_report.coverage().total.unavailable
            + accepted_report.coverage().total.not_assigned
    );
    let rendered = accepted_report.render();
    assert_eq!(composed_coverage, rendered);
    let mismatched_service = inventory_core::inventory::ServiceId::parse("other-service")?;
    let mismatched_metadata = [ResourceMetadata::new(
        &service,
        Some(&mismatched_service),
        None,
    )];
    assert!(matches!(
        compose_report_with_ownership(
            &report_view,
            &inventory_template,
            ReportFilter::default(),
            &mismatched_metadata,
            &redaction,
            &[accepted_binding],
        ),
        Err(inventory_assessment::report::compose::ComposeError::OwnershipCoverage(
            inventory_assessment::report::ownership_coverage::OwnershipCoverageError::MetadataServiceMismatch
        ))
    ));
    assert!(
        rendered.contains(
            "service\t\"payments\"\tdenominator=1\tknown=0/1(0.00%)\tinferred=1/1(100.00%)"
        )
    );
    assert!(
        rendered.contains(
            "team\t\"team-blue\"\tdenominator=1\tknown=0/1(0.00%)\tinferred=1/1(100.00%)"
        )
    );
    publication.replace(&graph, &good)?;
    let repeated = OwnershipReport::from_assets(&[CoverageAsset {
        service: &service_id,
        deployed: true,
        eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(repeated.render(), rendered);

    publication.replace(&graph, &adverse)?;
    let failed = publication
        .get()
        .expect("failed read has an explicit outcome");
    assert_eq!(failed.status(), InheritedOwnershipStatus::Unknown);
    assert!(failed.owner().is_none());
    let adverse_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    let adverse_composed = compose_report_with_ownership(
        &report_view,
        &inventory_template,
        ReportFilter::default(),
        &metadata,
        &redaction,
        &[adverse_binding],
    )?;
    let adverse_report = OwnershipReport::from_assets(&[CoverageAsset {
        service: &service_id,
        deployed: true,
        eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(adverse_report.coverage().total.unavailable, 1);
    assert_eq!(adverse_report.coverage().total.unmapped, 0);
    assert_eq!(
        adverse_report.coverage().total.denominator,
        adverse_report.coverage().total.known
            + adverse_report.coverage().total.inferred
            + adverse_report.coverage().total.conflicting
            + adverse_report.coverage().total.unmapped
            + adverse_report.coverage().total.unavailable
            + adverse_report.coverage().total.not_assigned
    );
    let adverse_rendered = adverse_report.render();
    assert_eq!(
        adverse_composed.ownership_coverage(),
        Some(adverse_rendered.as_str())
    );
    assert!(adverse_rendered.contains("service\t\"payments\"\tdenominator=1\tknown=0/1(0.00%)\tinferred=0/1(0.00%)\tconflicting=0/1(0.00%)\tunmapped=0/1(0.00%)\tunavailable=1/1(100.00%)"));
    assert!(!adverse_rendered.contains("\nteam\t"));

    publication.replace(&graph, &good)?;
    let recovered_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    let recovered_composed = compose_report_with_ownership(
        &report_view,
        &inventory_template,
        ReportFilter::default(),
        &metadata,
        &redaction,
        &[recovered_binding],
    )?;
    let recovered_report = OwnershipReport::from_assets(&[CoverageAsset {
        service: &service_id,
        deployed: true,
        eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(recovered_report.render(), rendered);
    assert_eq!(
        recovered_composed.ownership_coverage(),
        Some(rendered.as_str())
    );

    publication.replace(&graph, &conflicting_query)?;
    let conflict = publication
        .get()
        .expect("conflict outcome is explicit")
        .clone();
    assert_eq!(conflict.status(), InheritedOwnershipStatus::Conflicting);
    assert!(conflict.owner().is_none());
    let conflict_report = OwnershipReport::from_assets(&[CoverageAsset {
        service: &service_id,
        deployed: true,
        eligible: true,
        ownership: Some(&conflict),
    }]);
    assert_eq!(conflict_report.coverage().total.denominator, 1);
    assert_eq!(conflict_report.coverage().total.conflicting, 1);
    assert_eq!(
        conflict_report.coverage().total.known
            + conflict_report.coverage().total.inferred
            + conflict_report.coverage().total.conflicting
            + conflict_report.coverage().total.unmapped
            + conflict_report.coverage().total.unavailable
            + conflict_report.coverage().total.not_assigned,
        1
    );
    assert!(conflict_report.coverage().teams.is_empty());
    publication.replace(&graph, &unavailable_query)?;
    let unknown = publication
        .get()
        .expect("failed read remains explicitly unknown")
        .clone();
    assert_eq!(unknown.status(), InheritedOwnershipStatus::Unknown);
    let mixed_report = OwnershipReport::from_assets(&[
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&accepted),
        },
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&conflict),
        },
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&unknown),
        },
        CoverageAsset {
            service: &service_id,
            deployed: false,
            eligible: true,
            ownership: Some(&accepted),
        },
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: false,
            ownership: Some(&accepted),
        },
    ]);
    let mixed = mixed_report.coverage();
    assert_eq!(mixed.total.denominator, 3);
    assert_eq!(
        (
            mixed.total.inferred,
            mixed.total.conflicting,
            mixed.total.unavailable
        ),
        (1, 1, 1)
    );
    assert_eq!(mixed.services.len(), 1);
    assert_eq!(mixed.services[0].service.as_str(), "payments");
    assert_eq!(mixed.services[0].counts.denominator, 3);
    assert_eq!(
        (
            mixed.services[0].counts.inferred,
            mixed.services[0].counts.conflicting,
            mixed.services[0].counts.unavailable,
            mixed.services[0].counts.not_assigned
        ),
        (1, 1, 1, 0),
    );
    assert_eq!(
        mixed.total.known
            + mixed.total.inferred
            + mixed.total.conflicting
            + mixed.total.unmapped
            + mixed.total.unavailable
            + mixed.total.not_assigned,
        mixed.total.denominator
    );
    assert_eq!(mixed.teams.len(), 1);
    assert_eq!(mixed.teams[0].team.as_str(), "team-blue");
    let mixed_rendered = mixed_report.render();
    assert!(mixed_rendered.contains("total\t\"all\"\tdenominator=3\tknown=0/3(0.00%)\tinferred=1/3(33.33%)\tconflicting=1/3(33.33%)\tunmapped=0/3(0.00%)\tunavailable=1/3(33.33%)\tnot_assigned=0/3(0.00%)"));
    assert!(mixed_rendered.contains("service\t\"payments\"\tdenominator=3\tknown=0/3(0.00%)\tinferred=1/3(33.33%)\tconflicting=1/3(33.33%)\tunmapped=0/3(0.00%)\tunavailable=1/3(33.33%)\tnot_assigned=0/3(0.00%)"));
    assert_eq!(mixed_report.coverage().services[0].counts.denominator, 3);
    assert!(
        mixed_rendered.contains(
            "team\t\"team-blue\"\tdenominator=1\tknown=0/1(0.00%)\tinferred=1/1(100.00%)"
        )
    );
    publication.replace(&graph, &unowned_query)?;
    let unowned = publication.get().ok_or("unowned view missing")?;
    assert_eq!(unowned.status(), InheritedOwnershipStatus::Unowned);
    assert!(unowned.owner().is_none());
    let unowned_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    let unowned_composed = compose_report_with_ownership(
        &report_view,
        &inventory_template,
        ReportFilter::default(),
        &metadata,
        &redaction,
        &[unowned_binding],
    )?;
    let unowned_coverage = unowned_composed
        .ownership_coverage()
        .ok_or("unowned report missing")?;
    assert!(unowned_coverage.contains("unmapped=1/1(100.00%)"));
    assert!(!unowned_coverage.contains("team\t"));

    publication.replace(&graph, &not_assigned_query)?;
    let not_assigned = publication
        .get()
        .expect("shared account remains not assigned without opt-in")
        .clone();
    assert_eq!(not_assigned.status(), InheritedOwnershipStatus::NotAssigned);
    assert!(not_assigned.owner().is_none());
    let with_unassigned_report = OwnershipReport::from_assets(&[
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&accepted),
        },
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&conflict),
        },
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&unknown),
        },
        CoverageAsset {
            service: &service_id,
            deployed: true,
            eligible: true,
            ownership: Some(&not_assigned),
        },
    ]);
    let with_unassigned = with_unassigned_report.coverage();
    assert_eq!(with_unassigned.total.denominator, 4);
    assert_eq!(with_unassigned.services.len(), 1);
    assert_eq!(with_unassigned.services[0].service.as_str(), "payments");
    assert_eq!(with_unassigned.services[0].counts.not_assigned, 1);
    assert_eq!(with_unassigned.services[0].counts.denominator, 4);
    assert!(with_unassigned_report.render().contains("service\t\"payments\"\tdenominator=4\tknown=0/4(0.00%)\tinferred=1/4(25.00%)\tconflicting=1/4(25.00%)\tunmapped=0/4(0.00%)\tunavailable=1/4(25.00%)\tnot_assigned=1/4(25.00%)"));
    assert_eq!(with_unassigned.total.not_assigned, 1);
    assert_eq!(
        (
            with_unassigned.total.inferred,
            with_unassigned.total.conflicting,
            with_unassigned.total.unavailable
        ),
        (1, 1, 1)
    );
    assert_eq!(
        with_unassigned.total.known
            + with_unassigned.total.inferred
            + with_unassigned.total.conflicting
            + with_unassigned.total.unmapped
            + with_unassigned.total.unavailable
            + with_unassigned.total.not_assigned,
        with_unassigned.total.denominator
    );
    let empty_report = OwnershipReport::from_assets(&[]);
    let empty = empty_report.coverage();
    let empty_view = ViewBuilder::new().finish();
    let empty_composed = compose_report_with_ownership(
        &empty_view,
        &Template::empty(),
        ReportFilter::default(),
        &[],
        &redaction,
        &[],
    )?;
    let empty_rendered = empty_composed
        .ownership_coverage()
        .ok_or("empty coverage missing")?;
    assert!(empty_rendered.contains("denominator=0\tknown=N/A"));
    assert!(empty_report.render().contains("denominator=0\tknown=N/A"));
    assert_eq!(empty.services.len(), 0);
    assert_eq!(empty.teams.len(), 0);
    assert_eq!(empty.total.rate(CoverageClass::Known), None);
    let mismatched =
        OwnershipCoverageBinding::from_group(&owner_resource, service_group, true, Some(unowned));
    assert!(matches!(
        mismatched,
        Err(inventory_assessment::report::ownership_coverage::OwnershipCoverageError::ResourceOutsideServiceGroup)
    ));
    let unrelated_query = InheritedOwnershipQuery {
        resource: &owner_resource,
        account_class: AccountClass::Dedicated,
        edges: &[],
        direct_owner_queries: &[],
        directory_facts: &[],
        shared_opt_in: None,
        ..good
    };
    let unrelated_view =
        inventory_assessment::maps::inherited_ownership::InheritedOwnershipView::resolve(
            &graph,
            &unrelated_query,
        )?;
    let mismatched_ownership =
        OwnershipCoverageBinding::from_group(&service, service_group, true, Some(&unrelated_view));
    assert!(matches!(
        mismatched_ownership,
        Err(inventory_assessment::report::ownership_coverage::OwnershipCoverageError::OwnershipResourceMismatch)
    ));
    Ok(())
}

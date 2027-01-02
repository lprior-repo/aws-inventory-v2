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

use inventory_assessment::evidence::fact::Eligibility;
use inventory_assessment::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::inherited_ownership::{
    InheritedOwnershipPublication, InheritedOwnershipQuery, InheritedOwnershipStatus,
};
use inventory_assessment::ownership::app::{
    ApplicationId, ApplicationMembershipEvidence, ApplicationMembershipInput, ApplicationTarget,
    ApprovedMapping, CatalogCoverage, CatalogEntry, EvidenceCoverage, ServiceCatalogId,
    ServiceCatalogRef, ServiceId, SourceRef as AppSourceRef, group_applications,
};
use inventory_assessment::ownership::report::{CoverageAsset, CoverageClass, OwnershipReport};
use inventory_assessment::report::compose::compose_report_with_ownership;
use inventory_assessment::report::filter::{ReportFilter, ResourceMetadata};
use inventory_assessment::report::ownership_coverage::OwnershipCoverageBinding;
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;

use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::ownership::u02::{
    DirectOwnerQuery, OwnerId, SourceRef as OwnershipSourceRef, TagKey, TagObservationRef,
};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, DirectoryOwner, DirectoryScope, InheritanceEdge,
    InheritanceRelation, ServiceOwnerDirectoryFact, SharedAccountOptIn,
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
    let entries = (0_u8..)
        .zip(names)
        .map(|(priority, strategy)| ConfiguredStrategy {
            strategy: strategy.to_owned(),
            priority,
        })
        .collect::<Vec<_>>();
    Ok(OwnershipPolicy::parse(&entries, "owner")?)
}

#[test]
fn shared_service_coverage_is_stable_and_failed_tag_evidence_is_unavailable()
-> Result<(), Box<dyn Error>> {
    macro_rules! assert_eq {
        ($left:expr, $right:expr, $($message:tt)+) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(format!(
                    "assertion failed: left == right\n  left: {left:?}\n right: {right:?}\n{}",
                    format!($($message)+)
                )
                .into());
            }
        }};
        ($left:expr, $right:expr $(,)?) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(format!(
                    "assertion failed: left == right\n  left: {left:?}\n right: {right:?}"
                )
                .into());
            }
        }};
    }
    macro_rules! assert {
        ($condition:expr $(,)?) => {{
            if !$condition {
                return Err("assertion failed".into());
            }
        }};
        ($condition:expr, $($message:tt)+) => {{
            if !$condition {
                return Err(format!($($message)+).into());
            }
        }};
    }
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
        DirectoryOwner::new(
            owner_resource.clone(),
            OwnerId::parse("team-blue")?,
            OwnershipSourceRef::parse("directory:payments")?,
        ),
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
        OwnershipSourceRef::parse("shared-opt-in:approved")?,
        ScopeOutcome::Complete,
    )?;
    let allowed = [AllowedRelation::ServiceOwner];
    let ownership_policy = policy()?;
    let good = InheritedOwnershipQuery {
        resource: &service,
        account_class: AccountClass::Shared,
        allowed_relations: &allowed,
        graph_coverage: ScopeOutcome::Complete,
        max_hops: 1,
        policy: &ownership_policy,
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
    let accepted = publication.get().ok_or("accepted view missing")?.clone();
    assert_eq!(accepted.status(), InheritedOwnershipStatus::Assigned);
    let service_id = ServiceId::parse("payments")?;
    let app_id = ApplicationId::parse("app:payments")?;
    let catalog_id = ServiceCatalogId::parse("catalog:payments")?;
    let app_source = AppSourceRef::parse("catalog:payments")?;
    let declaration = CatalogEntry::new(
        catalog_id.clone(),
        service_id.clone(),
        app_id.clone(),
        None,
        app_source.clone(),
    );
    let mapping = ApprovedMapping::new(
        "mapping:payments".to_owned(),
        ApplicationTarget::new(app_id, service_id.clone(), None),
        app_source,
        true,
    )?;
    let membership = ApplicationMembershipInput::new(
        service.clone(),
        "payments-service".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![declaration.clone()],
            vec![mapping],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let app_catalog =
        ServiceCatalogRef::new(catalog_id, vec![declaration], CatalogCoverage::Complete)?;
    let application_groups =
        group_applications(&[membership], &app_catalog, &[], &[], &ownership_policy)?;
    let service_group = application_groups
        .groups()
        .first()
        .ok_or("missing service group")?;
    let inventory_source_links: [(&ResourceKey, &[u8]); 1] =
        [(&service, &b"inventory://service"[..])];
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
        source_links: &inventory_source_links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let report_view = report_builder.finish();
    let aws_service_id = inventory_core::inventory::ServiceId::parse("payments")?;
    let metadata = [ResourceMetadata::new(&service, Some(&aws_service_id), None)];
    let report_accounts = [service.account.clone()];
    let report_resources = [service.id.clone()];
    let contacts = ["team-blue"];
    let redaction = RedactionPolicy::new(&report_accounts, &report_resources, &contacts);
    let inventory_template = Template::parse(&["inventory"])?;
    let accepted_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    macro_rules! compose_main {
        ($policy:expr, $bindings:expr) => {
            compose_report_with_ownership(
                &report_view,
                &inventory_template,
                ReportFilter::default(),
                &metadata,
                $policy,
                $bindings,
            )
        };
    }
    let composed = compose_main!(&redaction, &[accepted_binding])?;
    let composed_coverage = composed
        .ownership_coverage()
        .ok_or("missing ownership coverage")?;
    let mismatched_service = inventory_core::inventory::ServiceId::parse("ecs")?;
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
            inventory_assessment::report::ownership_coverage::OwnershipCoverageError::ServiceMetadataMismatch
        ))
    ));
    let survives_without_metadata = compose_report_with_ownership(
        &report_view,
        &inventory_template,
        ReportFilter::default(),
        &[],
        &redaction,
        &[accepted_binding],
    )?;
    assert_eq!(
        survives_without_metadata.ownership_coverage(),
        Some(composed_coverage)
    );
    let none_service_metadata = [ResourceMetadata::new(&service, None, None)];
    let none_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    let none_service_presentation = compose_report_with_ownership(
        &report_view,
        &inventory_template,
        ReportFilter::default(),
        &none_service_metadata,
        &redaction,
        &[none_binding],
    )?;
    assert_eq!(
        none_service_presentation.ownership_coverage(),
        Some(composed_coverage)
    );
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
        accepted_report
            .coverage()
            .services
            .first()
            .ok_or("accepted service coverage missing")?
            .service
            .as_str(),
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
    assert!(!composed_coverage.contains("team-blue"));
    assert!(composed_coverage.contains("service\t\"payments\""));
    assert!(composed_coverage.contains("team\t\"[redacted]\""));
    let expected_coverage = rendered.replace("team-blue", "[redacted]");
    assert_eq!(composed_coverage, expected_coverage);
    let permitted_policy = RedactionPolicy::new(&[], &[], &[]);
    let permitted = compose_main!(&permitted_policy, &[accepted_binding])?;
    assert_eq!(permitted.ownership_coverage(), Some(rendered.as_str()));
    let repeated_composed = compose_main!(&redaction, &[accepted_binding])?;
    assert_eq!(
        repeated_composed.ownership_coverage(),
        Some(composed_coverage)
    );
    let duplicate_composition = compose_main!(&redaction, &[accepted_binding, accepted_binding]);
    assert!(matches!(
        duplicate_composition,
        Err(inventory_assessment::report::compose::ComposeError::OwnershipCoverage(_))
    ));
    let recovered_composition = compose_main!(&redaction, &[accepted_binding])?;
    assert_eq!(
        recovered_composition.ownership_coverage(),
        Some(composed_coverage)
    );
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
        .ok_or("failed read has an explicit outcome")?;
    assert_eq!(failed.status(), InheritedOwnershipStatus::Unknown);
    assert!(failed.owner().is_none());
    let adverse_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
    let adverse_composed = compose_main!(&redaction, &[adverse_binding])?;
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
    let recovered_composed = compose_main!(&redaction, &[recovered_binding])?;
    let recovered_report = OwnershipReport::from_assets(&[CoverageAsset {
        service: &service_id,
        deployed: true,
        eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(recovered_report.render(), rendered);
    assert_eq!(
        recovered_composed.ownership_coverage(),
        Some(expected_coverage.as_str())
    );
    publication.replace(&graph, &conflicting_query)?;
    let conflict = publication
        .get()
        .ok_or("conflict outcome is explicit")?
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
        .ok_or("failed read remains explicitly unknown")?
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
    let mixed_service = mixed
        .services
        .first()
        .ok_or("mixed service coverage missing")?;
    assert_eq!(mixed_service.service.as_str(), "payments");
    assert_eq!(mixed_service.counts.denominator, 3);
    assert_eq!(
        (
            mixed_service.counts.inferred,
            mixed_service.counts.conflicting,
            mixed_service.counts.unavailable,
            mixed_service.counts.not_assigned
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
    assert_eq!(
        mixed
            .teams
            .first()
            .ok_or("mixed team coverage missing")?
            .team
            .as_str(),
        "team-blue"
    );
    let mixed_rendered = mixed_report.render();
    assert!(mixed_rendered.contains("total\t\"all\"\tdenominator=3\tknown=0/3(0.00%)\tinferred=1/3(33.33%)\tconflicting=1/3(33.33%)\tunmapped=0/3(0.00%)\tunavailable=1/3(33.33%)\tnot_assigned=0/3(0.00%)"));
    assert!(mixed_rendered.contains("service\t\"payments\"\tdenominator=3\tknown=0/3(0.00%)\tinferred=1/3(33.33%)\tconflicting=1/3(33.33%)\tunmapped=0/3(0.00%)\tunavailable=1/3(33.33%)\tnot_assigned=0/3(0.00%)"));
    assert_eq!(
        mixed_report
            .coverage()
            .services
            .first()
            .ok_or("mixed report service missing")?
            .counts
            .denominator,
        3
    );
    assert!(
        mixed_rendered.contains(
            "team\t\"team-blue\"\tdenominator=1\tknown=0/1(0.00%)\tinferred=1/1(100.00%)"
        )
    );
    publication.replace(&graph, &unowned_query)?;
    let unowned = publication.get().ok_or("unowned view missing")?.clone();
    assert_eq!(unowned.status(), InheritedOwnershipStatus::Unowned);
    assert!(unowned.owner().is_none());
    let unowned_binding =
        OwnershipCoverageBinding::from_group(&service, service_group, true, Some(&unowned))?;
    let unowned_composed = compose_main!(&redaction, &[unowned_binding])?;
    let unowned_coverage = unowned_composed
        .ownership_coverage()
        .ok_or("unowned report missing")?;
    assert!(unowned_coverage.contains("unmapped=1/1(100.00%)"));
    assert!(!unowned_coverage.contains("team\t"));
    publication.replace(&graph, &not_assigned_query)?;
    let not_assigned = publication
        .get()
        .ok_or("shared account remains not assigned without opt-in")?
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
    let unassigned_service = with_unassigned
        .services
        .first()
        .ok_or("not-assigned service coverage missing")?;
    assert_eq!(unassigned_service.service.as_str(), "payments");
    assert_eq!(unassigned_service.counts.not_assigned, 1);
    assert_eq!(unassigned_service.counts.denominator, 4);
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
    let generated_services = [ServiceId::parse("payments")?, ServiceId::parse("search")?];
    let ownership_states = [
        Some(&accepted),
        Some(&conflict),
        Some(&unknown),
        Some(&unowned),
        Some(&not_assigned),
    ];
    let mut generated_assets = Vec::new();
    let mut expected_by_service = [[0usize; 7]; 2];
    let mut expected_by_team = [0usize; 7];
    for index in 0..48usize {
        let service_index = (index / 3) % generated_services.len();
        let state_index = (index * 7 + index / 3) % ownership_states.len();
        let deployed = index % 5 != 0;
        let eligible = index % 7 != 0;
        let ownership = ownership_states
            .get(state_index)
            .copied()
            .ok_or("bounded ownership state missing")?;
        generated_assets.push(CoverageAsset {
            service: generated_services
                .get(service_index)
                .ok_or("bounded service missing")?,
            deployed,
            eligible,
            ownership,
        });
        if deployed && eligible {
            let counts = expected_by_service
                .get_mut(service_index)
                .ok_or("bounded service oracle missing")?;
            *counts
                .get_mut(0)
                .ok_or("bounded service denominator missing")? += 1;
            let class_index = match state_index {
                0 => 2,
                1 => 3,
                2 => 5,
                3 => 4,
                4 => 6,
                _ => return Err("bounded ownership class missing".into()),
            };
            *counts
                .get_mut(class_index)
                .ok_or("bounded service class missing")? += 1;
            if state_index == 0 {
                *expected_by_team
                    .get_mut(0)
                    .ok_or("bounded team denominator missing")? += 1;
                *expected_by_team
                    .get_mut(class_index)
                    .ok_or("bounded team class missing")? += 1;
            }
        }
    }
    let generated_report = OwnershipReport::from_assets(&generated_assets);
    let generated = generated_report.coverage();
    let total = &generated.total;
    let mut expected_total = [0usize; 7];
    for row in &expected_by_service {
        for (current_total, value) in expected_total.iter_mut().zip(row) {
            *current_total += value;
        }
    }
    let [
        expected_denominator,
        expected_known,
        expected_inferred,
        expected_conflicting,
        expected_unmapped,
        expected_unavailable,
        expected_not_assigned,
    ] = &expected_total;
    assert_eq!(total.denominator, *expected_denominator);
    assert_eq!(
        (
            total.known,
            total.inferred,
            total.conflicting,
            total.unmapped,
            total.unavailable,
            total.not_assigned
        ),
        (
            *expected_known,
            *expected_inferred,
            *expected_conflicting,
            *expected_unmapped,
            *expected_unavailable,
            *expected_not_assigned
        )
    );
    assert_eq!(
        total.known
            + total.inferred
            + total.conflicting
            + total.unmapped
            + total.unavailable
            + total.not_assigned,
        total.denominator
    );
    for (class, numerator) in [
        (CoverageClass::Known, *expected_known),
        (CoverageClass::Inferred, *expected_inferred),
        (CoverageClass::Conflicting, *expected_conflicting),
        (CoverageClass::Unmapped, *expected_unmapped),
        (CoverageClass::Unavailable, *expected_unavailable),
        (CoverageClass::NotAssigned, *expected_not_assigned),
    ] {
        let rate = total.rate(class);
        if total.denominator == 0 {
            assert_eq!(rate, None);
        } else {
            let resolved_rate = rate.ok_or("generated total rate missing")?;
            assert_eq!(
                (resolved_rate.numerator, resolved_rate.denominator),
                (numerator, *expected_denominator)
            );
        }
    }
    assert_eq!(
        generated.services.len(),
        expected_by_service
            .iter()
            .filter(|row| row.first().is_some_and(|denominator| *denominator > 0))
            .count()
    );
    assert_eq!(
        generated.total.unavailable, *expected_unavailable,
        "failed tag evidence and absent view stay unavailable"
    );
    let [
        expected_team_denominator,
        expected_team_known,
        expected_team_inferred,
        expected_team_conflicting,
        expected_team_unmapped,
        expected_team_unavailable,
        expected_team_not_assigned,
    ] = &expected_by_team;
    assert_eq!(
        generated.teams.len(),
        if *expected_team_denominator > 0 { 1 } else { 0 }
    );
    if *expected_team_denominator > 0 {
        let team = generated
            .teams
            .first()
            .ok_or("generated team aggregate missing")?;
        assert_eq!(team.team.as_str(), "team-blue");
        assert_eq!(team.counts.denominator, *expected_team_denominator);
        assert_eq!(
            (
                team.counts.known,
                team.counts.inferred,
                team.counts.conflicting,
                team.counts.unmapped,
                team.counts.unavailable,
                team.counts.not_assigned
            ),
            (
                *expected_team_known,
                *expected_team_inferred,
                *expected_team_conflicting,
                *expected_team_unmapped,
                *expected_team_unavailable,
                *expected_team_not_assigned
            )
        );
        for (class, numerator) in [
            (CoverageClass::Known, *expected_team_known),
            (CoverageClass::Inferred, *expected_team_inferred),
            (CoverageClass::Conflicting, *expected_team_conflicting),
            (CoverageClass::Unmapped, *expected_team_unmapped),
            (CoverageClass::Unavailable, *expected_team_unavailable),
            (CoverageClass::NotAssigned, *expected_team_not_assigned),
        ] {
            let rate = team
                .counts
                .rate(class)
                .ok_or("generated team rate missing")?;
            assert_eq!(
                (rate.numerator, rate.denominator),
                (numerator, *expected_team_denominator)
            );
        }
    }
    for (index, current_service) in generated_services.iter().enumerate() {
        let expected = expected_by_service
            .get(index)
            .ok_or("bounded service oracle missing")?;
        let [
            expected_service_denominator,
            expected_service_known,
            expected_service_inferred,
            expected_service_conflicting,
            expected_service_unmapped,
            expected_service_unavailable,
            expected_service_not_assigned,
        ] = expected;
        let actual = generated
            .services
            .iter()
            .find(|row| &row.service == current_service);
        if *expected_service_denominator == 0 {
            assert!(actual.is_none());
            continue;
        }
        let resolved_actual = actual.ok_or("generated service aggregate missing")?;
        assert_eq!(
            resolved_actual.counts.denominator,
            *expected_service_denominator
        );
        assert_eq!(
            (
                resolved_actual.counts.known,
                resolved_actual.counts.inferred,
                resolved_actual.counts.conflicting,
                resolved_actual.counts.unmapped,
                resolved_actual.counts.unavailable,
                resolved_actual.counts.not_assigned
            ),
            (
                *expected_service_known,
                *expected_service_inferred,
                *expected_service_conflicting,
                *expected_service_unmapped,
                *expected_service_unavailable,
                *expected_service_not_assigned
            )
        );
        for (class, numerator) in [
            (CoverageClass::Known, *expected_service_known),
            (CoverageClass::Inferred, *expected_service_inferred),
            (CoverageClass::Conflicting, *expected_service_conflicting),
            (CoverageClass::Unmapped, *expected_service_unmapped),
            (CoverageClass::Unavailable, *expected_service_unavailable),
            (CoverageClass::NotAssigned, *expected_service_not_assigned),
        ] {
            let rate = resolved_actual
                .counts
                .rate(class)
                .ok_or("generated nonempty rate missing")?;
            assert_eq!(
                (rate.numerator, rate.denominator),
                (numerator, *expected_service_denominator)
            );
        }
    }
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
    for class in [
        CoverageClass::Known,
        CoverageClass::Inferred,
        CoverageClass::Conflicting,
        CoverageClass::Unmapped,
        CoverageClass::Unavailable,
        CoverageClass::NotAssigned,
    ] {
        assert_eq!(empty.total.rate(class), None);
    }
    let mismatched =
        OwnershipCoverageBinding::from_group(&owner_resource, service_group, true, Some(&unowned));
    assert!(matches!(
        mismatched,
        Err(inventory_assessment::report::ownership_coverage::OwnershipCoverageError::ResourceOutsideServiceGroup)
    ));
    assert_eq!(
        composed.ownership_coverage(),
        Some(expected_coverage.as_str())
    );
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

    let sensitive = "team-\"private\"\\path";
    let quoted = "team-\"private\"";
    let payment_resources = [ResourceId::parse("payments")?];
    let no_resources: [ResourceId; 0] = [];
    for (contact, owner, resources, expect_error) in [
        ("redacted", "team-redacted", &no_resources[..], true),
        ("[", "[", &no_resources[..], true),
        (sensitive, sensitive, &payment_resources[..], false),
        ("\\", quoted, &no_resources[..], true),
    ] {
        let collision_facts = [ServiceOwnerDirectoryFact::new(
            service.clone(),
            DirectoryScope::for_service(&service),
            DirectoryOwner::new(
                owner_resource.clone(),
                OwnerId::parse(owner)?,
                OwnershipSourceRef::parse("directory:collision")?,
            ),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        )?];
        let collision_query = InheritedOwnershipQuery {
            account_class: AccountClass::Dedicated,
            directory_facts: &collision_facts,
            shared_opt_in: None,
            ..good
        };
        publication.replace(&graph, &collision_query)?;
        let collision_binding =
            OwnershipCoverageBinding::from_group(&service, service_group, true, publication.get())?;
        let collision_contacts = [contact];
        let collision_policy = RedactionPolicy::new(&[], resources, &collision_contacts);
        let permissive_collision = compose_main!(&permitted_policy, &[collision_binding])?;
        let permissive_coverage = permissive_collision
            .ownership_coverage()
            .ok_or("missing permissive collision coverage")?;
        assert!(permissive_coverage.contains("service\t\"payments\""));
        assert!(permissive_coverage.contains(&format!("team\t{owner:?}")));
        let collision = compose_main!(&collision_policy, &[collision_binding]);
        if expect_error {
            assert!(matches!(
                &collision,
                Err(
                    inventory_assessment::report::compose::ComposeError::Redaction(
                        inventory_assessment::report::redaction::RedactionError::ReportEncoding
                    )
                )
            ));
        } else {
            let redacted = collision?;
            let coverage = redacted.ownership_coverage().ok_or("missing coverage")?;
            assert!(!coverage.contains("private"));
            assert!(coverage.contains("service\t\"[redacted]\""));
            assert!(coverage.contains("team\t\"[redacted]\""));
        }
        let recovered = compose_main!(&permitted_policy, &[collision_binding])?;
        let recovered_coverage = recovered.ownership_coverage().ok_or("missing coverage")?;
        assert!(recovered_coverage.contains("service\t\"payments\""));
        assert!(recovered_coverage.contains(&format!("team\t{owner:?}")));
    }
    Ok(())
}

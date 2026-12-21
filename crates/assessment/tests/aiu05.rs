use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::inherited_ownership::{
    InheritedOwnershipPublication, InheritedOwnershipQuery, InheritedOwnershipStatus,
};
use inventory_assessment::ownership::app::ServiceId;
use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::ownership::u02::{
    DirectOwnerQuery, OwnerId, SourceRef, TagKey, TagObservationRef,
};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, DirectoryScope, InheritanceEdge, InheritanceRelation,
    InheritanceConflictReason, ServiceOwnerDirectoryFact, SharedAccountOptIn,
};
use inventory_assessment::ownership::u05::{
    CoverageAsset, CoverageClass, CoverageReport,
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

fn rendered_publication(
    publication: &InheritedOwnershipPublication,
    service: &ServiceId,
) -> String {
    CoverageReport::compute(&[CoverageAsset {
        service,
        deployed: true,
        eligible: true,
        ownership: publication.get(),
    }])
    .render()
}

fn policy() -> Result<OwnershipPolicy, Box<dyn Error>> {
    let names = ["ExplicitOverride", "Directory", "Iac", "Tags", "Stack", "Application", "DedicatedAccount", "OptInNaming"];
    let entries = names.iter().enumerate().map(|(priority, strategy)| ConfiguredStrategy {
        strategy: (*strategy).to_owned(),
        priority: u8::try_from(priority).expect("bounded fixture rank"),
    }).collect::<Vec<_>>();
    Ok(OwnershipPolicy::parse(&entries, "owner")?)
}

#[test]
fn shared_service_coverage_is_stable_and_failed_tag_evidence_is_unavailable() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "payments-svc")?;
    let owner_resource = resource("aws::team::owner", "payments-owner")?;
    let nodes = [service.clone(), owner_resource.clone()];
    let graph_input = SnapshotEvidence { coverage: SnapshotCoverage::Complete, nodes: &nodes, edges: &[], evidence: &[] };
    let graph = CanonicalGraph::from_snapshot(&graph_input)?;
    let edges = [InheritanceEdge::new(
        service.clone(), owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule, ScopeOutcome::Complete,
    )];
    let facts = [ServiceOwnerDirectoryFact::new(
        service.clone(), DirectoryScope::for_service(&service), owner_resource.clone(),
        OwnerId::parse("team-blue")?, SourceRef::parse("directory:payments")?,
        EdgeSource::ReviewedRule, ScopeOutcome::Complete,
    )?];
    let complete_observation = TagObservation::dedicated(service.clone(), TagCoverage::Complete, Vec::<Tag>::new())?;
    let failed_observation = TagObservation::dedicated(service.clone(), TagCoverage::Failed, Vec::<Tag>::new())?;
    let conflicting_observation = TagObservation::dedicated(
        service.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-blue")?, Tag::new("team", "team-green")?],
    )?;
    let keys = [TagKey::parse("owner")?];
    let complete_direct = [DirectOwnerQuery {
        resource: &service, configured_owner_tag_keys: Vec::from(keys.clone()).into_boxed_slice(),
        explicit_override: None, tag_observation: Some(TagObservationRef::from(&complete_observation)),
    }];
    let failed_direct = [DirectOwnerQuery {
        resource: &service, configured_owner_tag_keys: Vec::from(keys).into_boxed_slice(),
        explicit_override: None, tag_observation: Some(TagObservationRef::from(&failed_observation)),
    }];
    let conflicting_keys = [TagKey::parse("owner")?, TagKey::parse("team")?];
    let conflicting_direct = [DirectOwnerQuery {
        resource: &service, configured_owner_tag_keys: Vec::from(conflicting_keys).into_boxed_slice(),
        explicit_override: None, tag_observation: Some(TagObservationRef::from(&conflicting_observation)),
    }];
    let opt_in = SharedAccountOptIn::new(
        service.clone(), DirectoryScope::for_service(&service), OwnerId::parse("team-blue")?,
        SourceRef::parse("shared-opt-in:approved")?, ScopeOutcome::Complete,
    )?;
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let good = InheritedOwnershipQuery {
        resource: &service, account_class: AccountClass::Shared, allowed_relations: &allowed,
        graph_coverage: ScopeOutcome::Complete, max_hops: 1, policy: &policy,
        edges: &edges, direct_owner_queries: &complete_direct, directory_facts: &facts,
        shared_opt_in: Some(&opt_in),
    };
    let adverse = InheritedOwnershipQuery { direct_owner_queries: &failed_direct, ..good };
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
    let mut publication = InheritedOwnershipPublication::default();
    publication.replace(&graph, &good)?;
    let accepted = publication.get().expect("accepted view").clone();
    assert_eq!(accepted.status(), InheritedOwnershipStatus::Assigned);
    let service_id = ServiceId::parse("payments")?;
    let rendered = rendered_publication(&publication, &service_id);
    assert!(rendered.contains("inferred=1/1(100.00%)"));
    publication.replace(&graph, &good)?;
    assert_eq!(rendered_publication(&publication, &service_id), rendered);

    let accepted_report = CoverageReport::compute(&[CoverageAsset {
        service: &service_id, deployed: true, eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(accepted_report.total.inferred, 1);
    assert_eq!(accepted_report.services.len(), 1);
    assert_eq!(accepted_report.teams.iter().map(|team| team.team.as_str()).collect::<Vec<_>>(), ["team-blue"]);
    assert_eq!(accepted_report.services[0].service.as_str(), "payments");
    assert_eq!(accepted_report.total.denominator, accepted_report.total.known + accepted_report.total.inferred + accepted_report.total.conflicting + accepted_report.total.unmapped + accepted_report.total.unavailable + accepted_report.total.not_assigned);
    let rendered = accepted_report.render();
    assert!(rendered.contains("service\t\"payments\"\tdenominator=1\tknown=0/1(0.00%)\tinferred=1/1(100.00%)"));
    publication.replace(&graph, &good)?;
    let repeated = CoverageReport::compute(&[CoverageAsset {
        service: &service_id, deployed: true, eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(repeated.render(), rendered);

    publication.replace(&graph, &adverse)?;
    let failed = publication.get().expect("failed read has an explicit outcome");
    assert_eq!(failed.status(), InheritedOwnershipStatus::Unknown);
    assert!(failed.owner().is_none());
    let adverse_report = CoverageReport::compute(&[CoverageAsset {
        service: &service_id, deployed: true, eligible: true,
        ownership: publication.get(),
    }]);
    assert_eq!(adverse_report.total.unavailable, 1);
    assert_eq!(adverse_report.total.unmapped, 0);
    assert_eq!(adverse_report.total.denominator, adverse_report.total.known + adverse_report.total.inferred + adverse_report.total.conflicting + adverse_report.total.unmapped + adverse_report.total.unavailable + adverse_report.total.not_assigned);
    assert!(adverse_report.render().contains("unavailable=1/1(100.00%)"));

    publication.replace(&graph, &conflicting_query)?;
    let conflict = publication.get().expect("conflict outcome is explicit").clone();
    assert_eq!(conflict.status(), InheritedOwnershipStatus::Conflicting);
    assert!(conflict.owner().is_none());
    let conflict_report = CoverageReport::compute(&[CoverageAsset {
        service: &service_id, deployed: true, eligible: true, ownership: Some(&conflict),
    }]);
    assert_eq!(conflict_report.total.denominator, 1);
    assert_eq!(conflict_report.total.conflicting, 1);
    assert_eq!(conflict_report.total.known + conflict_report.total.inferred + conflict_report.total.conflicting + conflict_report.total.unmapped + conflict_report.total.unavailable + conflict_report.total.not_assigned, 1);
    assert!(conflict_report.teams.is_empty());
    publication.replace(&graph, &unavailable_query)?;
    let unknown = publication.get().expect("failed read remains explicitly unknown").clone();
    assert_eq!(unknown.status(), InheritedOwnershipStatus::Unknown);
    let mixed = CoverageReport::compute(&[
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&accepted) },
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&conflict) },
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&unknown) },
    ]);
    assert_eq!(mixed.total.denominator, 3);
    assert_eq!((mixed.total.inferred, mixed.total.conflicting, mixed.total.unavailable), (1, 1, 1));
    assert_eq!(mixed.total.known + mixed.total.inferred + mixed.total.conflicting + mixed.total.unmapped + mixed.total.unavailable + mixed.total.not_assigned, mixed.total.denominator);
    assert_eq!(mixed.teams.len(), 1);
    assert_eq!(mixed.teams[0].team.as_str(), "team-blue");
    publication.replace(&graph, &not_assigned_query)?;
    let not_assigned = publication.get().expect("shared account remains not assigned without opt-in").clone();
    assert_eq!(not_assigned.status(), InheritedOwnershipStatus::NotAssigned);
    assert!(not_assigned.owner().is_none());
    let with_unassigned = CoverageReport::compute(&[
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&accepted) },
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&conflict) },
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&unknown) },
        CoverageAsset { service: &service_id, deployed: true, eligible: true, ownership: Some(&not_assigned) },
    ]);
    assert_eq!(with_unassigned.total.denominator, 4);
    assert_eq!(with_unassigned.total.not_assigned, 1);
    assert_eq!((with_unassigned.total.inferred, with_unassigned.total.conflicting, with_unassigned.total.unavailable), (1, 1, 1));
    assert_eq!(with_unassigned.total.known + with_unassigned.total.inferred + with_unassigned.total.conflicting + with_unassigned.total.unmapped + with_unassigned.total.unavailable + with_unassigned.total.not_assigned, with_unassigned.total.denominator);
    let empty = CoverageReport::compute(&[]);
    assert!(empty.render().contains("denominator=0\tknown=N/A"));
    assert_eq!(empty.total.rate(CoverageClass::Known), None);
    Ok(())
}

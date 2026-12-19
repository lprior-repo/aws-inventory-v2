use inventory_assessment::ownership::app::{
    ApplicationGroupingOutcome, ApplicationMembershipInput, CatalogCoverage, CatalogEntry,
    EvidenceCoverage as AppEvidenceCoverage, ServiceCatalogId, ServiceCatalogRef, ServiceId,
};
use inventory_assessment::ownership::u01::{
    ConfiguredStrategy, OwnershipPolicy, OwnershipStrategy,
};
use inventory_assessment::ownership::u02::{
    DirectOwnerQuery, OwnerId, SourceRef, TagKey, TagObservationRef,
};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, CandidateOrigin, DirectoryScope, InheritanceConflictReason,
    InheritanceEdge, InheritanceError, InheritanceOutcome, InheritanceQuery, InheritanceRelation,
    InheritanceUnknownReason, MAX_RELATION_HOPS, ServiceOwnerDirectoryFact, SharedAccountOptIn,
    resolve_inherited_owner,
};
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome, Tag,
    TagCoverage, TagObservation,
};
use proptest::prelude::*;
use std::error::Error;

fn prop_error(error: impl std::fmt::Display) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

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
        .map(|(rank, strategy)| {
            Ok::<_, Box<dyn Error>>(ConfiguredStrategy {
                strategy: (*strategy).to_owned(),
                priority: u8::try_from(rank)?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(OwnershipPolicy::parse(&entries, "owner")?)
}

fn observations(
    resources: &[ResourceKey],
    coverage: &[TagCoverage],
) -> Result<Vec<TagObservation>, Box<dyn Error>> {
    if resources.len() != coverage.len() {
        return Err(std::io::Error::other("resource and coverage counts differ").into());
    }
    resources
        .iter()
        .zip(coverage)
        .map(|(resource, coverage)| {
            Ok(TagObservation::dedicated(
                resource.clone(),
                *coverage,
                Vec::<Tag>::new(),
            )?)
        })
        .collect()
}

fn direct_queries<'a>(
    resources: &'a [ResourceKey],
    observed: &'a [TagObservation],
) -> Vec<DirectOwnerQuery<'a>> {
    resources
        .iter()
        .zip(observed)
        .map(|(resource, observation)| DirectOwnerQuery {
            resource,
            configured_owner_tag_keys: Box::new([]),
            explicit_override: None,
            tag_observation: Some(TagObservationRef::from(observation)),
        })
        .collect()
}

fn service_catalog(
    catalog_id: &str,
    service_id: &str,
    application_id: &str,
) -> Result<ServiceCatalogRef, Box<dyn Error>> {
    let catalog_id = ServiceCatalogId::parse(catalog_id)?;
    let service_id = ServiceId::parse(service_id)?;
    let application_id =
        inventory_assessment::ownership::app::ApplicationId::parse(application_id)?;
    let source = inventory_assessment::ownership::app::SourceRef::parse("catalog:reviewed")?;
    let entry = CatalogEntry::new(catalog_id.clone(), service_id, application_id, None, source);
    Ok(ServiceCatalogRef::new(
        catalog_id,
        vec![entry],
        CatalogCoverage::Complete,
    )?)
}

fn membership_input(
    resource: ResourceKey,
    service_name: &str,
    entry: CatalogEntry,
) -> Result<ApplicationMembershipInput, Box<dyn Error>> {
    Ok(ApplicationMembershipInput::new(
        resource,
        service_name.to_owned(),
        vec![entry],
        Vec::new(),
        Vec::new(),
        AppEvidenceCoverage::Complete,
        AppEvidenceCoverage::Complete,
    )?)
}

fn query<'a>(
    root: &'a ResourceKey,
    allowed: &'a [AllowedRelation],
    edges: &'a [InheritanceEdge],
    direct: &'a [DirectOwnerQuery<'a>],
    facts: &'a [ServiceOwnerDirectoryFact],
    class: AccountClass,
    graph_coverage: ScopeOutcome,
    max_hops: u8,
    opt_in: Option<&'a SharedAccountOptIn>,
    groups: Option<&'a ApplicationGroupingOutcome>,
    policy: &'a OwnershipPolicy,
) -> InheritanceQuery<'a> {
    InheritanceQuery {
        resource: root,
        account_class: class,
        allowed_relations: allowed,
        graph_coverage,
        max_hops,
        policy,
        edges,
        direct_owner_queries: direct,
        directory_facts: facts,
        shared_opt_in: opt_in,
        application_groups: groups,
    }
}

#[test]
fn inherited_owner_precedence_is_order_independent_and_keeps_losing_evidence()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "precedence-svc")?;
    let parent = resource("aws::ecs::service", "precedence-parent")?;
    let owner_resource = resource("aws::team::owner", "directory-owner")?;
    let direct_keys = [service.clone(), parent.clone()];
    let observed = observations(&direct_keys, &[TagCoverage::Complete; 2])?;
    let parent_tags = TagObservation::dedicated(
        parent.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-green")?],
    )?;
    let direct = [
        DirectOwnerQuery {
            resource: &service,
            configured_owner_tag_keys: Box::new([]),
            explicit_override: None,
            tag_observation: observed.first().map(TagObservationRef::from),
        },
        DirectOwnerQuery {
            resource: &parent,
            configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
            explicit_override: None,
            tag_observation: Some(TagObservationRef::from(&parent_tags)),
        },
    ];
    let catalog = service_catalog("catalog:payments", "svc:payments", "app:payments")?;
    let entry = catalog.entries().first().cloned().ok_or_else(|| {
        std::io::Error::other("service catalog fixture must contain one declared entry")
    })?;
    let first = membership_input(service.clone(), "payments-api", entry.clone())?;
    let second = membership_input(parent.clone(), "payments-api", entry)?;
    let grouping_policy = policy()?;
    let groups = inventory_assessment::ownership::app::group_applications(
        &[first, second],
        &catalog,
        &[],
        &[],
        &grouping_policy,
    )?;
    let edges = [
        InheritanceEdge::new(
            service.clone(),
            parent.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ApplicationParent),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            parent.clone(),
            owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        ),
    ];
    let directory = ServiceOwnerDirectoryFact::new(
        parent.clone(),
        DirectoryScope::for_service(&parent),
        owner_resource,
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:precedence")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [directory];
    let allowed = [
        AllowedRelation::ApplicationParent,
        AllowedRelation::ServiceOwner,
    ];
    let reversed_edges = [edges[1].clone(), edges[0].clone()];
    for ordered_edges in [&edges[..], &reversed_edges[..]] {
        let ordered_policy = policy()?;
        let outcome = resolve_inherited_owner(&query(
            &service,
            &allowed,
            ordered_edges,
            &direct,
            &facts,
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            2,
            None,
            Some(&groups),
            &ordered_policy,
        ))?;
        let service_owner = match outcome {
            InheritanceOutcome::InheritedServiceOwner {
                owner,
                source_ref,
                hops,
                lower_candidates,
                ..
            } => {
                assert_eq!(owner.as_str(), "team-blue");
                assert_eq!(source_ref.as_str(), "directory:precedence");
                assert_eq!(hops.len(), 2);
                assert_eq!(lower_candidates.len(), 1);
                assert_eq!(
                    lower_candidates
                        .first()
                        .map(|candidate| candidate.owner().as_str()),
                    Some("team-green")
                );
                true
            }
            _ => false,
        };
        assert!(
            service_owner,
            "complete catalog-backed parent reaches directory owner"
        );
    }
    Ok(())
}

#[test]
fn direct_owner_returns_owner_outcome() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "direct-owner")?;
    let observation = TagObservation::dedicated(
        service.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-green")?],
    )?;
    let direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&observation)),
    }];
    let edges: [InheritanceEdge; 0] = [];
    let facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        0,
        None,
        None,
        &policy,
    ))?;
    assert!(matches!(outcome, InheritanceOutcome::Owner { selected, .. }
        if selected.origin() == CandidateOrigin::Direct && selected.owner().as_str() == "team-green"));
    Ok(())
}

#[test]
fn shared_opt_in_is_canonicalized_with_walk_results() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "canonical-opt-in")?;
    let observation = TagObservation::dedicated(
        service.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-green")?],
    )?;
    let direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&observation)),
    }];
    let edges: [InheritanceEdge; 0] = [];
    let facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [];
    let policy = policy()?;
    let opt_in = SharedAccountOptIn::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("shared-opt-in:canonical")?,
        ScopeOutcome::Complete,
    )?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Shared,
        ScopeOutcome::Partial,
        0,
        Some(&opt_in),
        None,
        &policy,
    ))?;
    assert!(
        matches!(&outcome, InheritanceOutcome::Unknown { known_candidates, .. }
        if known_candidates.len() == 2
            && known_candidates.first().is_some_and(|candidate| candidate.origin() == CandidateOrigin::Direct)
            && known_candidates.get(1).is_some_and(|candidate| candidate.origin() == CandidateOrigin::SharedAccountOptIn))
    );

    let partial_opt_in = SharedAccountOptIn::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("shared-opt-in:partial")?,
        ScopeOutcome::Partial,
    )?;
    let deduplicated = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Shared,
        ScopeOutcome::Partial,
        0,
        Some(&partial_opt_in),
        None,
        &policy,
    ))?;
    assert!(
        matches!(deduplicated, InheritanceOutcome::Unknown { evidence, .. } if evidence.len() == 1)
    );
    Ok(())
}

#[test]
fn incomplete_directory_fact_preserves_its_coverage() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "partial-directory")?;
    let owner = resource("aws::team::owner", "partial-directory-owner")?;
    let observed = observations(std::slice::from_ref(&service), &[TagCoverage::Complete])?;
    let direct = direct_queries(std::slice::from_ref(&service), &observed);
    let edges = [InheritanceEdge::new(
        service.clone(),
        owner.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )];
    let facts = [ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        owner,
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:partial")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Partial,
    )?];
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(outcome, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::IncompleteRelationEvidence,
                coverage: ScopeOutcome::Partial,
                ..
            })))
    );
    Ok(())
}

#[test]
fn edge_cap_allows_eighth_hop_chain() -> Result<(), Box<dyn Error>> {
    let resources = (0..=8)
        .map(|index| {
            if index == 0 {
                resource("aws::ecs::service", "a-edge-cap-root")
            } else if index == 8 {
                resource("aws::team::owner", "z-edge-cap-owner")
            } else {
                resource("aws::ecs::service", &format!("z-edge-cap-{index}"))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut direct_resources = Vec::new();
    direct_resources.try_reserve(inventory_assessment::ownership::u03::MAX_INHERITANCE_EDGES)?;
    for index in 0..(inventory_assessment::ownership::u03::MAX_INHERITANCE_EDGES - resources.len())
    {
        direct_resources.push(resource(
            "aws::ecs::service",
            &format!("a-edge-cap-unused-{index:04}"),
        )?);
    }
    direct_resources.extend(resources.iter().cloned());
    let mut observed = observations(
        &direct_resources,
        &vec![TagCoverage::Complete; direct_resources.len()],
    )?;
    let owner_index = direct_resources
        .len()
        .checked_sub(1)
        .ok_or("missing owner observation")?;
    let owner_resource = direct_resources
        .get(owner_index)
        .ok_or("missing owner resource")?;
    let owner_observation = TagObservation::dedicated(
        owner_resource.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-blue")?],
    )?;
    if let Some(last) = observed.get_mut(owner_index) {
        *last = owner_observation;
    }
    let mut direct = direct_queries(&direct_resources, &observed);
    if let Some(owner_query) = direct.last_mut() {
        owner_query.configured_owner_tag_keys = vec![TagKey::parse("owner")?].into_boxed_slice();
    }
    let mut edges = Vec::new();
    edges.try_reserve(inventory_assessment::ownership::u03::MAX_INHERITANCE_EDGES)?;
    for index in 0..8 {
        let from = resources.get(index).ok_or("missing chain source")?;
        let to = resources.get(index + 1).ok_or("missing chain target")?;
        edges.push(InheritanceEdge::new(
            from.clone(),
            to.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ));
    }
    let filler = resource("aws::ecs::service", "b-edge-cap-filler")?;
    while edges.len() < inventory_assessment::ownership::u03::MAX_INHERITANCE_EDGES {
        let sequence = edges.len();
        let target = resource(
            "aws::team::owner",
            &format!("b-edge-cap-edge-{sequence:04}"),
        )?;
        edges.push(InheritanceEdge::new(
            filler.clone(),
            target,
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ));
    }
    let allowed = [AllowedRelation::StackParent];
    let facts: [ServiceOwnerDirectoryFact; 0] = [];
    let policy = policy()?;
    let root = resources.first().ok_or("missing chain root")?;
    let outcome = resolve_inherited_owner(&query(
        root,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        8,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(outcome, InheritanceOutcome::Inherited { selected, .. }
        if selected.origin() == CandidateOrigin::InheritedDirect
            && selected.owner().as_str() == "team-blue" && selected.hops().len() == 8)
    );
    Ok(())
}

#[test]
fn service_owner_directory_evidence_is_inherited_through_the_public_resolver()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "svc-1")?;
    let owner_resource = resource("aws::team::owner", "team-blue")?;
    let edge = InheritanceEdge::new(
        service.clone(),
        owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    );
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        owner_resource.clone(),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:service-owner")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let keys = [service.clone(), owner_resource.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete, TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let allowed = [AllowedRelation::ServiceOwner];
    let edges = [edge];
    let facts = [fact];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    match outcome {
        InheritanceOutcome::InheritedServiceOwner {
            owner,
            source_strategy,
            priority,
            hops,
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
            ..
        } => {
            assert_eq!(owner.as_str(), "team-blue");
            assert_eq!(source_strategy, OwnershipStrategy::Directory);
            assert_eq!(
                priority, 1,
                "directory strategy keeps its nonzero configured precedence"
            );
            assert_eq!(hops.len(), 1);
            assert_eq!(hops.first().map(|hop| &hop.to), Some(&owner_resource));
            assert!(corroborating_candidates.is_empty());
            assert!(lower_candidates.is_empty());
            assert!(unsupported_relations.is_empty());
        }
        _ => {
            return Err(
                std::io::Error::other("complete service-owner evidence must resolve").into(),
            );
        }
    }
    Ok(())
}

#[test]
fn shared_account_is_not_assigned_by_default_and_recovery_is_fresh() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "shared-svc")?;
    let owner_resource = resource("aws::team::owner", "shared-owner")?;
    let keys = [service.clone()];
    let complete_observed = observations(&keys, &[TagCoverage::Complete])?;
    let failed_observed = observations(&keys, &[TagCoverage::Failed])?;
    let complete_direct = direct_queries(&keys, &complete_observed);
    let failed_direct = direct_queries(&keys, &failed_observed);
    let allowed = [AllowedRelation::ServiceOwner];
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
        owner_resource,
        OwnerId::parse("team-green")?,
        SourceRef::parse("directory:shared-owner")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let policy = policy()?;
    let adverse = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &failed_direct,
        &facts,
        AccountClass::Shared,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(matches!(adverse, InheritanceOutcome::Unknown {
        evidence, known_candidates, ..
    } if evidence.iter().any(|item| matches!(item.kind,
        inventory_assessment::ownership::u03::UnknownEvidenceKind::Direct {
            coverage: TagCoverage::Failed, ..
        })) && known_candidates.iter().any(|candidate|
            candidate.owner().as_str() == "team-green"
                && candidate.origin() == CandidateOrigin::ServiceOwnerDirectory)));
    let recovered = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &complete_direct,
        &facts,
        AccountClass::Shared,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(matches!(recovered, InheritanceOutcome::NotAssigned {
        reason: AccountClass::Shared,
        suppressed_candidates,
    } if suppressed_candidates.iter().any(|candidate|
        candidate.origin() == CandidateOrigin::ServiceOwnerDirectory
            && candidate.owner().as_str() == "team-green")));
    let opt_in = SharedAccountOptIn::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("shared-opt-in:approved")?,
        ScopeOutcome::Complete,
    )?;
    let opted_in = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &complete_direct,
        &facts,
        AccountClass::Shared,
        ScopeOutcome::Complete,
        1,
        Some(&opt_in),
        None,
        &policy,
    ))?;
    assert!(
        matches!(&opted_in, InheritanceOutcome::Inherited { selected, lower_candidates, .. }
        if selected.origin() == CandidateOrigin::SharedAccountOptIn
            && selected.owner().as_str() == "team-blue"
            && lower_candidates.iter().any(|candidate|
                candidate.origin() == CandidateOrigin::ServiceOwnerDirectory
                    && candidate.owner().as_str() == "team-green")),
        "the shared opt-in winner must retain suppressed directory provenance: {opted_in:?}"
    );
    Ok(())
}

#[test]
fn cycle_is_a_conflict_even_at_the_hop_boundary() -> Result<(), Box<dyn Error>> {
    let first = resource("aws::ecs::service", "cycle-a")?;
    let second = resource("aws::ecs::service", "cycle-b")?;
    let direct_keys = [first.clone(), second.clone()];
    let observed = observations(
        &direct_keys,
        &[TagCoverage::Complete, TagCoverage::Complete],
    )?;
    let direct = direct_queries(&direct_keys, &observed);
    let allowed = [AllowedRelation::StackParent];
    let edges = [
        InheritanceEdge::new(
            first.clone(),
            second.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            second.clone(),
            first.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
    ];
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &first,
        &allowed,
        &edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    let expected_cycle = [first.clone(), second.clone(), first.clone()];
    let cycle_matches = match &outcome {
        InheritanceOutcome::Conflicting {
            cycle: Some(cycle), ..
        } => cycle.as_ref() == expected_cycle,
        _ => false,
    };
    assert!(cycle_matches);
    let extended_query = query(
        &first,
        &allowed,
        &edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        2,
        None,
        None,
        &policy,
    );
    let repeated_cycle = resolve_inherited_owner(&extended_query)?;
    assert!(matches!(
        repeated_cycle,
        InheritanceOutcome::Conflicting {
            reason: InheritanceConflictReason::CycleDetected,
            cycle: Some(_),
            ..
        }
    ));
    Ok(())
}

#[test]
fn another_account_direct_tags_are_not_used_as_the_requested_service_observation()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "scoped-service")?;
    let foreign = ResourceKey {
        account: AccountId::parse("444455556666")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ecs::service")?,
        id: ResourceId::parse("foreign-service")?,
    };
    let foreign_observation = TagObservation::dedicated(
        foreign.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-green")?],
    )?;
    let direct = [DirectOwnerQuery {
        resource: &foreign,
        configured_owner_tag_keys: Box::new([]),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&foreign_observation)),
    }];
    let no_edges: [InheritanceEdge; 0] = [];
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [];
    let policy = policy()?;
    let result = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &no_edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(result, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Direct {
                reason: inventory_assessment::ownership::u02::UnknownReason::MissingResourceObservation,
                ..
            })))
    );
    Ok(())
}

#[test]
fn unsupported_or_unproven_relations_remain_unknown_and_never_traverse()
-> Result<(), Box<dyn Error>> {
    let root = resource("aws::ecs::service", "root")?;
    let target = resource("aws::ecs::service", "target")?;
    let keys = [root.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let unsupported = Relation::parse("vendor:unregistered")?;
    let edges = [InheritanceEdge::new(
        root.clone(),
        target,
        InheritanceRelation::Unsupported(unsupported.clone()),
        EdgeSource::Model,
        ScopeOutcome::Complete,
    )];
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [AllowedRelation::StackParent];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &root,
        &allowed,
        &edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(matches!(outcome, InheritanceOutcome::Unknown {
        evidence, unsupported_relations, ..
    } if evidence.iter().any(|item| matches!(item.kind,
        inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
            reason: InheritanceUnknownReason::UnsupportedRelation, ..
        })) && unsupported_relations.as_ref() == [unsupported]));
    Ok(())
}

#[test]
fn partial_service_owner_edge_is_unknown_and_a_fresh_complete_query_recovers()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "recover-svc")?;
    let owner_resource = resource("aws::team::owner", "recover-owner")?;
    let keys = [service.clone(), owner_resource.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete, TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let allowed = [AllowedRelation::ServiceOwner];
    let partial_edge = InheritanceEdge::new(
        service.clone(),
        owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Partial,
    );
    let complete_edge = InheritanceEdge::new(
        service.clone(),
        owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    );
    let edges = [partial_edge];
    let complete_edges = [complete_edge];
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        owner_resource,
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:recovery")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [fact];
    let policy = policy()?;
    let adverse = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(adverse, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::IncompleteRelationEvidence, ..
            })))
    );
    let recovered = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &complete_edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(recovered, InheritanceOutcome::InheritedServiceOwner { owner, .. }
        if owner.as_str() == "team-blue")
    );
    Ok(())
}

#[test]
fn hop_limit_and_unproven_application_membership_are_unknown() -> Result<(), Box<dyn Error>> {
    let root = resource("aws::ecs::service", "bounded-root")?;
    let parent = resource("aws::ecs::service", "bounded-parent")?;
    let leaf = resource("aws::ecs::service", "bounded-leaf")?;
    let keys = [root.clone(), parent.clone(), leaf.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete; 3])?;
    let direct = direct_queries(&keys, &observed);
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let policy = policy()?;
    let allowed_stack = [AllowedRelation::StackParent];
    let stack_edges = [
        InheritanceEdge::new(
            root.clone(),
            parent.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            parent,
            leaf,
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
    ];
    let hop_limited = resolve_inherited_owner(&query(
        &root,
        &allowed_stack,
        &stack_edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(hop_limited, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::HopLimitReached, ..
            })))
    );
    let allowed_app = [AllowedRelation::ApplicationParent];
    let app_edges = [InheritanceEdge::new(
        root.clone(),
        keys[1].clone(),
        InheritanceRelation::Allowed(AllowedRelation::ApplicationParent),
        EdgeSource::Model,
        ScopeOutcome::Complete,
    )];
    let unresolved_app = resolve_inherited_owner(&query(
        &root,
        &allowed_app,
        &app_edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(unresolved_app, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::ApplicationMembershipUnresolved, ..
            })))
    );
    Ok(())
}

#[test]
fn invalid_query_bounds_and_duplicate_direct_observations_are_rejected()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "invalid-input")?;
    let observed = observations(std::slice::from_ref(&service), &[TagCoverage::Complete])?;
    let direct = direct_queries(std::slice::from_ref(&service), &observed);
    let no_edges: [InheritanceEdge; 0] = [];
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [];
    let policy = policy()?;
    let first_direct = direct
        .first()
        .cloned()
        .ok_or_else(|| std::io::Error::other("direct owner fixture must contain one query"))?;
    let duplicate_direct = [first_direct.clone(), first_direct];
    let duplicate_query = query(
        &service,
        &allowed,
        &no_edges,
        &duplicate_direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        0,
        None,
        None,
        &policy,
    );
    assert!(matches!(
        resolve_inherited_owner(&duplicate_query),
        Err(InheritanceError::InvalidQuery)
    ));
    let excessive_hops = query(
        &service,
        &allowed,
        &no_edges,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        MAX_RELATION_HOPS.saturating_add(1),
        None,
        None,
        &policy,
    );
    assert!(matches!(
        resolve_inherited_owner(&excessive_hops),
        Err(InheritanceError::TooManyHops { .. })
    ));
    let self_edge = [InheritanceEdge::new(
        service.clone(),
        service.clone(),
        InheritanceRelation::Allowed(AllowedRelation::StackParent),
        EdgeSource::Model,
        ScopeOutcome::Complete,
    )];
    let cycle_query = query(
        &service,
        &[AllowedRelation::StackParent],
        &self_edge,
        &direct,
        &no_facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    );
    let self_edge_result = resolve_inherited_owner(&cycle_query)?;
    assert!(matches!(self_edge_result, InheritanceOutcome::Conflicting {
        reason: InheritanceConflictReason::CycleDetected,
        cycle: Some(cycle),
        ..
    } if cycle.as_ref() == [service.clone(), service.clone()]));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, rng_seed: proptest::test_runner::RngSeed::Fixed(3003), ..ProptestConfig::default() })]
    #[test]
    fn every_incomplete_relation_coverage_blocks_owner_assignment(code in 1u8..=5) {
        let coverage = match code {
            1 => ScopeOutcome::Partial,
            2 => ScopeOutcome::Inaccessible,
            3 => ScopeOutcome::Unsupported,
            4 => ScopeOutcome::Failed,
            _ => ScopeOutcome::Unobserved,
        };
        let service = resource("aws::ecs::service", "coverage-boundary").map_err(prop_error)?;
        let owner_resource = resource("aws::team::owner", "coverage-owner").map_err(prop_error)?;
        let keys = [service.clone()];
        let observed = observations(&keys, &[TagCoverage::Complete]).map_err(prop_error)?;
        let direct = direct_queries(&keys, &observed);
        let edge = InheritanceEdge::new(
            service.clone(), owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule, coverage,
        );
        let fact = ServiceOwnerDirectoryFact::new(
            service.clone(), DirectoryScope::for_service(&service), owner_resource,
            OwnerId::parse("team-blue").map_err(prop_error)?,
            SourceRef::parse("directory:coverage").map_err(prop_error)?,
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        ).map_err(prop_error)?;
        let edges = [edge];
        let facts = [fact];
        let allowed = [AllowedRelation::ServiceOwner];
        let policy = policy().map_err(prop_error)?;
        let result = resolve_inherited_owner(&query(
            &service, &allowed, &edges, &direct, &facts, AccountClass::Dedicated,
            ScopeOutcome::Complete, 1, None, None, &policy,
        )).map_err(prop_error)?;
        prop_assert!(matches!(result, InheritanceOutcome::Unknown { .. }), "incomplete relation coverage cannot assign owner");
    }

    #[test]
    fn every_incomplete_service_owner_fact_blocks_owner_assignment(code in 1u8..=5) {
        let fact_coverage = match code {
            1 => ScopeOutcome::Partial,
            2 => ScopeOutcome::Inaccessible,
            3 => ScopeOutcome::Unsupported,
            4 => ScopeOutcome::Failed,
            _ => ScopeOutcome::Unobserved,
        };
        let service = resource("aws::ecs::service", "fact-coverage").map_err(prop_error)?;
        let owner_resource = resource("aws::team::owner", "fact-owner").map_err(prop_error)?;
        let keys = [service.clone()];
        let observed = observations(&keys, &[TagCoverage::Complete]).map_err(prop_error)?;
        let direct = direct_queries(&keys, &observed);
        let edge = InheritanceEdge::new(
            service.clone(), owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        );
        let fact = ServiceOwnerDirectoryFact::new(
            service.clone(), DirectoryScope::for_service(&service), owner_resource,
            OwnerId::parse("team-blue").map_err(prop_error)?,
            SourceRef::parse("directory:incomplete-fact").map_err(prop_error)?,
            EdgeSource::ReviewedRule, fact_coverage,
        ).map_err(prop_error)?;
        let edges = [edge];
        let facts = [fact];
        let allowed = [AllowedRelation::ServiceOwner];
        let policy = policy().map_err(prop_error)?;
        let outcome = resolve_inherited_owner(&query(
            &service, &allowed, &edges, &direct, &facts, AccountClass::Dedicated,
            ScopeOutcome::Complete, 1, None, None, &policy,
        )).map_err(prop_error)?;
        prop_assert!(matches!(outcome, InheritanceOutcome::Unknown { known_candidates, .. }
            if known_candidates.is_empty()), "incomplete directory evidence cannot assign owner");
    }

    #[test]
    fn hop_limit_boundary_never_traverses(hop_budget in 0u8..=1) {
        let service = resource("aws::ecs::service", "hop-root").map_err(prop_error)?;
        let owner_resource = resource("aws::team::owner", "hop-owner").map_err(prop_error)?;
        let keys = [service.clone()];
        let observed = observations(&keys, &[TagCoverage::Complete]).map_err(prop_error)?;
        let direct = direct_queries(&keys, &observed);
        let edge = InheritanceEdge::new(
            service.clone(), owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        );
        let fact = ServiceOwnerDirectoryFact::new(
            service.clone(), DirectoryScope::for_service(&service), owner_resource,
            OwnerId::parse("team-blue").map_err(prop_error)?,
            SourceRef::parse("directory:hop").map_err(prop_error)?,
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        ).map_err(prop_error)?;
        let edges = [edge];
        let facts = [fact];
        let allowed = [AllowedRelation::ServiceOwner];
        let policy = policy().map_err(prop_error)?;
        let result = resolve_inherited_owner(&query(
            &service, &allowed, &edges, &direct, &facts, AccountClass::Dedicated,
            ScopeOutcome::Complete, hop_budget, None, None, &policy,
        )).map_err(prop_error)?;
        if hop_budget == 0 {
            prop_assert!(matches!(result, InheritanceOutcome::Unknown { evidence, .. }
                if evidence.iter().any(|item| matches!(item.kind,
                    inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                        reason: InheritanceUnknownReason::HopLimitReached, ..
                    }))), "zero hop budget must not traverse the edge");
        } else {
            prop_assert!(matches!(result, InheritanceOutcome::InheritedServiceOwner { .. }), "one hop permits complete service-owner evidence");
        }
    }
}

fn resolve_owner_chain(
    edge_count: usize,
    max_hops: u8,
) -> Result<InheritanceOutcome, Box<dyn Error>> {
    let resources = (0..=edge_count)
        .map(|index| {
            if index == edge_count {
                resource("aws::team::owner", "chain-owner")
            } else {
                resource("aws::ecs::service", &format!("chain-{index}"))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let observed = observations(&resources, &vec![TagCoverage::Complete; resources.len()])?;
    let direct = direct_queries(&resources, &observed);
    let mut edges = Vec::new();
    for index in 0..edge_count {
        let from = resources.get(index).ok_or("missing chain source")?;
        let to = resources.get(index + 1).ok_or("missing chain target")?;
        let final_edge = index + 1 == edge_count;
        edges.push(InheritanceEdge::new(
            from.clone(),
            to.clone(),
            InheritanceRelation::Allowed(if final_edge {
                AllowedRelation::ServiceOwner
            } else {
                AllowedRelation::StackParent
            }),
            if final_edge {
                EdgeSource::ReviewedRule
            } else {
                EdgeSource::Model
            },
            ScopeOutcome::Complete,
        ));
    }
    let service = resources
        .get(edge_count - 1)
        .ok_or("missing service source")?;
    let owner_resource = resources.get(edge_count).ok_or("missing owner resource")?;
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(service),
        owner_resource.clone(),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:chain")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [fact];
    let allowed = [AllowedRelation::StackParent, AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let root = resources.first().ok_or("missing chain root")?;
    Ok(resolve_inherited_owner(&query(
        root,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        max_hops,
        None,
        None,
        &policy,
    ))?)
}

#[test]
fn service_owner_chain_accepts_eighth_hop_and_rejects_ninth() -> Result<(), Box<dyn Error>> {
    let at_limit = resolve_owner_chain(8, MAX_RELATION_HOPS)?;
    assert!(
        matches!(at_limit, InheritanceOutcome::InheritedServiceOwner { owner, hops, .. }
        if owner.as_str() == "team-blue" && hops.len() == 8)
    );
    let beyond_limit = resolve_owner_chain(9, MAX_RELATION_HOPS)?;
    assert!(
        matches!(beyond_limit, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::HopLimitReached, ..
            })))
    );
    Ok(())
}

#[test]
fn complete_service_owner_edge_without_directory_fact_is_unknown() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "missing-fact-service")?;
    let owner = resource("aws::team::owner", "missing-fact-owner")?;
    let observed = observations(std::slice::from_ref(&service), &[TagCoverage::Complete])?;
    let direct = direct_queries(std::slice::from_ref(&service), &observed);
    let edge = InheritanceEdge::new(
        service.clone(),
        owner,
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    );
    let edges = [edge];
    let facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(outcome, InheritanceOutcome::Unknown { evidence, known_candidates, .. }
        if known_candidates.is_empty() && evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::MissingServiceOwnerFact, ..
            })))
    );
    Ok(())
}

#[test]
fn intermediate_missing_direct_observation_blocks_directory_assignment_and_recovers()
-> Result<(), Box<dyn Error>> {
    let root = resource("aws::ecs::service", "intermediate-root")?;
    let parent = resource("aws::ecs::service", "intermediate-parent")?;
    let owner = resource("aws::team::owner", "intermediate-owner")?;
    let resources = [root.clone(), parent.clone()];
    let observed = observations(&resources, &[TagCoverage::Complete; 2])?;
    let direct = direct_queries(&resources, &observed);
    let root_observed = observations(std::slice::from_ref(&root), &[TagCoverage::Complete])?;
    let root_direct = direct_queries(std::slice::from_ref(&root), &root_observed);
    let edges = [
        InheritanceEdge::new(
            root.clone(),
            parent.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            parent.clone(),
            owner.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        ),
    ];
    let facts = [ServiceOwnerDirectoryFact::new(
        parent.clone(),
        DirectoryScope::for_service(&parent),
        owner,
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:intermediate")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let allowed = [AllowedRelation::StackParent, AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let adverse = resolve_inherited_owner(&query(
        &root,
        &allowed,
        &edges,
        &root_direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        2,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(adverse, InheritanceOutcome::Unknown { evidence, known_candidates, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Direct {
                reason: inventory_assessment::ownership::u02::UnknownReason::MissingResourceObservation,
                coverage: TagCoverage::Unobserved, ..
            })) && known_candidates.iter().any(|candidate|
                candidate.owner().as_str() == "team-blue"
                    && candidate.origin() == CandidateOrigin::ServiceOwnerDirectory))
    );
    let recovered = resolve_inherited_owner(&query(
        &root,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        2,
        None,
        None,
        &policy,
    ))?;
    assert!(
        matches!(recovered, InheritanceOutcome::InheritedServiceOwner { owner, .. }
        if owner.as_str() == "team-blue")
    );
    Ok(())
}

#[test]
fn directory_fact_without_matching_edge_cannot_create_an_owner() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "svc")?;
    let owner_resource = resource("aws::team::owner", "team-blue")?;
    let keys = [service.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        owner_resource,
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:claimed")?,
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [fact];
    let edges: [InheritanceEdge; 0] = [];
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        AccountClass::Dedicated,
        ScopeOutcome::Complete,
        1,
        None,
        None,
        &policy,
    ))?;
    assert!(matches!(outcome, InheritanceOutcome::Unowned { .. }));
    Ok(())
}

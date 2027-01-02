use inventory_assessment::ownership::app::{
    ApplicationGroupingOutcome, ApplicationMembershipEvidence, ApplicationMembershipInput,
    CatalogCoverage, CatalogEntry, EvidenceCoverage as AppEvidenceCoverage, ServiceCatalogId,
    ServiceCatalogRef, ServiceId,
};
use inventory_assessment::ownership::u01::{
    ConfiguredStrategy, OwnershipPolicy, OwnershipStrategy,
};
use inventory_assessment::ownership::u02::{
    DirectOwnerQuery, OwnerId, SourceRef, TagKey, TagObservationRef,
};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, CandidateOrigin, DirectoryOwner, DirectoryScope,
    InheritanceConflictReason, InheritanceEdge, InheritanceOutcome, InheritanceQuery,
    InheritanceRelation, InheritanceUnknownReason, ServiceOwnerDirectoryFact, SharedAccountOptIn,
    resolve_inherited_owner,
};
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome, Tag,
    TagCoverage, TagObservation,
};
use proptest::prelude::*;
use std::error::Error;

pub(crate) fn prop_error(error: impl std::fmt::Display) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

pub(crate) fn resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("111122223333")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

pub(crate) fn policy() -> Result<OwnershipPolicy, Box<dyn Error>> {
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

pub(crate) fn observations(
    resources: &[ResourceKey],
    coverage: &[TagCoverage],
) -> Result<Vec<TagObservation>, Box<dyn Error>> {
    if resources.len() != coverage.len() {
        return Err(std::io::Error::other("resource and coverage counts differ").into());
    }
    resources
        .iter()
        .zip(coverage)
        .map(|(resource, item_coverage)| {
            Ok(TagObservation::dedicated(
                resource.clone(),
                *item_coverage,
                Vec::<Tag>::new(),
            )?)
        })
        .collect()
}

pub(crate) fn direct_queries<'a>(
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

pub(crate) fn service_catalog(
    catalog_id: &str,
    service_id: &str,
    application_id: &str,
) -> Result<ServiceCatalogRef, Box<dyn Error>> {
    let parsed_catalog_id = ServiceCatalogId::parse(catalog_id)?;
    let parsed_service_id = ServiceId::parse(service_id)?;
    let inner_application_id =
        inventory_assessment::ownership::app::ApplicationId::parse(application_id)?;
    let source = inventory_assessment::ownership::app::SourceRef::parse("catalog:reviewed")?;
    let entry = CatalogEntry::new(
        parsed_catalog_id.clone(),
        parsed_service_id,
        inner_application_id,
        None,
        source,
    );
    Ok(ServiceCatalogRef::new(
        parsed_catalog_id,
        vec![entry],
        CatalogCoverage::Complete,
    )?)
}

pub(crate) fn membership_input(
    resource: ResourceKey,
    service_name: &str,
    entry: CatalogEntry,
) -> Result<ApplicationMembershipInput, Box<dyn Error>> {
    Ok(ApplicationMembershipInput::new(
        resource,
        service_name.to_owned(),
        ApplicationMembershipEvidence::new(
            vec![entry],
            Vec::new(),
            Vec::new(),
            AppEvidenceCoverage::Complete,
            AppEvidenceCoverage::Complete,
        ),
    )?)
}

pub(crate) struct QueryOptions<'a> {
    class: AccountClass,
    graph_coverage: ScopeOutcome,
    max_hops: u8,
    opt_in: Option<&'a SharedAccountOptIn>,
    groups: Option<&'a ApplicationGroupingOutcome>,
    policy: &'a OwnershipPolicy,
}

impl<'a> QueryOptions<'a> {
    pub(crate) fn new(
        class: AccountClass,
        graph_coverage: ScopeOutcome,
        max_hops: u8,
        opt_in: Option<&'a SharedAccountOptIn>,
        groups: Option<&'a ApplicationGroupingOutcome>,
        policy: &'a OwnershipPolicy,
    ) -> Self {
        Self {
            class,
            graph_coverage,
            max_hops,
            opt_in,
            groups,
            policy,
        }
    }
}

pub(crate) fn query<'a>(
    root: &'a ResourceKey,
    allowed: &'a [AllowedRelation],
    edges: &'a [InheritanceEdge],
    direct: &'a [DirectOwnerQuery<'a>],
    facts: &'a [ServiceOwnerDirectoryFact],
    options: QueryOptions<'a>,
) -> InheritanceQuery<'a> {
    InheritanceQuery {
        resource: root,
        account_class: options.class,
        allowed_relations: allowed,
        graph_coverage: options.graph_coverage,
        max_hops: options.max_hops,
        policy: options.policy,
        edges,
        direct_owner_queries: direct,
        directory_facts: facts,
        shared_opt_in: options.opt_in,
        application_groups: options.groups,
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
        DirectoryOwner::new(
            owner_resource,
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:precedence")?,
        ),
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
            QueryOptions::new(
                AccountClass::Dedicated,
                ScopeOutcome::Complete,
                2,
                None,
                Some(&groups),
                &ordered_policy,
            ),
        ))?;
        let service_owner = match outcome {
            InheritanceOutcome::InheritedServiceOwner {
                owner,
                source_ref,
                hops,
                lower_candidates,
                ..
            } => {
                ensure_eq!(owner.as_str(), "team-blue");
                ensure_eq!(source_ref.as_str(), "directory:precedence");
                ensure_eq!(hops.len(), 2);
                ensure_eq!(lower_candidates.len(), 1);
                ensure_eq!(
                    lower_candidates
                        .first()
                        .map(|candidate| candidate.owner().as_str()),
                    Some("team-green")
                );
                true
            }
            _ => false,
        };
        ensure!(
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            0,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(matches!(outcome, InheritanceOutcome::Owner { selected, .. }
            if selected.origin() == CandidateOrigin::Direct
                && selected.owner().as_str() == "team-green"));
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
        QueryOptions::new(
            AccountClass::Shared,
            ScopeOutcome::Partial,
            0,
            Some(&opt_in),
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(&outcome, InheritanceOutcome::Unknown { known_candidates, .. }
        if known_candidates.len() == 2
            && known_candidates
                .first()
                .is_some_and(|candidate| candidate.origin() == CandidateOrigin::Direct)
            && known_candidates
                .get(1)
                .is_some_and(|candidate| {
                    candidate.origin() == CandidateOrigin::SharedAccountOptIn
                }))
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
        QueryOptions::new(
            AccountClass::Shared,
            ScopeOutcome::Partial,
            0,
            Some(&partial_opt_in),
            None,
            &policy,
        ),
    ))?;
    ensure!(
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
        DirectoryOwner::new(
            owner,
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:partial")?,
        ),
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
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
    let unused_resources = inventory_assessment::ownership::u03::MAX_INHERITANCE_EDGES
        .checked_sub(resources.len())
        .ok_or("edge-cap fixture exceeds its resource bound")?;
    for index in 0..unused_resources {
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
        let target_index = index.checked_add(1).ok_or("chain index overflow")?;
        let to = resources.get(target_index).ok_or("missing chain target")?;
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            8,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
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
        DirectoryOwner::new(
            owner_resource.clone(),
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:service-owner")?,
        ),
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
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
            ensure_eq!(owner.as_str(), "team-blue");
            ensure_eq!(source_strategy, OwnershipStrategy::Directory);
            ensure_eq!(
                priority,
                1,
                "directory strategy keeps its nonzero configured precedence"
            );
            ensure_eq!(hops.len(), 1);
            ensure_eq!(hops.first().map(|hop| &hop.to), Some(&owner_resource));
            ensure!(corroborating_candidates.is_empty());
            ensure!(lower_candidates.is_empty());
            ensure!(unsupported_relations.is_empty());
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
        DirectoryOwner::new(
            owner_resource,
            OwnerId::parse("team-green")?,
            SourceRef::parse("directory:shared-owner")?,
        ),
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
        QueryOptions::new(
            AccountClass::Shared,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(matches!(adverse, InheritanceOutcome::Unknown {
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
        QueryOptions::new(
            AccountClass::Shared,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(matches!(recovered, InheritanceOutcome::NotAssigned {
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
        QueryOptions::new(
            AccountClass::Shared,
            ScopeOutcome::Complete,
            1,
            Some(&opt_in),
            None,
            &policy,
        ),
    ))?;
    ensure!(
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    let expected_cycle = [first.clone(), second.clone(), first.clone()];
    let cycle_matches = match &outcome {
        InheritanceOutcome::Conflicting {
            cycle: Some(cycle), ..
        } => cycle.as_ref() == expected_cycle,
        _ => false,
    };
    ensure!(cycle_matches);
    let extended_query = query(
        &first,
        &allowed,
        &edges,
        &direct,
        &no_facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            2,
            None,
            None,
            &policy,
        ),
    );
    let repeated_cycle = resolve_inherited_owner(&extended_query)?;
    ensure!(matches!(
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(result, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Direct {
                reason: inventory_assessment::ownership
                    ::u02::UnknownReason::MissingResourceObservation,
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
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(matches!(
        outcome,
        InheritanceOutcome::Unknown {
            evidence,
            unsupported_relations,
            ..
        } if evidence.iter().any(|item| matches!(
            item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::UnsupportedRelation,
                ..
            }
        )) && unsupported_relations.as_ref() == [unsupported]
    ));
    Ok(())
}

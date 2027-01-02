use super::fixtures::{direct_queries, observations, policy, resource};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::inherited_ownership::{
    InheritedOwnershipError, InheritedOwnershipPublication, InheritedOwnershipQuery,
    InheritedOwnershipStatus, InheritedOwnershipView,
};
use inventory_assessment::ownership::owner::OwnerExplanation;
use inventory_assessment::ownership::u01::{OwnershipPolicy, OwnershipStrategy, StrategyPriority};
use inventory_assessment::ownership::u02::{
    DirectOverride, DirectOwnerQuery, FactCode, OwnerId, SourceRef, TagKey, TagObservationRef,
    UnknownReason,
};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, CandidateOrigin, DirectoryOwner, DirectoryScope,
    InheritanceConflictReason, InheritanceEdge, InheritanceOutcome, InheritanceRelation,
    ServiceOwnerDirectoryFact, SharedAccountOptIn, UnknownEvidenceKind,
};
use inventory_core::inventory::{
    EdgeSource, ResourceKey, ScopeOutcome, Tag, TagCoverage, TagObservation,
};
use std::error::Error;

fn consumer_graph(nodes: &[ResourceKey]) -> Result<CanonicalGraph<'_>, Box<dyn Error>> {
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges: &[],
        evidence: &[],
    };
    Ok(CanonicalGraph::from_snapshot(&input)?)
}

struct ConsumerOptions<'a> {
    class: AccountClass,
    allowed: &'a [AllowedRelation],
    edges: &'a [InheritanceEdge],
    direct: &'a [DirectOwnerQuery<'a>],
    facts: &'a [ServiceOwnerDirectoryFact],
    opt_in: Option<&'a SharedAccountOptIn>,
    policy: &'a OwnershipPolicy,
}

impl<'a> ConsumerOptions<'a> {
    fn new(
        class: AccountClass,
        allowed: &'a [AllowedRelation],
        edges: &'a [InheritanceEdge],
        direct: &'a [DirectOwnerQuery<'a>],
        facts: &'a [ServiceOwnerDirectoryFact],
        opt_in: Option<&'a SharedAccountOptIn>,
        policy: &'a OwnershipPolicy,
    ) -> Self {
        Self {
            class,
            allowed,
            edges,
            direct,
            facts,
            opt_in,
            policy,
        }
    }
}

fn consumer_query<'a>(
    service: &'a ResourceKey,
    options: ConsumerOptions<'a>,
) -> InheritedOwnershipQuery<'a> {
    InheritedOwnershipQuery {
        resource: service,
        account_class: options.class,
        allowed_relations: options.allowed,
        graph_coverage: ScopeOutcome::Complete,
        max_hops: 1,
        policy: options.policy,
        edges: options.edges,
        direct_owner_queries: options.direct,
        directory_facts: options.facts,
        shared_opt_in: options.opt_in,
    }
}

#[test]
fn consumer_publishes_valid_inherited_service_owner() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "consumer-svc")?;
    let owner_resource = resource("aws::team::owner", "consumer-owner")?;
    let nodes = [service.clone(), owner_resource.clone()];
    let canonical = consumer_graph(&nodes)?;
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
            SourceRef::parse("directory:consumer")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let keys = [service.clone(), owner_resource.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete, TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let policy = policy()?;
    let allowed = [AllowedRelation::ServiceOwner];
    let query = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &direct,
            &facts,
            None,
            &policy,
        ),
    );
    let view = InheritedOwnershipView::resolve(&canonical, &query)?;
    ensure_eq!(view.status(), InheritedOwnershipStatus::Assigned);
    ensure_eq!(view.owner().map(|owner| owner.as_str()), Some("team-blue"));
    ensure!(matches!(
        view.outcome(),
        InheritanceOutcome::InheritedServiceOwner { hops, .. } if hops.len() == 1
    ));
    let partial_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let partial = CanonicalGraph::from_snapshot(&partial_input)?;
    ensure_eq!(
        InheritedOwnershipView::resolve(&partial, &query),
        Err(InheritedOwnershipError::GraphCoverageMismatch {
            claimed: ScopeOutcome::Complete,
            actual: ScopeOutcome::Partial,
        })
    );
    Ok(())
}

#[test]
fn consumer_distinguishes_conclusive_unowned_from_unknown() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "consumer-unowned")?;
    let nodes = [service.clone()];
    let canonical = consumer_graph(&nodes)?;
    let keys = [service.clone()];
    let complete_observed = observations(&keys, &[TagCoverage::Complete])?;
    let failed_observed = observations(&keys, &[TagCoverage::Failed])?;
    let complete_direct = direct_queries(&keys, &complete_observed);
    let failed_direct = direct_queries(&keys, &failed_observed);
    let policy = policy()?;
    let unowned = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &[],
            &[],
            &complete_direct,
            &[],
            None,
            &policy,
        ),
    );
    let unknown = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &[],
            &[],
            &failed_direct,
            &[],
            None,
            &policy,
        ),
    );

    let unowned_view = InheritedOwnershipView::resolve(&canonical, &unowned)?;
    ensure_eq!(unowned_view.status(), InheritedOwnershipStatus::Unowned);
    ensure!(unowned_view.owner().is_none());
    ensure!(matches!(
        unowned_view.outcome(),
        InheritanceOutcome::Unowned { .. }
    ));

    let unknown_view = InheritedOwnershipView::resolve(&canonical, &unknown)?;
    ensure_eq!(unknown_view.status(), InheritedOwnershipStatus::Unknown);
    ensure!(unknown_view.owner().is_none());
    ensure!(matches!(
        unknown_view.outcome(),
        InheritanceOutcome::Unknown { .. }
    ));
    Ok(())
}

#[test]
fn consumer_rejects_shared_account_without_opt_in_and_clears_stale_publication()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "consumer-shared")?;
    let owner_resource = resource("aws::team::owner", "consumer-shared-owner")?;
    let nodes = [service.clone(), owner_resource.clone()];
    let canonical = consumer_graph(&nodes)?;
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
            OwnerId::parse("team-green")?,
            SourceRef::parse("directory:consumer-shared")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let keys = [service.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let policy = policy()?;
    let allowed = [AllowedRelation::ServiceOwner];
    let opt_in = SharedAccountOptIn::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("shared-opt-in:approved")?,
        ScopeOutcome::Complete,
    )?;
    let mut publication = InheritedOwnershipPublication::default();
    let good = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Shared,
            &allowed,
            &edges,
            &direct,
            &facts,
            Some(&opt_in),
            &policy,
        ),
    );
    publication.replace(&canonical, &good)?;
    ensure_eq!(
        publication.get().map(|view| view.status()),
        Some(InheritedOwnershipStatus::Assigned)
    );
    ensure_eq!(
        publication
            .get()
            .and_then(|view| view.owner())
            .map(OwnerId::as_str),
        Some("team-blue")
    );
    let adverse = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Shared,
            &allowed,
            &edges,
            &direct,
            &facts,
            None,
            &policy,
        ),
    );
    publication.replace(&canonical, &adverse)?;
    ensure_eq!(
        publication.get().map(|view| view.status()),
        Some(InheritedOwnershipStatus::NotAssigned)
    );
    ensure!(publication.get().and_then(|view| view.owner()).is_none());
    Ok(())
}

#[test]
fn consumer_recovers_valid_publication_after_adverse_state_on_same_slot()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "consumer-recovery")?;
    let owner_resource = resource("aws::team::owner", "consumer-recovery-owner")?;
    let nodes = [service.clone(), owner_resource.clone()];
    let canonical = consumer_graph(&nodes)?;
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
            OwnerId::parse("team-green")?,
            SourceRef::parse("directory:consumer-recovery")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let keys = [service.clone()];
    let failed_observed = observations(&keys, &[TagCoverage::Failed])?;
    let complete_observed = observations(&keys, &[TagCoverage::Complete])?;
    let failed_direct = direct_queries(&keys, &failed_observed);
    let complete_direct = direct_queries(&keys, &complete_observed);
    let policy = policy()?;
    let allowed = [AllowedRelation::ServiceOwner];

    let mut publication = InheritedOwnershipPublication::default();
    let adverse = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Shared,
            &allowed,
            &edges,
            &failed_direct,
            &facts,
            None,
            &policy,
        ),
    );
    publication.replace(&canonical, &adverse)?;
    ensure_eq!(
        publication.get().map(|view| view.status()),
        Some(InheritedOwnershipStatus::Unknown)
    );
    let recovered = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &complete_direct,
            &facts,
            None,
            &policy,
        ),
    );
    publication.replace(&canonical, &recovered)?;
    ensure_eq!(
        publication.get().map(|view| view.status()),
        Some(InheritedOwnershipStatus::Assigned)
    );
    ensure_eq!(
        publication
            .get()
            .and_then(|view| view.owner())
            .map(OwnerId::as_str),
        Some("team-green")
    );
    Ok(())
}

#[test]
fn consumer_keeps_cycle_outcome_out_of_the_owner_slot() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "consumer-cycle-a")?;
    let parent = resource("aws::ecs::service", "consumer-cycle-b")?;
    let nodes = [service.clone(), parent.clone()];
    let canonical = consumer_graph(&nodes)?;
    let edges = [
        InheritanceEdge::new(
            service.clone(),
            parent.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            parent.clone(),
            service.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
    ];
    let keys = [service.clone(), parent.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete, TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let policy = policy()?;
    let allowed = [AllowedRelation::StackParent];
    let query = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &direct,
            &[],
            None,
            &policy,
        ),
    );
    let mut publication = InheritedOwnershipPublication::default();
    publication.replace(&canonical, &query)?;
    let view = publication
        .get()
        .ok_or_else(|| std::io::Error::other("cycle must resolve to a view"))?;
    ensure_eq!(view.status(), InheritedOwnershipStatus::Conflicting);
    ensure!(view.owner().is_none());
    ensure!(matches!(
        view.outcome(),
        InheritanceOutcome::Conflicting {
            reason: InheritanceConflictReason::CycleDetected,
            ..
        }
    ));
    Ok(())
}

#[test]
fn consumer_rejects_query_resources_outside_the_graph() -> Result<(), Box<dyn Error>> {
    let allowed = [AllowedRelation::ServiceOwner];
    let service = resource("aws::ecs::service", "consumer-inside")?;
    let outside = resource("aws::team::owner", "consumer-outside")?;
    let nodes = [service.clone()];
    let canonical = consumer_graph(&nodes)?;
    let edges = [InheritanceEdge::new(
        service.clone(),
        outside.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )];
    let direct: [DirectOwnerQuery; 0] = [];
    let policy = policy()?;
    let query = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &direct,
            &[],
            None,
            &policy,
        ),
    );
    ensure_eq!(
        InheritedOwnershipView::resolve(&canonical, &query),
        Err(InheritedOwnershipError::ResourceOutsideGraph(
            outside.clone()
        ))
    );
    let mut publication = InheritedOwnershipPublication::default();
    ensure_eq!(
        publication.replace(&canonical, &query),
        Err(InheritedOwnershipError::ResourceOutsideGraph(outside))
    );
    ensure!(publication.get().is_none());
    Ok(())
}

#[test]
fn operational_owner_preserves_precedence_and_lower_evidence_for_every_arrival_order()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "operational-precedence-a-svc")?;
    let parent = resource("aws::ecs::service", "operational-precedence-z-parent")?;
    let owner_resource = resource("aws::team::owner", "operational-precedence-owner")?;
    let nodes = [service.clone(), parent.clone(), owner_resource.clone()];
    let canonical = consumer_graph(&nodes)?;
    let service_observation =
        TagObservation::dedicated(service.clone(), TagCoverage::Complete, Vec::<Tag>::new())?;
    let parent_observation = TagObservation::dedicated(
        parent.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-green")?],
    )?;
    let facts = [ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        DirectoryOwner::new(
            owner_resource.clone(),
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:operational-precedence")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let allowed = [AllowedRelation::ServiceOwner, AllowedRelation::StackParent];
    let policy = policy()?;

    for reverse in [false, true] {
        let mut direct = vec![
            DirectOwnerQuery {
                resource: &service,
                configured_owner_tag_keys: Box::new([]),
                explicit_override: None,
                tag_observation: Some(TagObservationRef::from(&service_observation)),
            },
            DirectOwnerQuery {
                resource: &parent,
                configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
                explicit_override: None,
                tag_observation: Some(TagObservationRef::from(&parent_observation)),
            },
        ];
        let mut edges = vec![
            InheritanceEdge::new(
                service.clone(),
                owner_resource.clone(),
                InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
                EdgeSource::ReviewedRule,
                ScopeOutcome::Complete,
            ),
            InheritanceEdge::new(
                service.clone(),
                parent.clone(),
                InheritanceRelation::Allowed(AllowedRelation::StackParent),
                EdgeSource::ReviewedRule,
                ScopeOutcome::Complete,
            ),
        ];
        if reverse {
            direct.reverse();
            edges.reverse();
        }
        let query = consumer_query(
            &service,
            ConsumerOptions::new(
                AccountClass::Dedicated,
                &allowed,
                &edges,
                &direct,
                &facts,
                None,
                &policy,
            ),
        );
        let view = InheritedOwnershipView::resolve(&canonical, &query)?;
        let operational = view.operational_owner();
        ensure_eq!(operational.status(), InheritedOwnershipStatus::Assigned);
        ensure_eq!(operational.owner().map(OwnerId::as_str), Some("team-blue"));
        let selected = operational
            .selected()
            .ok_or_else(|| std::io::Error::other("assigned outcome must have a selection"))?;
        ensure_eq!(selected.source_strategy(), OwnershipStrategy::Directory);
        ensure_eq!(selected.priority(), 1);
        ensure_eq!(selected.origin(), CandidateOrigin::ServiceOwnerDirectory);
        ensure_eq!(selected.evidence_coverage(), Some(ScopeOutcome::Complete));
        ensure_eq!(selected.confidence().map(|value| value.value()), None);
        ensure!(selected.supporting_facts().is_empty());
        ensure_eq!(selected.hops().len(), 1);
        ensure_eq!(selected.lower_candidates().len(), 1);
        let lower = selected
            .lower_candidates()
            .first()
            .ok_or_else(|| std::io::Error::other("lower candidate must remain visible"))?;
        ensure_eq!(lower.owner().as_str(), "team-green");
        ensure_eq!(lower.source_strategy(), OwnershipStrategy::Tags);
        ensure_eq!(lower.priority(), 3);
        ensure_eq!(lower.origin(), CandidateOrigin::InheritedDirect);
        ensure!(selected.priority() < lower.priority());
        match operational.explanation() {
            OwnerExplanation::Assigned(explained) => {
                ensure_eq!(explained.owner().as_str(), "team-blue");
                ensure_eq!(explained.lower_candidates(), selected.lower_candidates());
            }
            _ => return Err(std::io::Error::other("assigned explanation changed").into()),
        }
    }
    Ok(())
}

#[test]
fn operational_owner_retains_direct_confidence_facts_and_lower_tag() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "operational-direct-facts")?;
    let nodes = [service.clone()];
    let canonical = consumer_graph(&nodes)?;
    let observation = TagObservation::dedicated(
        service.clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-green")?],
    )?;
    let direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
        explicit_override: Some(DirectOverride {
            owner: OwnerId::parse("team-blue")?,
            source_ref: SourceRef::parse("override:operational-facts")?,
            priority: StrategyPriority::new(0)?,
        }),
        tag_observation: Some(TagObservationRef::from(&observation)),
    }];
    let policy = policy()?;
    let query = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &[],
            &[],
            &direct,
            &[],
            None,
            &policy,
        ),
    );
    let view = InheritedOwnershipView::resolve(&canonical, &query)?;
    let selected = view
        .operational_owner()
        .selected()
        .ok_or_else(|| std::io::Error::other("direct outcome must have a selection"))?;
    ensure_eq!(selected.owner().as_str(), "team-blue");
    ensure_eq!(
        selected.source_strategy(),
        OwnershipStrategy::ExplicitOverride
    );
    ensure_eq!(selected.confidence().map(|value| value.value()), Some(100));
    ensure_eq!(selected.supporting_facts().len(), 1);
    let selected_fact = selected
        .supporting_facts()
        .first()
        .ok_or_else(|| std::io::Error::other("selected fact must be retained"))?;
    ensure_eq!(
        selected_fact.description,
        FactCode::ExplicitOverrideSelected
    );
    ensure_eq!(selected.lower_candidates().len(), 1);
    let lower = selected
        .lower_candidates()
        .first()
        .ok_or_else(|| std::io::Error::other("lower tag must be retained"))?
        .direct_candidate()
        .ok_or_else(|| std::io::Error::other("lower tag must retain direct evidence"))?;
    ensure_eq!(lower.owner.as_str(), "team-green");
    ensure_eq!(lower.confidence.value(), 90);
    ensure_eq!(lower.facts.len(), 1);
    let lower_fact = lower
        .facts
        .first()
        .ok_or_else(|| std::io::Error::other("lower tag fact must be retained"))?;
    ensure_eq!(lower_fact.description, FactCode::LowerCandidateVisible);
    Ok(())
}

#[test]
fn failed_tag_read_replaces_valid_owner_with_unknown_not_negative() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "operational-failed-read")?;
    let owner_resource = resource("aws::team::owner", "operational-failed-owner")?;
    let nodes = [service.clone(), owner_resource.clone()];
    let canonical = consumer_graph(&nodes)?;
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
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:operational-failed")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let allowed = [AllowedRelation::ServiceOwner];
    let complete =
        TagObservation::dedicated(service.clone(), TagCoverage::Complete, Vec::<Tag>::new())?;
    let failed =
        TagObservation::dedicated(service.clone(), TagCoverage::Failed, Vec::<Tag>::new())?;
    let complete_direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&complete)),
    }];
    let failed_direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&failed)),
    }];
    let policy = policy()?;
    let valid = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &complete_direct,
            &facts,
            None,
            &policy,
        ),
    );
    let adverse = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &failed_direct,
            &facts,
            None,
            &policy,
        ),
    );
    let mut publication = InheritedOwnershipPublication::default();
    publication.replace(&canonical, &valid)?;
    ensure_eq!(
        publication
            .get()
            .and_then(|view| view.owner())
            .map(OwnerId::as_str),
        Some("team-blue")
    );

    publication.replace(&canonical, &adverse)?;
    let view = publication
        .get()
        .ok_or_else(|| std::io::Error::other("adverse outcome must replace the valid view"))?;
    ensure_eq!(view.status(), InheritedOwnershipStatus::Unknown);
    ensure!(view.owner().is_none());
    ensure!(view.operational_owner().selected().is_none());
    match view.operational_owner().explanation() {
        OwnerExplanation::Unknown {
            known_candidates,
            evidence,
            ..
        } => {
            ensure_eq!(known_candidates.len(), 1);
            ensure!(evidence.iter().any(|item| matches!(
                &item.kind,
                UnknownEvidenceKind::Direct {
                    reason: UnknownReason::TagReadFailed,
                    coverage: TagCoverage::Failed,
                    ..
                }
            )));
        }
        _ => return Err(std::io::Error::other("failed read must remain unknown").into()),
    }

    let negative = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &[],
            &[],
            &complete_direct,
            &[],
            None,
            &policy,
        ),
    );
    publication.replace(&canonical, &negative)?;
    let next_view = publication
        .get()
        .ok_or_else(|| std::io::Error::other("negative outcome must be published"))?;
    ensure_eq!(next_view.status(), InheritedOwnershipStatus::Unowned);
    ensure!(next_view.owner().is_none());
    match next_view.operational_owner().explanation() {
        OwnerExplanation::Unowned { visited } => ensure_eq!(visited.len(), 1),
        _ => return Err(std::io::Error::other("complete empty read must be unowned").into()),
    }

    let missing_direct: [DirectOwnerQuery; 0] = [];
    let missing = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &[],
            &[],
            &missing_direct,
            &[],
            None,
            &policy,
        ),
    );
    let missing_view = InheritedOwnershipView::resolve(&canonical, &missing)?;
    ensure_eq!(missing_view.status(), InheritedOwnershipStatus::Unknown);
    match missing_view.operational_owner().explanation() {
        OwnerExplanation::Unknown { evidence, .. } => ensure!(evidence.iter().any(|item| {
            matches!(
                &item.kind,
                UnknownEvidenceKind::Direct {
                    reason: UnknownReason::MissingResourceObservation,
                    coverage: TagCoverage::Unobserved,
                    ..
                }
            )
        })),
        _ => return Err(std::io::Error::other("missing observation must be unknown").into()),
    }
    Ok(())
}

#[test]
fn failed_override_is_retained_internally_but_public_unknown_before_suppression()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "operational-failed-override")?;
    let nodes = [service.clone()];
    let canonical = consumer_graph(&nodes)?;
    let failed =
        TagObservation::dedicated(service.clone(), TagCoverage::Failed, Vec::<Tag>::new())?;
    let direct = [DirectOwnerQuery {
        resource: &service,
        configured_owner_tag_keys: vec![TagKey::parse("owner")?].into_boxed_slice(),
        explicit_override: Some(DirectOverride {
            owner: OwnerId::parse("team-blue")?,
            source_ref: SourceRef::parse("override:failed-public")?,
            priority: StrategyPriority::new(0)?,
        }),
        tag_observation: Some(TagObservationRef::from(&failed)),
    }];
    let policy = policy()?;

    for class in [AccountClass::Dedicated, AccountClass::Shared] {
        let query = consumer_query(
            &service,
            ConsumerOptions::new(class, &[], &[], &direct, &[], None, &policy),
        );
        let view = InheritedOwnershipView::resolve(&canonical, &query)?;
        ensure_eq!(view.status(), InheritedOwnershipStatus::Unknown);
        ensure!(view.owner().is_none());
        ensure!(view.operational_owner().selected().is_none());
        match view.operational_owner().explanation() {
            OwnerExplanation::Unknown {
                known_candidates,
                evidence,
                ..
            } => {
                ensure_eq!(known_candidates.len(), 1);
                let candidate = known_candidates.first().ok_or_else(|| {
                    std::io::Error::other("failed override candidate must be retained")
                })?;
                ensure_eq!(candidate.owner().as_str(), "team-blue");
                ensure_eq!(
                    candidate.source_strategy(),
                    OwnershipStrategy::ExplicitOverride
                );
                ensure!(evidence.iter().any(|item| matches!(
                    &item.kind,
                    UnknownEvidenceKind::Direct {
                        reason: UnknownReason::TagReadFailed,
                        coverage: TagCoverage::Failed,
                        ..
                    }
                )));
            }
            _ => {
                return Err(std::io::Error::other(
                    "failed override must finalize unknown before suppression",
                )
                .into());
            }
        }
    }
    Ok(())
}

#[test]
fn operational_owner_keeps_equal_precedence_conflict_visible() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "operational-conflict-svc")?;
    let first_owner = resource("aws::team::owner", "operational-conflict-a")?;
    let second_owner = resource("aws::team::owner", "operational-conflict-b")?;
    let nodes = [service.clone(), first_owner.clone(), second_owner.clone()];
    let canonical = consumer_graph(&nodes)?;
    let edges = [
        InheritanceEdge::new(
            service.clone(),
            first_owner.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            service.clone(),
            second_owner.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        ),
    ];
    let facts = [
        ServiceOwnerDirectoryFact::new(
            service.clone(),
            DirectoryScope::for_service(&service),
            DirectoryOwner::new(
                first_owner,
                OwnerId::parse("team-blue")?,
                SourceRef::parse("directory:operational-conflict-a")?,
            ),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        )?,
        ServiceOwnerDirectoryFact::new(
            service.clone(),
            DirectoryScope::for_service(&service),
            DirectoryOwner::new(
                second_owner,
                OwnerId::parse("team-green")?,
                SourceRef::parse("directory:operational-conflict-b")?,
            ),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        )?,
    ];
    let observed = observations(std::slice::from_ref(&service), &[TagCoverage::Complete])?;
    let direct = direct_queries(std::slice::from_ref(&service), &observed);
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let query = consumer_query(
        &service,
        ConsumerOptions::new(
            AccountClass::Dedicated,
            &allowed,
            &edges,
            &direct,
            &facts,
            None,
            &policy,
        ),
    );
    let view = InheritedOwnershipView::resolve(&canonical, &query)?;
    ensure_eq!(view.status(), InheritedOwnershipStatus::Conflicting);
    ensure!(view.owner().is_none());
    match view.operational_owner().explanation() {
        OwnerExplanation::Conflicting {
            candidates,
            reason,
            cycle,
            evidence,
        } => {
            ensure_eq!(reason, InheritanceConflictReason::EqualPrecedenceOwners);
            ensure_eq!(candidates.len(), 2);
            ensure!(cycle.is_none());
            ensure!(evidence.is_empty());
            ensure!(
                candidates
                    .iter()
                    .any(|candidate| candidate.owner().as_str() == "team-blue")
            );
            ensure!(
                candidates
                    .iter()
                    .any(|candidate| candidate.owner().as_str() == "team-green")
            );
        }
        _ => return Err(std::io::Error::other("equal ranks must conflict").into()),
    }
    Ok(())
}

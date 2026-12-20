use super::fixtures::{direct_queries, observations, policy, resource};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::inherited_ownership::{
    InheritedOwnershipError, InheritedOwnershipPublication, InheritedOwnershipQuery,
    InheritedOwnershipStatus, InheritedOwnershipView,
};
use inventory_assessment::ownership::u01::OwnershipPolicy;
use inventory_assessment::ownership::u02::{DirectOwnerQuery, OwnerId, SourceRef};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, DirectoryScope, InheritanceConflictReason, InheritanceEdge,
    InheritanceOutcome, InheritanceRelation, ServiceOwnerDirectoryFact, SharedAccountOptIn,
};
use inventory_core::inventory::{EdgeSource, ResourceKey, ScopeOutcome, TagCoverage};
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
        owner_resource.clone(),
        OwnerId::parse("team-blue")?,
        SourceRef::parse("directory:consumer")?,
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
        owner_resource.clone(),
        OwnerId::parse("team-green")?,
        SourceRef::parse("directory:consumer-shared")?,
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
    // Same evidence, no opt-in: the shared account must never publish an owner
    // and the previous publication must be gone.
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
        owner_resource.clone(),
        OwnerId::parse("team-green")?,
        SourceRef::parse("directory:consumer-recovery")?,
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
    // Adverse first: failed direct coverage on a shared account without opt-in.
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
    // Recovery on the same slot: complete coverage restores the honest owner.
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

use crate::maps::graph::{CanonicalGraph, SnapshotCoverage};
use crate::ownership::u01::OwnershipPolicy;
use crate::ownership::u02::{DirectOwnerQuery, OwnerId};
use crate::ownership::u03::{
    AccountClass, AllowedRelation, InheritanceEdge, InheritanceError, InheritanceOutcome,
    InheritanceQuery, ServiceOwnerDirectoryFact, SharedAccountOptIn, resolve_inherited_owner,
};
use inventory_core::inventory::{ResourceKey, ScopeOutcome};
use thiserror::Error;

/// Honest resolution states for an inherited-ownership publication.
/// `Unowned` is a conclusive dedicated-account negative;
/// `Unknown` keeps partial or missing evidence distinct from that negative;
/// `NotAssigned` is the shared-account adverse state and is never an owner;
/// `Conflicting` retains rejected evidence without publishing an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InheritedOwnershipStatus {
    Assigned,
    Unowned,
    NotAssigned,
    Unknown,
    Conflicting,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum InheritedOwnershipError {
    #[error(transparent)]
    Resolution(#[from] InheritanceError),
    #[error("ownership query references a resource outside the canonical graph: {0:?}")]
    ResourceOutsideGraph(ResourceKey),
    #[error("ownership query graph coverage {claimed:?} does not match graph coverage {actual:?}")]
    GraphCoverageMismatch {
        claimed: ScopeOutcome,
        actual: ScopeOutcome,
    },
}

/// Caller-assembled bounded ownership query for the canonical graph. Every
/// borrowed slice is validated to stay inside the graph before the engine
/// walks it, and the assembled query is returned with the same lifetimes the
/// caller provided.
pub struct InheritedOwnershipQuery<'a> {
    pub resource: &'a ResourceKey,
    pub account_class: AccountClass,
    pub allowed_relations: &'a [AllowedRelation],
    pub graph_coverage: ScopeOutcome,
    pub max_hops: u8,
    pub policy: &'a OwnershipPolicy,
    pub edges: &'a [InheritanceEdge],
    pub direct_owner_queries: &'a [DirectOwnerQuery<'a>],
    pub directory_facts: &'a [ServiceOwnerDirectoryFact],
    pub shared_opt_in: Option<&'a SharedAccountOptIn>,
}

impl<'a> InheritedOwnershipQuery<'a> {
    /// Bind the assembled query to the pure inheritance engine unchanged.
    /// The engine validates the query, including the hop bound, itself.
    pub(crate) fn engine_query(&self) -> InheritanceQuery<'a> {
        InheritanceQuery {
            resource: self.resource,
            account_class: self.account_class,
            allowed_relations: self.allowed_relations,
            graph_coverage: self.graph_coverage,
            max_hops: self.max_hops,
            policy: self.policy,
            edges: self.edges,
            direct_owner_queries: self.direct_owner_queries,
            directory_facts: self.directory_facts,
            shared_opt_in: self.shared_opt_in,
            application_groups: None,
        }
    }
}

/// The public consumption boundary for `resolve_inherited_owner`.
/// Every referenced resource is bound to the canonical graph before the
/// pure engine runs; the resulting outcome is preserved verbatim so the
/// caller observes the same hops, provenance and evidence the engine chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritedOwnershipView {
    outcome: InheritanceOutcome,
    status: InheritedOwnershipStatus,
}

impl InheritedOwnershipView {
    pub fn resolve(
        graph: &CanonicalGraph<'_>,
        query: &InheritedOwnershipQuery<'_>,
    ) -> Result<Self, InheritedOwnershipError> {
        let engine_query = query.engine_query();
        validate_query_resources(graph, &engine_query)?;
        let actual_coverage = graph_scope_outcome(graph.coverage());
        if query.graph_coverage != actual_coverage {
            return Err(InheritedOwnershipError::GraphCoverageMismatch {
                claimed: query.graph_coverage,
                actual: actual_coverage,
            });
        }
        let outcome = resolve_inherited_owner(&engine_query)?;
        Ok(Self {
            status: outcome_status(&outcome),
            outcome,
        })
    }

    pub fn outcome(&self) -> &InheritanceOutcome {
        &self.outcome
    }

    pub const fn status(&self) -> InheritedOwnershipStatus {
        self.status
    }

    /// The assigned owner, present only for the three owner outcomes.
    /// Unknown, Unowned, NotAssigned and Conflicting never expose one.
    pub fn owner(&self) -> Option<&OwnerId> {
        match &self.outcome {
            InheritanceOutcome::Owner { selected, .. }
            | InheritanceOutcome::Inherited { selected, .. } => Some(selected.owner()),
            InheritanceOutcome::InheritedServiceOwner { owner, .. } => Some(owner),
            InheritanceOutcome::Unowned { .. }
            | InheritanceOutcome::Unknown { .. }
            | InheritanceOutcome::NotAssigned { .. }
            | InheritanceOutcome::Conflicting { .. } => None,
        }
    }
}

fn graph_scope_outcome(coverage: SnapshotCoverage) -> ScopeOutcome {
    match coverage {
        SnapshotCoverage::Complete => ScopeOutcome::Complete,
        SnapshotCoverage::Partial => ScopeOutcome::Partial,
        SnapshotCoverage::Failed => ScopeOutcome::Failed,
        SnapshotCoverage::Unobserved => ScopeOutcome::Unobserved,
    }
}

fn outcome_status(outcome: &InheritanceOutcome) -> InheritedOwnershipStatus {
    match outcome {
        InheritanceOutcome::Owner { .. }
        | InheritanceOutcome::Inherited { .. }
        | InheritanceOutcome::InheritedServiceOwner { .. } => InheritedOwnershipStatus::Assigned,
        InheritanceOutcome::Unowned { .. } => InheritedOwnershipStatus::Unowned,
        InheritanceOutcome::NotAssigned { .. } => InheritedOwnershipStatus::NotAssigned,
        InheritanceOutcome::Conflicting { .. } => InheritedOwnershipStatus::Conflicting,
        InheritanceOutcome::Unknown { .. } => InheritedOwnershipStatus::Unknown,
    }
}

fn validate_query_resources(
    graph: &CanonicalGraph<'_>,
    query: &InheritanceQuery<'_>,
) -> Result<(), InheritedOwnershipError> {
    require_graph_node(graph, query.resource)?;
    for edge in query.edges {
        let (from, to) = edge.endpoints();
        require_graph_node(graph, from)?;
        require_graph_node(graph, to)?;
    }
    for direct in query.direct_owner_queries {
        require_graph_node(graph, direct.resource)?;
    }
    for fact in query.directory_facts {
        require_graph_node(graph, fact.service())?;
        require_graph_node(graph, fact.owner_resource())?;
    }
    Ok(())
}

fn require_graph_node(
    graph: &CanonicalGraph<'_>,
    resource: &ResourceKey,
) -> Result<(), InheritedOwnershipError> {
    if graph
        .nodes()
        .binary_search_by(|node| (*node).cmp(resource))
        .is_err()
    {
        return Err(InheritedOwnershipError::ResourceOutsideGraph(
            resource.clone(),
        ));
    }
    Ok(())
}

/// Single-slot publication for inherited ownership. Every replacement first
/// clears the previous view, so a rejected or adverse run can never leave a
/// stale owner or a partially updated publication behind.
#[derive(Debug, Default)]
pub struct InheritedOwnershipPublication {
    view: Option<InheritedOwnershipView>,
}

impl InheritedOwnershipPublication {
    pub fn replace(
        &mut self,
        graph: &CanonicalGraph<'_>,
        query: &InheritedOwnershipQuery<'_>,
    ) -> Result<(), InheritedOwnershipError> {
        self.view = None;
        self.view = Some(InheritedOwnershipView::resolve(graph, query)?);
        Ok(())
    }

    pub fn get(&self) -> Option<&InheritedOwnershipView> {
        self.view.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::graph::{SnapshotCoverage, SnapshotEvidence};
    use crate::ownership::u01::ConfiguredStrategy;
    use crate::ownership::u02::{SourceRef, TagKey, TagObservationRef};
    use crate::ownership::u03::{
        DirectoryScope, InheritanceEdge, InheritanceRelation, ServiceOwnerDirectoryFact,
        SharedAccountOptIn,
    };
    use inventory_core::inventory::{
        AccountId, EdgeSource, Kind, Region, ResourceId, ScopeOutcome, Tag, TagCoverage,
        TagObservation,
    };

    fn graph(nodes: &[ResourceKey]) -> CanonicalGraph<'_> {
        let input = SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes,
            edges: &[],
            evidence: &[],
        };
        CanonicalGraph::from_snapshot(&input).expect("sorted graph fixture must admit")
    }

    fn service_key(kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("111122223333").expect("fixture account"),
            region: Region::parse("us-east-1").expect("fixture region"),
            kind: Kind::parse(kind).expect("fixture kind"),
            id: ResourceId::parse(id).expect("fixture id"),
        }
    }

    fn policy() -> OwnershipPolicy {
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
            .map(|(rank, strategy)| ConfiguredStrategy {
                strategy: (*strategy).to_owned(),
                priority: u8::try_from(rank).expect("fixture rank"),
            })
            .collect::<Vec<_>>();
        OwnershipPolicy::parse(&entries, "owner").expect("fixture policy")
    }

    fn fact(service: &ResourceKey, owner_resource: &ResourceKey) -> ServiceOwnerDirectoryFact {
        ServiceOwnerDirectoryFact::new(
            service.clone(),
            DirectoryScope::for_service(service),
            owner_resource.clone(),
            OwnerId::parse("team-blue").expect("fixture owner"),
            SourceRef::parse("directory:consumer").expect("fixture source"),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        )
        .expect("fixture directory fact")
    }

    #[test]
    fn resolves_service_owner_and_maps_statuses() {
        let nodes = [
            service_key("aws::ecs::service", "svc"),
            service_key("aws::team::owner", "owner"),
        ];
        let canonical = graph(&nodes);
        let policy = policy();
        let edges = [InheritanceEdge::new(
            nodes[0].clone(),
            nodes[1].clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        )];
        let facts = [fact(&nodes[0], &nodes[1])];
        let allowed = [AllowedRelation::ServiceOwner];
        let observation =
            TagObservation::dedicated(nodes[0].clone(), TagCoverage::Complete, Vec::<Tag>::new())
                .expect("fixture observation");
        let direct = [DirectOwnerQuery {
            resource: &nodes[0],
            configured_owner_tag_keys: Box::new([]),
            explicit_override: None,
            tag_observation: Some(TagObservationRef::from(&observation)),
        }];
        let query = InheritedOwnershipQuery {
            resource: &nodes[0],
            account_class: AccountClass::Dedicated,
            allowed_relations: &allowed,
            graph_coverage: ScopeOutcome::Complete,
            max_hops: 1,
            policy: &policy,
            edges: &edges,
            direct_owner_queries: &direct,
            directory_facts: &facts,
            shared_opt_in: None,
        };
        let view = InheritedOwnershipView::resolve(&canonical, &query)
            .expect("complete dedicated evidence resolves");
        assert_eq!(view.status(), InheritedOwnershipStatus::Assigned);
        assert_eq!(view.owner().map(|owner| owner.as_str()), Some("team-blue"));
    }

    #[test]
    fn rejects_resources_outside_the_graph() {
        let nodes = [service_key("aws::ecs::service", "svc")];
        let canonical = graph(&nodes);
        let outside = service_key("aws::team::owner", "outside");
        let policy = policy();
        let edges: [InheritanceEdge; 0] = [];
        let direct: [DirectOwnerQuery; 0] = [];
        let query = InheritedOwnershipQuery {
            resource: &outside,
            account_class: AccountClass::Dedicated,
            allowed_relations: &[],
            graph_coverage: ScopeOutcome::Complete,
            max_hops: 0,
            policy: &policy,
            edges: &edges,
            direct_owner_queries: &direct,
            directory_facts: &[],
            shared_opt_in: None,
        };
        assert_eq!(
            InheritedOwnershipView::resolve(&canonical, &query),
            Err(InheritedOwnershipError::ResourceOutsideGraph(
                outside.clone()
            ))
        );
    }

    #[test]
    fn publication_never_keeps_stale_owner_across_rejection() {
        let service = service_key("aws::ecs::service", "shared-svc");
        let owner_resource = service_key("aws::team::owner", "shared-owner");
        let nodes = [service.clone(), owner_resource.clone()];
        let canonical = graph(&nodes);
        let policy = policy();
        let edges = [InheritanceEdge::new(
            service.clone(),
            owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        )];
        let facts = [fact(&service, &owner_resource)];
        let allowed = [AllowedRelation::ServiceOwner];
        let observation =
            TagObservation::dedicated(service.clone(), TagCoverage::Complete, Vec::<Tag>::new())
                .expect("fixture observation");
        let direct = [DirectOwnerQuery {
            resource: &service,
            configured_owner_tag_keys: vec![TagKey::parse("owner").expect("fixture tag key")]
                .into_boxed_slice(),
            explicit_override: None,
            tag_observation: Some(TagObservationRef::from(&observation)),
        }];
        let mut publication = InheritedOwnershipPublication::default();
        let opted_in = SharedAccountOptIn::new(
            service.clone(),
            DirectoryScope::for_service(&service),
            OwnerId::parse("team-blue").expect("fixture owner"),
            SourceRef::parse("shared-opt-in:approved").expect("fixture source"),
            ScopeOutcome::Complete,
        )
        .expect("fixture opt-in");
        let good = InheritedOwnershipQuery {
            resource: &service,
            account_class: AccountClass::Shared,
            allowed_relations: &allowed,
            graph_coverage: ScopeOutcome::Complete,
            max_hops: 1,
            policy: &policy,
            edges: &edges,
            direct_owner_queries: &direct,
            directory_facts: &facts,
            shared_opt_in: Some(&opted_in),
        };
        publication
            .replace(&canonical, &good)
            .expect("shared opt-in resolves");
        assert_eq!(
            publication.get().map(|view| view.status()),
            Some(InheritedOwnershipStatus::Assigned)
        );
        // Same evidence without the opt-in: shared account must never publish.
        let adverse = InheritedOwnershipQuery {
            resource: &service,
            account_class: AccountClass::Shared,
            allowed_relations: &allowed,
            graph_coverage: ScopeOutcome::Complete,
            max_hops: 1,
            policy: &policy,
            edges: &edges,
            direct_owner_queries: &direct,
            directory_facts: &facts,
            shared_opt_in: None,
        };
        publication
            .replace(&canonical, &adverse)
            .expect("shared non-opt-in is an outcome, not an error");
        assert_eq!(
            publication.get().map(|view| view.status()),
            Some(InheritedOwnershipStatus::NotAssigned)
        );
        assert!(publication.get().and_then(|view| view.owner()).is_none());
    }
}

#[path = "data/decision.rs"]
mod decision;
#[path = "data/decision_match.rs"]
mod decision_match;
#[cfg(kani)]
#[path = "data/proofs.rs"]
mod proofs;
#[path = "data/relation.rs"]
mod relation;
#[path = "data/topology.rs"]
mod topology;

use crate::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use crate::snapshot::s05::{
    Endpoint, EvidenceEdge, Reference, ReferenceOutcome, Resolution, ResolutionStatus,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataRelation {
    Access,
    Replication,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataTopology {
    Connected,
    Isolated,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataLinkResolution<'a> {
    Evidence(EvidenceEdge<'a>),
    Unresolved,
    Ambiguous(&'a [Endpoint<'a>]),
    UnverifiedClaim,
    VerifiedWithoutStandaloneEdge,
    Unsupported {
        evidence: Option<EvidenceEdge<'a>>,
        status: ResolutionStatus,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataLink<'a> {
    outcome: &'a ReferenceOutcome<'a>,
    relation: DataRelation,
    resolution: DataLinkResolution<'a>,
}

impl<'a> DataLink<'a> {
    pub fn source(&self) -> Endpoint<'a> {
        self.outcome.from()
    }

    pub fn target(&self) -> &Reference<'a> {
        self.outcome.target()
    }

    pub fn relation(&self) -> DataRelation {
        self.relation
    }

    pub fn relation_name(&self) -> &str {
        self.outcome.relation()
    }

    pub fn provenance(&self) -> inventory_core::inventory::EdgeSource {
        self.outcome.provenance()
    }

    pub fn evidence_keys(&self) -> &[&'a str] {
        self.outcome.evidence_keys()
    }

    pub fn resolution(&self) -> &DataLinkResolution<'a> {
        &self.resolution
    }

    pub fn resolution_status(&self) -> ResolutionStatus {
        self.outcome.resolution()
    }

    pub fn typed_edge(&self) -> Option<EvidenceEdge<'a>> {
        match &self.resolution {
            DataLinkResolution::Evidence(edge) => Some(*edge),
            DataLinkResolution::Unresolved
            | DataLinkResolution::Ambiguous(_)
            | DataLinkResolution::UnverifiedClaim
            | DataLinkResolution::VerifiedWithoutStandaloneEdge
            | DataLinkResolution::Unsupported { .. } => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DataView<'a> {
    coverage: SnapshotCoverage,
    stores: Vec<&'a ResourceKey>,
    links: Vec<DataLink<'a>>,
}

#[derive(Clone, Copy)]
struct ConfiguredDataRelation<'a> {
    plan: &'a inventory_core::catalog::runtime::RelationshipPlan,
    target_kind: &'a str,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectionError {
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error("data map allocation failed")]
    Allocation,
    #[error("store is not present in this data view")]
    StoreNotFound(ResourceKey),
    #[error("graph publication has no current graph")]
    GraphNotPublished,
}

impl<'a> DataView<'a> {
    pub fn from_snapshot(
        input: &SnapshotEvidence<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<Self, ProjectionError> {
        let graph = CanonicalGraph::from_snapshot(input)?;
        project_data(&graph, catalog)
    }

    pub fn from_graph(
        graph: &CanonicalGraph<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<Self, ProjectionError> {
        project_data(graph, catalog)
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    pub fn relationship_coverage(&self) -> SnapshotCoverage {
        self.coverage
    }
    pub fn relationships_complete(&self) -> bool {
        self.coverage == SnapshotCoverage::Complete
    }

    pub fn topology(&self, store: &ResourceKey) -> Result<DataTopology, ProjectionError> {
        if !self.stores.contains(&store) {
            return Err(ProjectionError::StoreNotFound(store.clone()));
        }
        let mut uncertain = self.coverage != SnapshotCoverage::Complete;
        for link in &self.links {
            let source_matches = endpoint_matches_key(link.source(), store);
            let edge = link.typed_edge();
            if source_matches && edge.is_some() {
                return Ok(DataTopology::Connected);
            }
            if source_matches {
                uncertain = true;
            }
            if edge.is_some_and(|edge| endpoint_matches_key(edge.to(), store)) {
                return Ok(DataTopology::Connected);
            }
            if decision_match::target_may_match(link.outcome, store) {
                uncertain = true;
            }
        }
        Ok(
            if topology::isolated_topology_admitted(
                self.coverage == SnapshotCoverage::Complete,
                uncertain,
            ) {
                DataTopology::Isolated
            } else {
                DataTopology::Unknown
            },
        )
    }

    pub fn stores(&self) -> &[&'a ResourceKey] {
        &self.stores
    }

    pub fn links(&self) -> &[DataLink<'a>] {
        &self.links
    }

    pub fn access_links(&self) -> impl Iterator<Item = &DataLink<'a>> {
        self.links
            .iter()
            .filter(|link| link.relation() == DataRelation::Access)
    }

    pub fn replication_links(&self) -> impl Iterator<Item = &DataLink<'a>> {
        self.links
            .iter()
            .filter(|link| link.relation() == DataRelation::Replication)
    }

    pub fn resolved_accesses(&self) -> impl Iterator<Item = EvidenceEdge<'a>> + '_ {
        self.access_links().filter_map(DataLink::typed_edge)
    }

    pub fn resolved_replications(&self) -> impl Iterator<Item = EvidenceEdge<'a>> + '_ {
        self.replication_links().filter_map(|link| {
            let edge = link.typed_edge()?;
            relation::project_replication_edge(
                edge.relation(),
                decision::is_data_store_kind(edge.from().kind()),
                decision::is_data_store_kind(edge.to().kind()),
                Some(edge),
            )
        })
    }
}

pub fn project_data<'a>(
    graph: &CanonicalGraph<'a>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<DataView<'a>, ProjectionError> {
    let configured = configured_data_relations(catalog)?;
    let store_count = graph
        .nodes()
        .iter()
        .filter(|node| decision::is_data_store_kind(node.kind.as_str()))
        .count();
    let link_count = graph
        .edges()
        .iter()
        .filter_map(|edge| relation_for(edge, &configured))
        .count();
    let mut stores = Vec::new();
    stores
        .try_reserve_exact(store_count)
        .map_err(|_| ProjectionError::Allocation)?;
    stores.extend(
        graph
            .nodes()
            .iter()
            .copied()
            .filter(|node| decision::is_data_store_kind(node.kind.as_str())),
    );
    let mut links = Vec::new();
    links
        .try_reserve_exact(link_count)
        .map_err(|_| ProjectionError::Allocation)?;
    for outcome in graph.edges().iter().copied() {
        let Some(relation) = relation_for(outcome, &configured) else {
            continue;
        };
        links.push(DataLink {
            outcome,
            relation,
            resolution: link_resolution(outcome, relation),
        });
    }
    Ok(DataView {
        coverage: graph.coverage(),
        stores,
        links,
    })
}

fn endpoint_matches_key(endpoint: Endpoint<'_>, key: &ResourceKey) -> bool {
    endpoint.account() == key.account.as_str()
        && endpoint.region() == key.region.as_str()
        && endpoint.kind() == key.kind.as_str()
        && endpoint.id() == key.id.as_str()
}

fn configured_data_relations<'catalog>(
    catalog: &'catalog RuntimeCatalog<'_>,
) -> Result<Vec<ConfiguredDataRelation<'catalog>>, ProjectionError> {
    let capacity = catalog
        .relationships()
        .iter()
        .try_fold(0_usize, |count, plan| {
            count.checked_add(plan.target_kinds.len())
        })
        .ok_or(ProjectionError::Allocation)?;
    let mut configured = Vec::new();
    configured
        .try_reserve_exact(capacity)
        .map_err(|_| ProjectionError::Allocation)?;
    for plan in catalog.relationships() {
        for target_kind in plan.target_kinds.iter() {
            configured.push(ConfiguredDataRelation {
                plan,
                target_kind: target_kind.as_str(),
            });
        }
    }
    configured.sort_unstable_by(configured_relation_order);
    Ok(configured)
}

fn configured_relation_order(
    left: &ConfiguredDataRelation<'_>,
    right: &ConfiguredDataRelation<'_>,
) -> std::cmp::Ordering {
    (
        left.plan.source_kind.as_str(),
        left.plan.relation.as_str(),
        left.target_kind,
    )
        .cmp(&(
            right.plan.source_kind.as_str(),
            right.plan.relation.as_str(),
            right.target_kind,
        ))
}

fn relation_for(
    outcome: &ReferenceOutcome<'_>,
    configured: &[ConfiguredDataRelation<'_>],
) -> Option<DataRelation> {
    match outcome.claimed_resolution() {
        Resolution::Resolved(target) => {
            relation_for_kinds(outcome, configured, std::iter::once(target.kind()))
        }
        Resolution::Ambiguous(candidates) => relation_for_kinds(
            outcome,
            configured,
            candidates.iter().map(|target| target.kind()),
        ),
        Resolution::Unresolved => relation_for_kinds(
            outcome,
            configured,
            outcome.target().candidate_kinds().iter().copied(),
        ),
    }
}

fn relation_for_kinds<'a>(
    outcome: &ReferenceOutcome<'_>,
    configured: &[ConfiguredDataRelation<'_>],
    target_kinds: impl Iterator<Item = &'a str>,
) -> Option<DataRelation> {
    let source_kind = outcome.from().kind();
    let relation_name = outcome.relation();
    let source_store = decision::is_data_store_kind(source_kind);
    let plans = configured_source_relation(configured, source_kind, relation_name);
    let mut selected = None;
    for target_kind in target_kinds {
        let target_store = decision::is_data_store_kind(target_kind);
        let classification =
            relation::classify_data_relation(relation_name, source_store, target_store);
        let current = match classification {
            relation::ACCESS_RELATION => DataRelation::Access,
            relation::REPLICATION_RELATION => DataRelation::Replication,
            relation::UNSUPPORTED_RELATION => DataRelation::Unsupported,
            0 if source_store || target_store => DataRelation::Unsupported,
            0 => continue,
            _ => DataRelation::Unsupported,
        };
        if selected.is_some_and(|prior| prior != current) {
            return Some(DataRelation::Unsupported);
        }
        if !plans.is_empty() && !configured_target_relation(plans, outcome, target_kind) {
            return Some(DataRelation::Unsupported);
        }
        selected = Some(current);
    }
    selected
}

fn configured_source_relation<'a>(
    configured: &'a [ConfiguredDataRelation<'a>],
    source_kind: &str,
    relation: &str,
) -> &'a [ConfiguredDataRelation<'a>] {
    let key = (source_kind, relation);
    let start = configured
        .partition_point(|row| (row.plan.source_kind.as_str(), row.plan.relation.as_str()) < key);
    let end = configured
        .partition_point(|row| (row.plan.source_kind.as_str(), row.plan.relation.as_str()) <= key);
    match configured.get(start..end) {
        Some(rows) => rows,
        None => &[],
    }
}

fn configured_target_relation(
    plans: &[ConfiguredDataRelation<'_>],
    outcome: &ReferenceOutcome<'_>,
    target_kind: &str,
) -> bool {
    plans
        .iter()
        .any(|row| row.target_kind == target_kind && configured_plan_matches(row.plan, outcome))
}

fn configured_plan_matches(
    plan: &inventory_core::catalog::runtime::RelationshipPlan,
    outcome: &ReferenceOutcome<'_>,
) -> bool {
    configured_reference_matches(plan, outcome)
        && configured_owner_scope(plan, outcome)
        && match outcome.claimed_resolution() {
            Resolution::Resolved(endpoint) => configured_endpoint_matches(*endpoint, plan, outcome),
            Resolution::Ambiguous(candidates) => {
                !candidates.is_empty()
                    && candidates
                        .iter()
                        .all(|endpoint| configured_endpoint_matches(*endpoint, plan, outcome))
            }
            Resolution::Unresolved => true,
        }
}

fn configured_reference_matches(
    plan: &inventory_core::catalog::runtime::RelationshipPlan,
    outcome: &ReferenceOutcome<'_>,
) -> bool {
    use inventory_core::catalog::runtime::RelationSource;
    let source = outcome.from();
    let target = outcome.target();
    let path_matches = plan
        .target_path
        .iter()
        .map(|field| field.value())
        .eq(target.path().iter().copied());
    let kinds_match = target
        .candidate_kinds()
        .iter()
        .copied()
        .eq(plan.target_kinds.iter().map(|kind| kind.as_str()));
    let components_match =
        plan.components
            .iter()
            .zip(target.components())
            .all(|(expected, actual)| {
                expected.target_mode == actual.mode()
                    && expected
                        .target_path
                        .iter()
                        .map(|field| field.value())
                        .eq(actual.path().iter().copied())
            });
    source.kind() == plan.source_kind.as_str()
        && outcome.relation() == plan.relation.as_str()
        && outcome.provenance() == plan.edge_source
        && target.mode() == plan.target_mode
        && path_matches
        && kinds_match
        && plan.source == RelationSource::Parent
        && plan.source_path.is_empty()
        && plan.guard.is_none()
        && plan.components.is_empty()
        && target.kind() == plan.target_kind.as_str()
        && target.components().is_empty()
        && components_match
}

fn configured_owner_scope(
    plan: &inventory_core::catalog::runtime::RelationshipPlan,
    outcome: &ReferenceOutcome<'_>,
) -> bool {
    use inventory_core::catalog::runtime::{ReferenceOwnerRule, RelationScope};
    let source = outcome.from();
    let target = outcome.target();
    let owner_matches = match &plan.owner {
        ReferenceOwnerRule::ExecutionAccount => target.account() == source.account(),
        ReferenceOwnerRule::Arn(owner) => source
            .resource_key()
            .ok()
            .filter(|source_key| {
                source_partition_matches(source, owner.partition.as_str(), source_key)
            })
            .and_then(|source_key| owner.owner(target.value(), &source_key.region).ok())
            .is_some_and(|(account, _)| account.as_str() == target.account()),
    };
    if !owner_matches {
        return false;
    }
    match (&plan.owner, plan.scope) {
        (ReferenceOwnerRule::ExecutionAccount, RelationScope::AccountRegion) => {
            target.region() == source.region()
                && execution_arn_matches(source, target.region(), target.value())
        }
        (ReferenceOwnerRule::ExecutionAccount, RelationScope::Account) => {
            target.region() == "global"
                && execution_arn_matches(source, target.region(), target.value())
        }
        (ReferenceOwnerRule::ExecutionAccount, RelationScope::HomeRegion) => {
            target.region() == source.region()
                && source.region() != "global"
                && execution_arn_matches(source, target.region(), target.value())
        }
        (ReferenceOwnerRule::ExecutionAccount, RelationScope::ArnRegion) => {
            target_arn_region_matches(source, target.region(), target.value())
        }
        (ReferenceOwnerRule::Arn(owner), _) => source
            .resource_key()
            .ok()
            .filter(|source_key| {
                source_partition_matches(source, owner.partition.as_str(), source_key)
            })
            .and_then(|source_key| owner.owner(target.value(), &source_key.region).ok())
            .is_some_and(|(account, region)| {
                account.as_str() == target.account() && region.as_str() == target.region()
            }),
    }
}

fn source_partition_matches(
    source: Endpoint<'_>,
    partition: &str,
    source_key: &ResourceKey,
) -> bool {
    !source.id().starts_with("arn:")
        || (execution_arn_matches(source, source.region(), source.id())
            && source.id().split(':').nth(1) == Some(partition)
            && source_key.region.as_str() == source.region())
}

fn execution_arn_matches(source: Endpoint<'_>, region: &str, value: &str) -> bool {
    if !value.starts_with("arn:") {
        return true;
    }
    if value.len() > 4096 || !value.is_ascii() {
        return false;
    }
    let mut parts = value.splitn(6, ':');
    if parts.next() != Some("arn") {
        return false;
    }
    let Some(partition @ ("aws" | "aws-cn" | "aws-us-gov")) = parts.next() else {
        return false;
    };
    if source.id().starts_with("arn:") && source.id().split(':').nth(1) != Some(partition) {
        return false;
    }
    let Some(service) = parts.next() else {
        return false;
    };
    if service.is_empty()
        || !service
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return false;
    }
    let expected_region = if region == "global" { "" } else { region };
    let Some(arn_region) = parts.next() else {
        return false;
    };
    if !arn_region.is_empty() && arn_region != expected_region {
        return false;
    }
    let Some(account) = parts.next() else {
        return false;
    };
    if !account.is_empty() && account != source.account() {
        return false;
    }
    parts.next().is_some_and(|resource| {
        !resource.is_empty()
            && !resource.bytes().any(|byte| {
                byte.is_ascii_control() || byte.is_ascii_whitespace() || matches!(byte, b'*' | b'?')
            })
    })
}

fn target_arn_region_matches(source: Endpoint<'_>, region: &str, value: &str) -> bool {
    if !value.starts_with("arn:") || !execution_arn_matches(source, region, value) {
        return false;
    }
    let Some(arn_region) = value.split(':').nth(3) else {
        return false;
    };
    inventory_core::inventory::RegionId::is_valid(arn_region) && arn_region == region
}

fn configured_endpoint_matches(
    endpoint: Endpoint<'_>,
    plan: &inventory_core::catalog::runtime::RelationshipPlan,
    outcome: &ReferenceOutcome<'_>,
) -> bool {
    let target = outcome.target();
    let kind_matches = target.candidate_kinds().contains(&endpoint.kind())
        && (plan.source == inventory_core::catalog::runtime::RelationSource::Parent
            || plan.target_kind.as_str() == target.kind());
    kind_matches && endpoint.account() == target.account() && endpoint.region() == target.region()
}

fn link_resolution<'a>(
    outcome: &'a ReferenceOutcome<'a>,
    relation: DataRelation,
) -> DataLinkResolution<'a> {
    if relation == DataRelation::Unsupported {
        return DataLinkResolution::Unsupported {
            evidence: outcome.edge(),
            status: outcome.resolution(),
        };
    }
    let edge = outcome.edge();
    let source_store = decision::is_data_store_kind(outcome.from().kind());
    let target_store = edge.is_some_and(|edge| decision::is_data_store_kind(edge.to().kind()));
    if relation::observed_data_edge_admitted(
        outcome.relation(),
        source_store,
        target_store,
        edge.is_some(),
    ) && let Some(edge) = edge
    {
        return DataLinkResolution::Evidence(edge);
    }
    match outcome.resolution() {
        ResolutionStatus::Unresolved => DataLinkResolution::Unresolved,
        ResolutionStatus::VerifiedAmbiguous => match outcome.claimed_resolution() {
            Resolution::Ambiguous(candidates) => DataLinkResolution::Ambiguous(candidates),
            Resolution::Resolved(_) | Resolution::Unresolved => {
                DataLinkResolution::VerifiedWithoutStandaloneEdge
            }
        },
        ResolutionStatus::VerifiedResolved => DataLinkResolution::VerifiedWithoutStandaloneEdge,
        ResolutionStatus::UnverifiedClaim => DataLinkResolution::UnverifiedClaim,
    }
}

#[derive(Debug, Default)]
pub struct DataPublication<'a> {
    view: Option<DataView<'a>>,
}

impl<'a> DataPublication<'a> {
    pub fn replace_graph_publication(
        &mut self,
        publication: &GraphPublication<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), ProjectionError> {
        self.view = None;
        let graph = publication
            .get()
            .ok_or(ProjectionError::GraphNotPublished)?;
        self.view = Some(DataView::from_graph(graph, catalog)?);
        Ok(())
    }

    pub fn topology(&self, store: &ResourceKey) -> Result<Option<DataTopology>, ProjectionError> {
        self.view
            .as_ref()
            .map(|view| view.topology(store))
            .transpose()
    }

    pub fn replace(
        &mut self,
        input: &SnapshotEvidence<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), ProjectionError> {
        self.view = None;
        self.view = Some(DataView::from_snapshot(input, catalog)?);
        Ok(())
    }

    pub fn replace_graph(
        &mut self,
        graph: &CanonicalGraph<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), ProjectionError> {
        self.view = None;
        self.view = Some(DataView::from_graph(graph, catalog)?);
        Ok(())
    }

    pub fn get(&self) -> Option<&DataView<'a>> {
        self.view.as_ref()
    }
}

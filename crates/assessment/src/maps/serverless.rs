#[path = "serverless/decision.rs"]
mod decision;

use crate::evidence::edge::{EdgeIndex, EdgeIndexError, NeighborhoodAssessment};
use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{
    Endpoint, EvidenceEdge, ReferenceOutcome, Resolution, ResolutionStatus,
};
use crate::snapshot::s18::{CompleteInventory, SnapshotError};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::ResourceKey;
const EVENT_SOURCE_MAPPING_KIND: &str = "AWS::Lambda::EventSourceMapping";

pub use decision::{
    ALIAS_KIND, FUNCTION_KIND, TriggerState, VERSION_KIND, incoming_reference_admitted,
};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ServerlessError {
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error("duplicate relationship outcome")]
    DuplicateOutcome,
    #[error("serverless relationship index failed: {0}")]
    Index(#[from] EdgeIndexError),
    #[error("resource is not a canonical Lambda function")]
    NotFunction,
    #[error("resource is not a Lambda invocation target")]
    NotInvocationTarget,
    #[error("Lambda function identity is absent from the canonical snapshot")]
    FunctionAbsent,
    #[error("duplicate trigger coverage for a Lambda function")]
    DuplicateTriggerCoverage,
    #[error("complete inventory does not match the runtime catalog")]
    InventoryCatalogMismatch,
    #[error(transparent)]
    Inventory(#[from] SnapshotError),
    #[error("serverless trigger coverage allocation failed")]
    Allocation,
    #[error("trigger coverage names a non-invocation target or absent resource")]
    InvalidTriggerCoverage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriggerCoverageEvidence<'a> {
    function: crate::snapshot::s05::Endpoint<'a>,
    coverage: SnapshotCoverage,
}

impl<'a> TriggerCoverageEvidence<'a> {
    pub fn new(function: crate::snapshot::s05::Endpoint<'a>, coverage: SnapshotCoverage) -> Self {
        Self { function, coverage }
    }

    pub fn function(&self) -> crate::snapshot::s05::Endpoint<'a> {
        self.function
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }
}

#[derive(Debug)]
pub struct ServerlessView<'a, 'scope> {
    graph: CanonicalGraph<'a>,
    relationships: EdgeIndex<'a, 'a, 'scope>,
    trigger_coverage: Vec<TriggerCoverageEvidence<'a>>,
}

impl PartialEq for ServerlessView<'_, '_> {
    fn eq(&self, other: &Self) -> bool {
        self.graph == other.graph
    }
}

#[derive(Debug)]
pub struct FunctionTopology<'view, 'data, 'scope> {
    function: Endpoint<'data>,
    edges: &'view [&'data ReferenceOutcome<'data>],
    pub neighborhood: NeighborhoodAssessment<'view, 'data, 'data, 'scope>,
    pub trigger_state: TriggerState,
}

impl<'view, 'data, 'scope> FunctionTopology<'view, 'data, 'scope> {
    pub fn function(&self) -> crate::snapshot::s05::Endpoint<'data> {
        self.function
    }

    pub fn trigger_evidence(&self) -> impl Iterator<Item = &'data ReferenceOutcome<'data>> + '_ {
        self.edges.iter().copied().filter(move |edge| {
            decision::is_trigger_relation(edge.relation())
                && trigger_target_matches(edge, self.function)
        })
    }

    pub fn event_source_evidence(
        &self,
    ) -> impl Iterator<Item = &'data ReferenceOutcome<'data>> + '_ {
        self.edges.iter().copied().filter(move |edge| {
            edge.from().kind() == EVENT_SOURCE_MAPPING_KIND
                && edge.relation() == "CONSUMES_FROM"
                && self.mapping_has_trigger(edge.from(), false)
        })
    }

    pub fn resolved_event_sources(&self) -> impl Iterator<Item = EvidenceEdge<'data>> + '_ {
        self.event_source_evidence().filter_map(|edge| {
            let Resolution::Resolved(_) = edge.claimed_resolution() else {
                return None;
            };
            (self.mapping_has_trigger(edge.from(), true)
                && edge.resolution() == ResolutionStatus::VerifiedResolved)
                .then(|| edge.edge())
                .flatten()
        })
    }

    pub fn resolved_triggers(&self) -> impl Iterator<Item = EvidenceEdge<'data>> + '_ {
        self.trigger_evidence().filter_map(|edge| {
            let Resolution::Resolved(target) = edge.claimed_resolution() else {
                return None;
            };
            (target == &self.function
                && decision::resolved_function_trigger_admitted(edge.relation(), target.kind())
                && edge.resolution() == ResolutionStatus::VerifiedResolved)
                .then(|| edge.edge())
                .flatten()
        })
    }

    pub fn downstream_evidence(&self) -> impl Iterator<Item = &'data ReferenceOutcome<'data>> + '_ {
        self.edges.iter().copied().filter(move |edge| {
            edge.from() == self.function && decision::is_downstream_relation(edge.relation())
        })
    }

    pub fn resolved_targets(&self) -> impl Iterator<Item = EvidenceEdge<'data>> + '_ {
        self.downstream_evidence().filter_map(|edge| {
            let Resolution::Resolved(_) = edge.claimed_resolution() else {
                return None;
            };
            (edge.resolution() == ResolutionStatus::VerifiedResolved)
                .then(|| edge.edge())
                .flatten()
        })
    }

    pub fn topology_evidence(&self) -> impl Iterator<Item = &'data ReferenceOutcome<'data>> + '_ {
        self.trigger_evidence()
            .chain(self.event_source_evidence())
            .chain(self.downstream_evidence())
    }

    fn mapping_has_trigger(&self, mapping: Endpoint<'data>, verified_only: bool) -> bool {
        let start = self.edges.partition_point(|edge| edge.from() < mapping);
        let end = self.edges.partition_point(|edge| edge.from() <= mapping);
        self.edges.get(start..end).is_some_and(|edges| {
            edges.iter().copied().any(|edge| {
                decision::is_trigger_relation(edge.relation())
                    && trigger_target_matches(edge, self.function)
                    && (!verified_only
                        || matches!(edge.claimed_resolution(), Resolution::Resolved(target) if *target == self.function)
                            && edge.resolution() == ResolutionStatus::VerifiedResolved)
            })
        })
    }
}

impl ServerlessView<'static, 'static> {
    pub fn from_snapshot<'data>(
        input: &SnapshotEvidence<'data>,
    ) -> Result<ServerlessView<'data, 'data>, ServerlessError> {
        ServerlessView::from_evidence(input, &[], &[])
    }
}

impl<'data> ServerlessView<'data, 'data> {
    pub fn from_inventory(
        catalog: &RuntimeCatalog<'_>,
        inventory: &'data CompleteInventory<'data>,
    ) -> Result<ServerlessView<'data, 'data>, ServerlessError> {
        if !inventory.catalog_matches(catalog) {
            return Err(ServerlessError::InventoryCatalogMismatch);
        }
        let references = inventory.active_reference_section()?;
        let nodes = inventory.live_resource_keys();
        let coverage = persisted_trigger_coverage(catalog, inventory, nodes)?;
        let input = SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes,
            edges: references.entries(),
            evidence: &[],
        };
        Self::from_owned_evidence(&input, coverage, &[])
    }
}

impl<'a, 'scope> ServerlessView<'a, 'scope> {
    pub fn from_snapshot_with_trigger_coverage(
        input: &SnapshotEvidence<'a>,
        trigger_coverage: &'scope [TriggerCoverageEvidence<'a>],
    ) -> Result<Self, ServerlessError> {
        Self::from_evidence(input, trigger_coverage, &[])
    }
}

impl<'a, 'scope> ServerlessView<'a, 'scope> {
    pub fn from_evidence(
        input: &SnapshotEvidence<'a>,
        trigger_coverage: &'scope [TriggerCoverageEvidence<'a>],
        scopes: &'scope [crate::evidence::edge::ScopeEvidence<'scope, 'a>],
    ) -> Result<Self, ServerlessError> {
        let mut owned_coverage = Vec::new();
        owned_coverage
            .try_reserve_exact(trigger_coverage.len())
            .map_err(|_| ServerlessError::Allocation)?;
        owned_coverage.extend_from_slice(trigger_coverage);
        Self::from_owned_evidence(input, owned_coverage, scopes)
    }

    fn from_owned_evidence(
        input: &SnapshotEvidence<'a>,
        trigger_coverage: Vec<TriggerCoverageEvidence<'a>>,
        scopes: &'scope [crate::evidence::edge::ScopeEvidence<'scope, 'a>],
    ) -> Result<Self, ServerlessError> {
        let graph = CanonicalGraph::from_snapshot(input)?;
        reject_duplicate_outcomes(graph.edges())?;
        validate_trigger_coverage(graph.nodes(), &trigger_coverage)?;
        let relationships =
            EdgeIndex::build_from_borrowed_outcomes(graph.edges().iter().copied(), scopes)?;
        Ok(Self {
            graph,
            relationships,
            trigger_coverage,
        })
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.graph.coverage()
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        self.graph.nodes()
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        self.graph.edges()
    }

    pub fn evidence(&self) -> &[&'a crate::evidence::fact::Finding] {
        self.graph.evidence()
    }

    pub fn functions(&self) -> impl Iterator<Item = &'a ResourceKey> + '_ {
        self.graph
            .nodes()
            .iter()
            .copied()
            .filter(|resource| decision::is_function_kind(resource.kind.as_str()))
    }

    pub fn invocation_targets(&self) -> impl Iterator<Item = &'a ResourceKey> + '_ {
        self.graph
            .nodes()
            .iter()
            .copied()
            .filter(|resource| decision::is_lambda_invocation_kind(resource.kind.as_str()))
    }

    pub fn function_assessment(
        &self,
        function: &ResourceKey,
    ) -> Result<NeighborhoodAssessment<'_, 'a, 'a, 'scope>, ServerlessError> {
        if !decision::is_function_kind(function.kind.as_str()) {
            return Err(ServerlessError::NotFunction);
        }
        let canonical = self
            .functions()
            .find(|candidate| *candidate == function)
            .ok_or(ServerlessError::FunctionAbsent)?;
        let endpoint = endpoint_for_key(canonical)?;
        Ok(self.relationships.assess(endpoint))
    }

    pub fn function_topology(
        &self,
        function: &ResourceKey,
    ) -> Result<FunctionTopology<'_, 'a, 'scope>, ServerlessError> {
        if !decision::is_lambda_invocation_kind(function.kind.as_str()) {
            return Err(ServerlessError::NotInvocationTarget);
        }
        let canonical = self
            .nodes()
            .iter()
            .copied()
            .find(|node| *node == function)
            .ok_or(ServerlessError::FunctionAbsent)?;
        let endpoint = endpoint_for_key(canonical)?;
        let neighborhood = self.relationships.assess(endpoint);
        let trigger_state = self.trigger_state_for(endpoint);
        Ok(FunctionTopology {
            function: endpoint,
            edges: self.graph.edges(),
            neighborhood,
            trigger_state,
        })
    }

    pub fn incoming_function_relationships(
        &self,
    ) -> impl Iterator<Item = &'a ReferenceOutcome<'a>> + '_ {
        self.edges().iter().copied().filter(|edge| {
            decision::incoming_reference_admitted(
                edge.relation(),
                edge.target().kind(),
                edge.target().candidate_kinds(),
            )
        })
    }

    pub fn resolved_incoming_function_relationships(
        &self,
    ) -> impl Iterator<Item = EvidenceEdge<'a>> + '_ {
        self.incoming_function_relationships().filter_map(|edge| {
            let Resolution::Resolved(target) = edge.claimed_resolution() else {
                return None;
            };
            (decision::is_lambda_invocation_kind(target.kind())
                && edge.resolution() == ResolutionStatus::VerifiedResolved)
                .then(|| edge.edge())
                .flatten()
        })
    }

    pub fn trigger_evidence(&self) -> impl Iterator<Item = &'a ReferenceOutcome<'a>> + '_ {
        self.edges()
            .iter()
            .copied()
            .filter(|edge| decision::is_trigger_relation(edge.relation()))
    }

    pub fn resolved_triggers(&self) -> impl Iterator<Item = EvidenceEdge<'a>> + '_ {
        self.trigger_evidence().filter_map(|edge| {
            let Resolution::Resolved(target) = edge.claimed_resolution() else {
                return None;
            };
            (decision::resolved_function_trigger_admitted(edge.relation(), target.kind())
                && edge.resolution() == ResolutionStatus::VerifiedResolved)
                .then(|| edge.edge())
                .flatten()
        })
    }

    pub fn downstream_evidence(&self) -> impl Iterator<Item = &'a ReferenceOutcome<'a>> + '_ {
        self.edges().iter().copied().filter(|edge| {
            decision::downstream_relationship_admitted(
                decision::is_lambda_invocation_kind(edge.from().kind()),
                edge.relation(),
            )
        })
    }

    pub fn resolved_targets(&self) -> impl Iterator<Item = EvidenceEdge<'a>> + '_ {
        self.downstream_evidence().filter_map(|edge| {
            let Resolution::Resolved(_) = edge.claimed_resolution() else {
                return None;
            };
            (edge.resolution() == ResolutionStatus::VerifiedResolved)
                .then(|| edge.edge())
                .flatten()
        })
    }

    pub fn trigger_state(&self, function: &ResourceKey) -> Result<TriggerState, ServerlessError> {
        if !decision::is_lambda_invocation_kind(function.kind.as_str()) {
            return Err(ServerlessError::NotInvocationTarget);
        }
        let endpoint = endpoint_for_key(function)?;
        if !self
            .nodes()
            .iter()
            .any(|node| endpoint_matches_key(endpoint, node))
        {
            return Err(ServerlessError::FunctionAbsent);
        }
        Ok(self.trigger_state_for(endpoint))
    }

    fn trigger_state_for(&self, endpoint: crate::snapshot::s05::Endpoint<'_>) -> TriggerState {
        let (observed, uncertain) =
            self.edges()
                .iter()
                .copied()
                .fold((false, false), |(observed, uncertain), edge| {
                    if !decision::is_trigger_relation(edge.relation())
                        || !trigger_target_matches(edge, endpoint)
                    {
                        return (observed, uncertain);
                    }
                    let next = trigger_target_state(edge, endpoint);
                    (observed || next.0, uncertain || next.1)
                });
        let complete = self.trigger_coverage.iter().any(|scope| {
            scope.function == endpoint && scope.coverage == SnapshotCoverage::Complete
        });
        decision::trigger_state_from_evidence(complete, observed, uncertain)
    }
}

fn persisted_trigger_coverage<'a>(
    catalog: &RuntimeCatalog<'_>,
    inventory: &'a CompleteInventory<'a>,
    nodes: &'a [ResourceKey],
) -> Result<Vec<TriggerCoverageEvidence<'a>>, ServerlessError> {
    let mut coverage = Vec::new();
    coverage
        .try_reserve_exact(nodes.len())
        .map_err(|_| ServerlessError::Allocation)?;
    for key in nodes {
        if decision::is_lambda_invocation_kind(key.kind.as_str())
            && inventory.has_complete_trigger_enumeration(catalog, key)
        {
            coverage.push(TriggerCoverageEvidence::new(
                endpoint_for_key(key)?,
                SnapshotCoverage::Complete,
            ));
        }
    }
    Ok(coverage)
}

fn endpoint_for_key(
    key: &ResourceKey,
) -> Result<crate::snapshot::s05::Endpoint<'_>, ServerlessError> {
    crate::snapshot::s05::Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
    .map_err(|_| GraphError::InvalidEndpoint.into())
}

fn reject_duplicate_outcomes(edges: &[&ReferenceOutcome<'_>]) -> Result<(), ServerlessError> {
    if edges
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
    {
        Err(ServerlessError::DuplicateOutcome)
    } else {
        Ok(())
    }
}

fn validate_trigger_coverage(
    nodes: &[&ResourceKey],
    scopes: &[TriggerCoverageEvidence<'_>],
) -> Result<(), ServerlessError> {
    for (index, scope) in scopes.iter().enumerate() {
        if !decision::is_lambda_invocation_kind(scope.function.kind())
            || !nodes
                .iter()
                .any(|node| endpoint_matches_key(scope.function, node))
        {
            return Err(ServerlessError::InvalidTriggerCoverage);
        }
        if scopes.get(..index).is_some_and(|previous| {
            previous
                .iter()
                .any(|candidate| candidate.function == scope.function)
        }) {
            return Err(ServerlessError::DuplicateTriggerCoverage);
        }
    }
    Ok(())
}

fn endpoint_matches_key(endpoint: crate::snapshot::s05::Endpoint<'_>, key: &ResourceKey) -> bool {
    endpoint.account() == key.account.as_str()
        && endpoint.region() == key.region.as_str()
        && endpoint.kind() == key.kind.as_str()
        && endpoint.id() == key.id.as_str()
}

fn trigger_target_matches(
    edge: &ReferenceOutcome<'_>,
    function: crate::snapshot::s05::Endpoint<'_>,
) -> bool {
    match edge.claimed_resolution() {
        Resolution::Resolved(target) => target == &function,
        Resolution::Ambiguous(candidates) => candidates.contains(&function),
        Resolution::Unresolved => unresolved_reference_matches(edge, function),
    }
}

fn unresolved_reference_matches(
    edge: &ReferenceOutcome<'_>,
    function: crate::snapshot::s05::Endpoint<'_>,
) -> bool {
    let target = edge.target();
    let account_matches = target.account() == function.account();
    let region_matches = target.region() == function.region();
    let kind_matches =
        target.kind() == function.kind() || target.candidate_kinds().contains(&function.kind());
    let no_invocation_candidates = !target
        .candidate_kinds()
        .iter()
        .any(|kind| decision::is_lambda_invocation_kind(kind));
    let id_matches = target.value() == function.id()
        || no_invocation_candidates
            && function
                .id()
                .split_once(':')
                .is_some_and(|(name, _)| name == target.value());
    decision::unresolved_reference_may_match(
        account_matches,
        region_matches,
        decision::is_lambda_invocation_kind(function.kind()),
        kind_matches,
        id_matches,
        no_invocation_candidates,
    )
}

fn trigger_target_state(
    edge: &ReferenceOutcome<'_>,
    endpoint: crate::snapshot::s05::Endpoint<'_>,
) -> (bool, bool) {
    match edge.claimed_resolution() {
        Resolution::Resolved(target) if *target == endpoint => (
            edge.resolution() == ResolutionStatus::VerifiedResolved,
            edge.resolution() != ResolutionStatus::VerifiedResolved,
        ),
        Resolution::Ambiguous(candidates) if candidates.contains(&endpoint) => (false, true),
        Resolution::Unresolved if unresolved_reference_matches(edge, endpoint) => (false, true),
        _ => (false, false),
    }
}

#[derive(Debug, Default)]
pub struct ServerlessPublication<'a> {
    view: Option<ServerlessView<'a, 'a>>,
}

impl<'a> ServerlessPublication<'a> {
    pub fn replace(&mut self, input: &SnapshotEvidence<'a>) -> Result<(), ServerlessError> {
        self.replace_with_evidence(input, &[], &[])
    }

    pub fn replace_with_evidence(
        &mut self,
        input: &SnapshotEvidence<'a>,
        trigger_coverage: &'a [TriggerCoverageEvidence<'a>],
        scopes: &'a [crate::evidence::edge::ScopeEvidence<'a, 'a>],
    ) -> Result<(), ServerlessError> {
        self.view = None;
        self.view = Some(ServerlessView::from_evidence(
            input,
            trigger_coverage,
            scopes,
        )?);
        Ok(())
    }

    pub fn get(&self) -> Option<&ServerlessView<'a, 'a>> {
        self.view.as_ref()
    }
}

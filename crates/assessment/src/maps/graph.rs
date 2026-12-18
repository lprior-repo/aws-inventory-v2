#[path = "graph/decision.rs"]
mod decision;

#[cfg(kani)]
#[path = "graph/proofs.rs"]
mod proofs;

use crate::evidence::edge::{
    EdgeIndex, EdgeIndexError, NeighborhoodAssessment, ScopeEvidence,
};
use crate::evidence::fact::{Finding, ObservationKey};
use crate::snapshot::s05::{ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;

pub use decision::{MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES, SnapshotCoverage};

fn node_identity(key: &ResourceKey) -> decision::ResourceIdentity<'_> {
    (
        key.account.as_str().as_bytes(),
        key.region.as_str().as_bytes(),
        key.kind.as_str().as_bytes(),
        key.id.as_str().as_bytes(),
    )
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum GraphError {
    #[error("duplicate node identity: {0:?}")]
    DuplicateNodeId(ResourceKey),
    #[error("graph node identities are not in canonical order")]
    NodeOrderInvariant,
    #[error("duplicate evidence observation: {0:?}")]
    DuplicateEvidence(ObservationKey),
    #[error("edge source is absent from the snapshot")]
    EdgeSourceMissing,
    #[error("resolved edge target is absent from the snapshot")]
    ResolvedTargetMissing,
    #[error("edge contains an invalid typed endpoint")]
    InvalidEndpoint,
    #[error("snapshot coverage {0:?} cannot be projected as a graph")]
    CoverageUnavailable(SnapshotCoverage),
    #[error("graph has {actual} nodes; limit is {limit}")]
    NodeLimitExceeded { actual: usize, limit: usize },
    #[error("graph has {actual} edges; limit is {limit}")]
    EdgeLimitExceeded { actual: usize, limit: usize },
    #[error("graph has {actual} evidence records; limit is {limit}")]
    EvidenceLimitExceeded { actual: usize, limit: usize },
    #[error("graph allocation failed")]
    Allocation,
    #[error("edge neighborhood assessment failed: {0}")]
    Neighborhood(#[from] EdgeIndexError),
}

#[derive(Clone, Copy, Debug)]
pub struct SnapshotEvidence<'a> {
    pub coverage: SnapshotCoverage,
    pub nodes: &'a [ResourceKey],
    pub edges: &'a [ReferenceOutcome<'a>],
    pub evidence: &'a [Finding],
}

type GraphRows<'a> = decision::BorrowedProjection<'a, ResourceKey, ReferenceOutcome<'a>, Finding>;

#[derive(Debug, PartialEq)]
pub struct CanonicalGraph<'a>(GraphRows<'a>);

#[derive(Debug, Default)]
pub struct GraphPublication<'a> {
    graph: Option<CanonicalGraph<'a>>,
}

impl<'a> GraphPublication<'a> {
    pub fn replace(&mut self, input: &SnapshotEvidence<'a>) -> Result<(), GraphError> {
        self.graph = None;
        self.graph = Some(CanonicalGraph::from_snapshot(input)?);
        Ok(())
    }

    pub fn get(&self) -> Option<&CanonicalGraph<'a>> {
        self.graph.as_ref()
    }
}


pub struct NeighborhoodAssessmentIndex<'graph, 'data, 'scope> {
    graph: &'graph CanonicalGraph<'data>,
    index: EdgeIndex<'data, 'data, 'scope>,
}

impl<'graph, 'data, 'scope>
    NeighborhoodAssessmentIndex<'graph, 'data, 'scope>
{
    pub fn assess(
        &self,
        endpoint: crate::snapshot::s05::Endpoint<'data>,
    ) -> Result<NeighborhoodAssessment<'_, 'data, 'data, 'scope>, GraphError> {
        if !contains_endpoint_sorted(self.graph.nodes(), endpoint) {
            return Err(GraphError::InvalidEndpoint);
        }
        Ok(self.index.assess(endpoint))
    }
}

impl<'a> CanonicalGraph<'a> {
    pub fn neighborhood_index<'graph, 'scope>(
        &'graph self,
        scopes: &'scope [ScopeEvidence<'scope, 'a>],
    ) -> Result<NeighborhoodAssessmentIndex<'graph, 'a, 'scope>, GraphError> {
        for scope in scopes {
            if !contains_endpoint_sorted(self.nodes(), scope.target()) {
                return Err(GraphError::InvalidEndpoint);
            }
        }
        let index = EdgeIndex::build_from_borrowed_outcomes(self.edges().iter().copied(), scopes)?;
        Ok(NeighborhoodAssessmentIndex {
            graph: self,
            index,
        })
    }
}

impl<'a> CanonicalGraph<'a> {
    pub fn from_snapshot(input: &SnapshotEvidence<'a>) -> Result<Self, GraphError> {
        if !decision::coverage_admitted(input.coverage) {
            return Err(GraphError::CoverageUnavailable(input.coverage));
        }
        check_limits(input.nodes.len(), input.edges.len(), input.evidence.len())?;
        let candidates = decision::collect_borrowed(input.nodes, reserve_refs(input.nodes.len())?)
            .sort_nodes(node_identity);
        let nodes = decision::admit_nodes(candidates).map_err(|error| match error {
            decision::NodeAdmissionError::DuplicateNode(key) => {
                GraphError::DuplicateNodeId(key.clone())
            }
            decision::NodeAdmissionError::OutOfOrder => GraphError::NodeOrderInvariant,
        })?;
        validate_edge_membership(nodes.as_slice(), input.edges, input.coverage)?;
        let mut edges = decision::collect_borrowed(input.edges, reserve_refs(input.edges.len())?);
        edges.sort_unstable_by(edge_order);
        let mut evidence =
            decision::collect_borrowed(input.evidence, reserve_refs(input.evidence.len())?);
        evidence.sort_unstable_by(|left: &&Finding, right: &&Finding| {
            left.stable_id()
                .as_bytes()
                .cmp(right.stable_id().as_bytes())
                .then_with(|| left.period().cmp(&right.period()))
        });
        let duplicate_evidence =
            decision::first_adjacent_duplicate_by(evidence.as_slice(), |left, right| {
                decision::observation_identity_duplicate(
                    left.stable_id() == right.stable_id(),
                    left.period(),
                    right.period(),
                )
            })
            .and_then(|index| evidence.as_slice().get(index))
            .map(|row| row.observation_key());
        decision::publish(input.coverage, nodes, edges, evidence, duplicate_evidence)
            .map(Self)
            .map_err(GraphError::DuplicateEvidence)
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.0.coverage
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        &self.0.nodes
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.0.edges
    }

    pub fn evidence(&self) -> &[&'a Finding] {
        &self.0.evidence
    }
}

fn check_limits(nodes: usize, edges: usize, evidence: usize) -> Result<(), GraphError> {
    if !decision::bounds_admitted(nodes, edges, evidence) {
        return Err(if nodes > MAX_GRAPH_NODES {
            GraphError::NodeLimitExceeded {
                actual: nodes,
                limit: MAX_GRAPH_NODES,
            }
        } else if edges > MAX_GRAPH_EDGES {
            GraphError::EdgeLimitExceeded {
                actual: edges,
                limit: MAX_GRAPH_EDGES,
            }
        } else {
            GraphError::EvidenceLimitExceeded {
                actual: evidence,
                limit: MAX_GRAPH_EVIDENCE,
            }
        });
    }
    Ok(())
}

fn reserve_refs<'a, T>(capacity: usize) -> Result<Vec<&'a T>, GraphError> {
    let mut refs = Vec::new();
    refs.try_reserve_exact(capacity)
        .map_err(|_| GraphError::Allocation)?;
    Ok(refs)
}

fn validate_edge_membership(
    nodes: &[&ResourceKey],
    edges: &[ReferenceOutcome<'_>],
    coverage: SnapshotCoverage,
) -> Result<(), GraphError> {
    let mut targets = Ok(());
    for edge in edges {
        if !contains_endpoint_sorted(nodes, edge.from()) {
            return Err(GraphError::EdgeSourceMissing);
        }
        if targets.is_ok()
            && let Resolution::Resolved(target) = edge.claimed_resolution()
            && !contains_endpoint_sorted(nodes, *target)
            && (edge.resolution() == ResolutionStatus::VerifiedResolved
                || matches!(coverage, SnapshotCoverage::Complete))
        {
            targets = Err(GraphError::ResolvedTargetMissing);
        }
    }
    targets
}

fn contains_endpoint_sorted(
    nodes: &[&ResourceKey],
    endpoint: crate::snapshot::s05::Endpoint<'_>,
) -> bool {
    let endpoint = (
        endpoint.account().as_bytes(),
        endpoint.region().as_bytes(),
        endpoint.kind().as_bytes(),
        endpoint.id().as_bytes(),
    );
    nodes
        .binary_search_by(|node| node_identity(node).cmp(&endpoint))
        .is_ok()
}

fn edge_order(left: &&ReferenceOutcome<'_>, right: &&ReferenceOutcome<'_>) -> std::cmp::Ordering {
    let left_from = left.from();
    let right_from = right.from();
    let left_target = left.target();
    let right_target = right.target();
    (
        (
            left_from.account(),
            left_from.region(),
            left_from.kind(),
            left_from.id(),
            left.relation(),
            left.provenance().as_str(),
            left_target.account(),
            left_target.region(),
            left_target.kind(),
            mode_order(left_target.mode()),
        ),
        (
            left_target.path(),
            left_target.value(),
            left_target.candidate_kinds(),
            left.evidence_keys(),
        ),
    )
        .cmp(&(
            (
                right_from.account(),
                right_from.region(),
                right_from.kind(),
                right_from.id(),
                right.relation(),
                right.provenance().as_str(),
                right_target.account(),
                right_target.region(),
                right_target.kind(),
                mode_order(right_target.mode()),
            ),
            (
                right_target.path(),
                right_target.value(),
                right_target.candidate_kinds(),
                right.evidence_keys(),
            ),
        ))
        .then_with(|| {
            let term = |item: &crate::snapshot::s05::ReferenceTerm<'_>| mode_order(item.mode());
            left_target
                .components()
                .iter()
                .map(|item| (term(item), item.path(), item.value()))
                .cmp(
                    right_target
                        .components()
                        .iter()
                        .map(|item| (term(item), item.path(), item.value())),
                )
        })
        .then_with(|| resolution_order(left.claimed_resolution(), right.claimed_resolution()))
        .then_with(|| {
            let unverified = |edge: &ReferenceOutcome<'_>| {
                edge.resolution() == ResolutionStatus::UnverifiedClaim
            };
            unverified(left).cmp(&unverified(right))
        })
        .then_with(|| left.edge().is_some().cmp(&right.edge().is_some()))
}

fn mode_order(mode: inventory_core::catalog::runtime::RelationTargetMode) -> u8 {
    match mode {
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields => 0,
        inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText => 1,
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields => 2,
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextRootText => 3,
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId => 4,
    }
}

fn resolution_order(left: &Resolution<'_>, right: &Resolution<'_>) -> std::cmp::Ordering {
    left.status_code()
        .cmp(&right.status_code())
        .then_with(|| match (left, right) {
            (Resolution::Resolved(left), Resolution::Resolved(right)) => left.cmp(right),
            (Resolution::Ambiguous(left), Resolution::Ambiguous(right)) => {
                left.iter().cmp(right.iter())
            }
            (Resolution::Unresolved, Resolution::Unresolved) => std::cmp::Ordering::Equal,
            _ => std::cmp::Ordering::Equal,
        })
}

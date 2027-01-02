#[path = "graph/decision.rs"]
pub(crate) mod decision;

#[cfg(kani)]
#[path = "graph/proofs.rs"]
mod proofs;

use crate::evidence::edge::{
    EdgeIndex, EdgeIndexError, NeighborhoodAssessment, NeighborhoodDecision, ScopeEvidence,
};
use crate::evidence::fact::{Finding, ObservationKey};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

pub use decision::{MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES, SnapshotCoverage};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.0@ == key.account.as_str().spec_bytes()
        && identity.1@ == key.region.as_str().spec_bytes()
        && identity.2@ == key.kind.as_str().spec_bytes()
        && identity.3@ == key.id.as_str().spec_bytes(),
))]
pub(crate) fn node_identity(key: &ResourceKey) -> decision::ResourceIdentity<'_> {
    decision::identity_from_parts(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
}

pub(crate) fn resource_parts(key: &ResourceKey) -> [&str; 4] {
    [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
}

pub(crate) fn endpoint_parts<'a>(endpoint: &Endpoint<'a>) -> [&'a str; 4] {
    [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ]
}

pub(crate) fn endpoint_matches_key<'a>(
    endpoint: impl std::borrow::Borrow<Endpoint<'a>>,
    key: &ResourceKey,
) -> bool {
    endpoint_parts(endpoint.borrow()) == resource_parts(key)
}

#[derive(Default)]
pub(crate) struct ByteCounter(pub(crate) usize);

impl FmtWrite for ByteCounter {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.0 = self.0.checked_add(value.len()).ok_or(fmt::Error)?;
        Ok(())
    }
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

    #[must_use]
    pub fn get(&self) -> Option<&CanonicalGraph<'a>> {
        self.graph.as_ref()
    }
}

pub struct NeighborhoodAssessmentIndex<'graph, 'data, 'scope> {
    graph: &'graph CanonicalGraph<'data>,
    index: EdgeIndex<'data, 'data, 'scope>,
}

impl<'graph, 'data, 'scope> NeighborhoodAssessmentIndex<'graph, 'data, 'scope> {
    #[must_use]
    pub fn is_bound_to_graph(&self, graph: &CanonicalGraph<'data>) -> bool {
        std::ptr::eq(self.graph, graph)
    }

    pub fn assess(
        &self,
        endpoint: crate::snapshot::s05::Endpoint<'data>,
    ) -> Result<NeighborhoodAssessment<'_, 'data, 'data, 'scope>, GraphError> {
        if !contains_endpoint_sorted(self.graph.nodes(), &endpoint) {
            return Err(GraphError::InvalidEndpoint);
        }
        let mut assessment = self.index.assess(endpoint);
        if self.graph.coverage() != SnapshotCoverage::Complete
            && assessment.decision == NeighborhoodDecision::Isolated
        {
            assessment.decision = NeighborhoodDecision::Indeterminate;
        }
        Ok(assessment)
    }
}

impl<'a> CanonicalGraph<'a> {
    pub fn neighborhood_index<'graph, 'scope>(
        &'graph self,
        scopes: &'scope [ScopeEvidence<'scope, 'a>],
    ) -> Result<NeighborhoodAssessmentIndex<'graph, 'a, 'scope>, GraphError> {
        for scope in scopes {
            if !contains_endpoint_sorted(self.nodes(), &scope.target()) {
                return Err(GraphError::InvalidEndpoint);
            }
        }
        let index = EdgeIndex::build_from_borrowed_outcomes(self.edges().iter().copied(), scopes)?;
        Ok(NeighborhoodAssessmentIndex { graph: self, index })
    }
}

impl<'a> CanonicalGraph<'a> {
    pub fn from_snapshot(input: &SnapshotEvidence<'a>) -> Result<Self, GraphError> {
        if !decision::coverage_admitted(input.coverage) {
            return Err(GraphError::CoverageUnavailable(input.coverage));
        }
        check_limits(input.nodes.len(), input.edges.len(), input.evidence.len())?;
        let nodes = decision::canonicalize_nodes(
            input.nodes,
            reserve_refs(input.nodes.len())?,
            node_identity,
        )
        .map_err(|error| match error {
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

    #[must_use]
    pub fn coverage(&self) -> SnapshotCoverage {
        self.0.coverage
    }

    #[must_use]
    pub fn nodes(&self) -> &[&'a ResourceKey] {
        &self.0.nodes
    }

    #[must_use]
    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.0.edges
    }

    #[must_use]
    pub fn evidence(&self) -> &[&'a Finding] {
        &self.0.evidence
    }

    pub(crate) fn contains_endpoint(&self, endpoint: &crate::snapshot::s05::Endpoint<'_>) -> bool {
        contains_endpoint_sorted(self.nodes(), endpoint)
    }
}

fn check_limits(nodes: usize, edges: usize, evidence: usize) -> Result<(), GraphError> {
    if decision::bounds_admitted(nodes, edges, evidence) {
        return Ok(());
    }
    Err(limit_error(nodes, edges, evidence))
}

fn limit_error(nodes: usize, edges: usize, evidence: usize) -> GraphError {
    if nodes > MAX_GRAPH_NODES {
        return GraphError::NodeLimitExceeded {
            actual: nodes,
            limit: MAX_GRAPH_NODES,
        };
    }
    if edges > MAX_GRAPH_EDGES {
        return GraphError::EdgeLimitExceeded {
            actual: edges,
            limit: MAX_GRAPH_EDGES,
        };
    }
    GraphError::EvidenceLimitExceeded {
        actual: evidence,
        limit: MAX_GRAPH_EVIDENCE,
    }
}

fn reserve_refs<'a, T>(capacity: usize) -> Result<Vec<&'a T>, GraphError> {
    let refs = crate::try_vec_exact(capacity, GraphError::Allocation)?;
    Ok(refs)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.0@ == endpoint.account().spec_bytes()
        && identity.1@ == endpoint.region().spec_bytes()
        && identity.2@ == endpoint.kind().spec_bytes()
        && identity.3@ == endpoint.id().spec_bytes(),
))]
pub(crate) fn endpoint_identity<'a>(
    endpoint: &crate::snapshot::s05::Endpoint<'a>,
) -> decision::ResourceIdentity<'a> {
    decision::identity_from_parts(
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    )
}

fn contains_endpoint_sorted(
    nodes: &[&ResourceKey],
    endpoint: &crate::snapshot::s05::Endpoint<'_>,
) -> bool {
    decision::verified_target_index(
        nodes,
        &Some(endpoint_identity(endpoint)),
        true,
        node_identity,
    )
    .is_some()
}

fn validate_edge_membership(
    nodes: &[&ResourceKey],
    edges: &[ReferenceOutcome<'_>],
    coverage: SnapshotCoverage,
) -> Result<(), GraphError> {
    let mut targets = Ok(());
    for edge in edges {
        if decision::route_indices(
            nodes,
            &endpoint_identity(&edge.from()),
            &None,
            false,
            node_identity,
        )
        .is_none()
        {
            return Err(GraphError::EdgeSourceMissing);
        }
        if targets.is_ok()
            && let Resolution::Resolved(target) = edge.claimed_resolution()
            && decision::verified_target_index(
                nodes,
                &Some(endpoint_identity(target)),
                true,
                node_identity,
            )
            .is_none()
            && (edge.resolution() == ResolutionStatus::VerifiedResolved
                || matches!(coverage, SnapshotCoverage::Complete))
        {
            targets = Err(GraphError::ResolvedTargetMissing);
        }
    }
    targets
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
            (Resolution::Resolved(resolved_left), Resolution::Resolved(resolved_right)) => {
                resolved_left.cmp(resolved_right)
            }
            (Resolution::Ambiguous(ambiguous_left), Resolution::Ambiguous(ambiguous_right)) => {
                ambiguous_left.iter().cmp(ambiguous_right.iter())
            }
            (Resolution::Unresolved, Resolution::Unresolved) => std::cmp::Ordering::Equal,
            _ => std::cmp::Ordering::Equal,
        })
}

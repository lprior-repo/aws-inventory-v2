#[path = "graph/decision.rs"]
mod decision;

#[cfg(kani)]
#[path = "graph/proofs.rs"]
mod proofs;

use crate::evidence::fact::{Finding, ObservationKey};
use crate::snapshot::s05::{ReferenceOutcome, Resolution};
use inventory_core::inventory::ResourceKey;

pub const MAX_GRAPH_NODES: usize = 2_000;
pub const MAX_GRAPH_EDGES: usize = 4_000;
pub const MAX_GRAPH_EVIDENCE: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SnapshotCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum GraphError {
    #[error("duplicate node identity: {0:?}")]
    DuplicateNodeId(ResourceKey),
    #[error("duplicate evidence observation: {0:?}")]
    DuplicateEvidence(ObservationKey),
    #[error("edge source is absent from the snapshot")]
    EdgeSourceMissing,
    #[error("resolved edge target is absent from the snapshot")]
    ResolvedTargetMissing,
    #[error("graph has {actual} nodes; limit is {limit}")]
    NodeLimitExceeded { actual: usize, limit: usize },
    #[error("graph has {actual} edges; limit is {limit}")]
    EdgeLimitExceeded { actual: usize, limit: usize },
    #[error("graph has {actual} evidence records; limit is {limit}")]
    EvidenceLimitExceeded { actual: usize, limit: usize },
    #[error("graph allocation failed")]
    Allocation,
}

#[derive(Clone, Copy, Debug)]
pub struct SnapshotEvidence<'a> {
    pub coverage: SnapshotCoverage,
    pub nodes: &'a [ResourceKey],
    pub edges: &'a [ReferenceOutcome<'a>],
    pub evidence: &'a [Finding],
}

#[derive(Debug, PartialEq)]
pub struct CanonicalGraph<'a> {
    coverage: SnapshotCoverage,
    nodes: Box<[&'a ResourceKey]>,
    edges: Box<[&'a ReferenceOutcome<'a>]>,
    evidence: Box<[&'a Finding]>,
}

impl<'a> CanonicalGraph<'a> {
    pub fn from_snapshot(input: &SnapshotEvidence<'a>) -> Result<Self, GraphError> {
        check_limits(input.nodes.len(), input.edges.len(), input.evidence.len())?;
        let mut nodes = reserve_refs(input.nodes.len())?;
        nodes.extend(input.nodes.iter());
        nodes.sort_unstable();
        if let Some(pair) = nodes.windows(2).find(|pair| {
            pair.first()
                .zip(pair.get(1))
                .is_some_and(|(left, right)| left == right)
        }) {
            if let Some(duplicate) = pair.first() {
                return Err(GraphError::DuplicateNodeId((**duplicate).clone()));
            }
        }
        validate_edge_membership(&nodes, input.edges)?;
        let mut edges = reserve_refs(input.edges.len())?;
        edges.extend(input.edges.iter());
        edges.sort_unstable_by(|left, right| edge_order(left, right));
        let mut evidence = reserve_refs(input.evidence.len())?;
        evidence.extend(input.evidence.iter());
        evidence.sort_unstable_by(|left, right| {
            left.stable_id()
                .as_bytes()
                .cmp(right.stable_id().as_bytes())
                .then_with(|| left.period().cmp(&right.period()))
        });
        if let Some(pair) = evidence.windows(2).find(|pair| {
            pair.first()
                .zip(pair.get(1))
                .is_some_and(|(left, right)| left.observation_key() == right.observation_key())
        }) {
            if let Some(duplicate) = pair.first() {
                return Err(GraphError::DuplicateEvidence(duplicate.observation_key()));
            }
        }
        Ok(Self {
            coverage: input.coverage,
            nodes: nodes.into_boxed_slice(),
            edges: edges.into_boxed_slice(),
            evidence: evidence.into_boxed_slice(),
        })
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        &self.nodes
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.edges
    }

    pub fn evidence(&self) -> &[&'a Finding] {
        &self.evidence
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
) -> Result<(), GraphError> {
    let missing_source = edges.iter().any(|edge| {
        let source = edge.from();
        !nodes.iter().any(|node| endpoint_matches(node, source))
    });
    if missing_source {
        return Err(GraphError::EdgeSourceMissing);
    }
    let missing_target = edges.iter().any(|edge| match edge.resolution() {
        Resolution::Resolved(target) => !nodes.iter().any(|node| endpoint_matches(node, *target)),
        Resolution::Ambiguous(_) | Resolution::Unresolved => false,
    });
    if missing_target {
        return Err(GraphError::ResolvedTargetMissing);
    }
    Ok(())
}

fn endpoint_matches(node: &ResourceKey, endpoint: crate::snapshot::s05::Endpoint<'_>) -> bool {
    node.account.as_str() == endpoint.account()
        && node.region.as_str() == endpoint.region()
        && node.kind.as_str() == endpoint.kind()
        && node.id.as_str() == endpoint.id()
}

fn edge_order(left: &&ReferenceOutcome<'_>, right: &&ReferenceOutcome<'_>) -> std::cmp::Ordering {
    let left_from = left.from();
    let right_from = right.from();
    let left_target = left.target();
    let right_target = right.target();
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
        left_target.path(),
        left_target.value(),
        left_target.candidate_kinds(),
        left.evidence_keys(),
    )
        .cmp(&(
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
            right_target.path(),
            right_target.value(),
            right_target.candidate_kinds(),
            right.evidence_keys(),
        ))
        .then_with(|| resolution_order(left.resolution(), right.resolution()))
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

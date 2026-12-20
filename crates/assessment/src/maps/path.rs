#[path = "path/decision.rs"]
pub(crate) mod decision;

use crate::maps::graph::{CanonicalGraph, SnapshotCoverage};
use crate::snapshot::s05::{ReferenceOutcome, Resolution, ResolutionStatus};
use decision::{
    ClaimDecision, EdgeDecision, RouteEdge, RouteIdentity, SearchDecision, classify_claim,
    classify_search, decide_resolved_edge, validate_route_edge, visits_exhausted,
};
use inventory_core::inventory::ResourceKey;

pub const MAX_PATH_DEPTH: usize = 3;
pub const MAX_PATH_NODES: usize = 500;
pub const MAX_PATH_EDGES: usize = 2_000;
pub const MAX_PATH_VISITS: usize = 2_000;
pub const MAX_PATH_RESULTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathBound {
    Depth,
    Nodes,
    Edges,
    Visits,
    Results,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathLimits {
    max_depth: usize,
    max_nodes: usize,
    max_edges: usize,
    max_visits: usize,
    max_results: usize,
}

impl PathLimits {
    pub const DEFAULT: Self = Self {
        max_depth: MAX_PATH_DEPTH,
        max_nodes: MAX_PATH_NODES,
        max_edges: MAX_PATH_EDGES,
        max_visits: MAX_PATH_VISITS,
        max_results: MAX_PATH_RESULTS,
    };

    pub fn new(
        max_depth: usize,
        max_nodes: usize,
        max_edges: usize,
        max_visits: usize,
        max_results: usize,
    ) -> Result<Self, PathError> {
        for (bound, actual, maximum) in [
            (PathBound::Depth, max_depth, MAX_PATH_DEPTH),
            (PathBound::Nodes, max_nodes, MAX_PATH_NODES),
            (PathBound::Edges, max_edges, MAX_PATH_EDGES),
            (PathBound::Visits, max_visits, MAX_PATH_VISITS),
            (PathBound::Results, max_results, MAX_PATH_RESULTS),
        ] {
            if !decision::limit_admitted(actual, maximum) {
                return Err(PathError::InvalidLimit {
                    bound,
                    actual,
                    maximum,
                });
            }
        }
        Ok(Self {
            max_depth,
            max_nodes,
            max_edges,
            max_visits,
            max_results,
        })
    }

    pub fn max_depth(self) -> usize {
        self.max_depth
    }
    pub fn max_nodes(self) -> usize {
        self.max_nodes
    }
    pub fn max_edges(self) -> usize {
        self.max_edges
    }
    pub fn max_visits(self) -> usize {
        self.max_visits
    }
    pub fn max_results(self) -> usize {
        self.max_results
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PathError {
    #[error("source node is absent from the graph")]
    SourceMissing,
    #[error("target node is absent from the graph")]
    TargetMissing,
    #[error("requested {actual} exceeds the {bound:?} maximum of {maximum}")]
    InvalidLimit {
        bound: PathBound,
        actual: usize,
        maximum: usize,
    },
    #[error("path search allocation failed")]
    Allocation,
    #[error("path traversal state is inconsistent")]
    TraversalInvariant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path<'a> {
    nodes: Vec<&'a ResourceKey>,
    edges: Vec<&'a ReferenceOutcome<'a>>,
}

impl<'a> Path<'a> {
    pub fn from_unverified_parts(
        nodes: Vec<&'a ResourceKey>,
        edges: Vec<&'a ReferenceOutcome<'a>>,
    ) -> Self {
        Self { nodes, edges }
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        &self.nodes
    }
    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.edges
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnresolvedReason {
    UnresolvedClaim,
    AmbiguousClaim,
    UnverifiedClaim,
    MissingResolvedTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedStep<'a> {
    source: &'a ResourceKey,
    edge: &'a ReferenceOutcome<'a>,
    reason: UnresolvedReason,
    known_prefix: Path<'a>,
}

impl<'a> UnresolvedStep<'a> {
    pub fn source(&self) -> &'a ResourceKey {
        self.source
    }
    pub fn edge(&self) -> &'a ReferenceOutcome<'a> {
        self.edge
    }
    pub fn reason(&self) -> UnresolvedReason {
        self.reason
    }
    pub fn known_prefix(&self) -> &Path<'a> {
        &self.known_prefix
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathSearch<'a> {
    Paths {
        coverage: SnapshotCoverage,
        paths: Vec<Path<'a>>,
        unresolved: Vec<UnresolvedStep<'a>>,
    },
    NoKnownPath {
        coverage: SnapshotCoverage,
    },
    Unknown {
        coverage: SnapshotCoverage,
        unresolved: Vec<UnresolvedStep<'a>>,
    },
    Truncated {
        coverage: SnapshotCoverage,
        bound: PathBound,
        paths: Vec<Path<'a>>,
        unresolved: Vec<UnresolvedStep<'a>>,
    },
}

impl<'a> PathSearch<'a> {
    pub fn coverage(&self) -> SnapshotCoverage {
        match self {
            Self::Paths { coverage, .. }
            | Self::NoKnownPath { coverage, .. }
            | Self::Unknown { coverage, .. }
            | Self::Truncated { coverage, .. } => *coverage,
        }
    }

    pub fn paths(&self) -> &[Path<'a>] {
        match self {
            Self::Paths { paths, .. } | Self::Truncated { paths, .. } => paths,
            Self::NoKnownPath { .. } | Self::Unknown { .. } => &[],
        }
    }

    pub fn unresolved(&self) -> &[UnresolvedStep<'a>] {
        match self {
            Self::Paths { unresolved, .. }
            | Self::Unknown { unresolved, .. }
            | Self::Truncated { unresolved, .. } => unresolved,
            Self::NoKnownPath { .. } => &[],
        }
    }

    pub fn has_known_path(&self) -> bool {
        !self.paths().is_empty()
    }

    pub fn is_complete(&self) -> bool {
        self.coverage() == SnapshotCoverage::Complete
            && self.unresolved().is_empty()
            && !matches!(self, Self::Truncated { .. })
    }

    pub fn truncation(&self) -> Option<PathBound> {
        match self {
            Self::Truncated { bound, .. } => Some(*bound),
            Self::Paths { .. } | Self::NoKnownPath { .. } | Self::Unknown { .. } => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct PathPublication<'a> {
    result: Option<PathSearch<'a>>,
}

impl<'a> PathPublication<'a> {
    pub fn replace(
        &mut self,
        graph: &CanonicalGraph<'a>,
        source: &ResourceKey,
        target: &ResourceKey,
        limits: PathLimits,
    ) -> Result<(), PathError> {
        self.result = None;
        let result = graph.explain_paths(source, target, limits)?;
        self.result = Some(result);
        Ok(())
    }

    pub fn get(&self) -> Option<&PathSearch<'a>> {
        self.result.as_ref()
    }
}

#[derive(Clone, Copy)]
struct SearchFrame {
    node_index: usize,
    next_edge_index: usize,
    end_edge_index: usize,
}

struct SearchState<'g, 'a> {
    graph: &'g CanonicalGraph<'a>,
    limits: PathLimits,
    frames: Vec<SearchFrame>,
    node_path: Vec<&'a ResourceKey>,
    edge_path: Vec<&'a ReferenceOutcome<'a>>,
    paths: Vec<Path<'a>>,
    unresolved: Vec<UnresolvedStep<'a>>,
    unresolved_seen: Vec<bool>,
    visited_nodes: Vec<bool>,
    node_visits: usize,
    edge_visits: usize,
    truncation: Option<PathBound>,
}

impl<'a> CanonicalGraph<'a> {
    pub fn explain_paths(
        &self,
        source: &ResourceKey,
        target: &ResourceKey,
        limits: PathLimits,
    ) -> Result<PathSearch<'a>, PathError> {
        search_paths(self, source, target, limits)
    }
}

pub fn search_paths<'a>(
    graph: &CanonicalGraph<'a>,
    source: &ResourceKey,
    target: &ResourceKey,
    limits: PathLimits,
) -> Result<PathSearch<'a>, PathError> {
    let nodes = graph.nodes();
    let source_index = find_node(nodes, source).ok_or(PathError::SourceMissing)?;
    let target_index = find_node(nodes, target).ok_or(PathError::TargetMissing)?;
    if graph.edges().len() > limits.max_edges {
        return Ok(truncated(graph, PathBound::Edges, Vec::new(), Vec::new()));
    }
    if limits.max_nodes == 0 {
        return Ok(truncated(graph, PathBound::Nodes, Vec::new(), Vec::new()));
    }
    if source_index == target_index {
        return zero_length_result(graph, nodes, source_index, limits);
    }
    let mut state = SearchState::new(graph, source_index, limits)?;
    state.run(target_index)
}

impl<'g, 'a> SearchState<'g, 'a> {
    fn new(
        graph: &'g CanonicalGraph<'a>,
        source_index: usize,
        limits: PathLimits,
    ) -> Result<Self, PathError> {
        let nodes = graph.nodes();
        let edges = graph.edges();
        let source = *nodes
            .get(source_index)
            .ok_or(PathError::TraversalInvariant)?;
        let mut frames = reserve_vec(limits.max_depth.saturating_add(1))?;
        let mut node_path = reserve_vec(limits.max_depth.saturating_add(1))?;
        let edge_path = reserve_vec(limits.max_depth)?;
        let mut visited_nodes = reserve_vec(nodes.len())?;
        visited_nodes.resize(nodes.len(), false);
        let Some(source_seen) = visited_nodes.get_mut(source_index) else {
            return Err(PathError::TraversalInvariant);
        };
        *source_seen = true;
        let unresolved = reserve_vec(limits.max_visits.min(edges.len()))?;
        let mut unresolved_seen = reserve_vec(edges.len())?;
        unresolved_seen.resize(edges.len(), false);
        let paths = reserve_vec(limits.max_results)?;
        frames.push(SearchFrame {
            node_index: source_index,
            next_edge_index: outgoing_edge_range(edges, source).0,
            end_edge_index: outgoing_edge_range(edges, source).1,
        });
        node_path.push(source);
        Ok(Self {
            graph,
            limits,
            frames,
            node_path,
            edge_path,
            paths,
            unresolved,
            unresolved_seen,
            visited_nodes,
            node_visits: 1,
            edge_visits: 0,
            truncation: None,
        })
    }

    fn run(&mut self, target_index: usize) -> Result<PathSearch<'a>, PathError> {
        if self.truncation.is_some() {
            return Ok(self.finish(self.truncation));
        }
        loop {
            match self.advance(target_index)? {
                Advance::Continue => {}
                Advance::Finished => return Ok(self.finish(None)),
                Advance::Truncated(bound) => return Ok(self.finish(Some(bound))),
            }
        }
    }

    fn advance(&mut self, target_index: usize) -> Result<Advance, PathError> {
        let Some(frame) = self.frames.last().copied() else {
            return Ok(Advance::Finished);
        };
        if frame.next_edge_index >= frame.end_edge_index {
            self.pop_frame()?;
            return Ok(Advance::Continue);
        }
        if visits_exhausted(self.edge_visits, self.limits.max_visits) {
            return Ok(Advance::Truncated(PathBound::Visits));
        }
        self.edge_visits = self
            .edge_visits
            .checked_add(1)
            .ok_or(PathError::Allocation)?;
        let (current_index, edge_index) = self.next_edge(frame)?;
        let current = *self
            .graph
            .nodes()
            .get(current_index)
            .ok_or(PathError::TraversalInvariant)?;
        let edge = *self
            .graph
            .edges()
            .get(edge_index)
            .ok_or(PathError::TraversalInvariant)?;
        if edge_starts_at(edge, current) {
            self.visit_edge(current, edge_index, edge, target_index)?;
        }
        match self.truncation {
            Some(bound) => Ok(Advance::Truncated(bound)),
            None => Ok(Advance::Continue),
        }
    }

    fn next_edge(&mut self, frame: SearchFrame) -> Result<(usize, usize), PathError> {
        let active = self
            .frames
            .last_mut()
            .ok_or(PathError::TraversalInvariant)?;
        let edge_index = active.next_edge_index;
        active.next_edge_index = edge_index.checked_add(1).ok_or(PathError::Allocation)?;
        Ok((frame.node_index, edge_index))
    }

    fn visit_edge(
        &mut self,
        current: &'a ResourceKey,
        edge_index: usize,
        edge: &'a ReferenceOutcome<'a>,
        target_index: usize,
    ) -> Result<(), PathError> {
        let endpoint = match classify_claim(
            matches!(edge.claimed_resolution(), Resolution::Resolved(_)),
            matches!(edge.claimed_resolution(), Resolution::Ambiguous(_)),
            edge.resolution() == ResolutionStatus::VerifiedResolved,
            edge.resolution() == ResolutionStatus::VerifiedAmbiguous,
        ) {
            ClaimDecision::Resolved => match edge.claimed_resolution() {
                Resolution::Resolved(endpoint) => *endpoint,
                _ => return Err(PathError::TraversalInvariant),
            },
            ClaimDecision::Ambiguous => {
                self.record_unresolved(
                    current,
                    edge_index,
                    edge,
                    UnresolvedReason::AmbiguousClaim,
                )?;
                return Ok(());
            }
            ClaimDecision::Unresolved => {
                self.record_unresolved(
                    current,
                    edge_index,
                    edge,
                    UnresolvedReason::UnresolvedClaim,
                )?;
                return Ok(());
            }
            ClaimDecision::Unverified => {
                self.record_unresolved(
                    current,
                    edge_index,
                    edge,
                    UnresolvedReason::UnverifiedClaim,
                )?;
                return Ok(());
            }
        };
        self.visit_resolved(current, edge_index, edge, endpoint, target_index)
    }

    fn visit_resolved(
        &mut self,
        current: &'a ResourceKey,
        edge_index: usize,
        edge: &'a ReferenceOutcome<'a>,
        endpoint: crate::snapshot::s05::Endpoint<'_>,
        target_index: usize,
    ) -> Result<(), PathError> {
        let Some(next_index) = find_endpoint(self.graph.nodes(), endpoint) else {
            self.record_unresolved(
                current,
                edge_index,
                edge,
                UnresolvedReason::MissingResolvedTarget,
            )?;
            return Ok(());
        };
        let next_node = *self
            .graph
            .nodes()
            .get(next_index)
            .ok_or(PathError::TraversalInvariant)?;
        let Some(visited) = self.visited_nodes.get(next_index).copied() else {
            return Err(PathError::TraversalInvariant);
        };
        let reaches_target = next_index == target_index;
        let (outgoing_start, outgoing_end) = outgoing_edge_range(self.graph.edges(), next_node);
        let cycle = self.node_path.contains(&next_node);
        let action = decide_resolved_edge(decision::EdgeDecisionInput {
            cycle,
            depth: self.edge_path.len(),
            max_depth: self.limits.max_depth,
            new_node: !visited,
            visited_nodes: self.node_visits,
            max_nodes: self.limits.max_nodes,
            reaches_target,
            has_outgoing: outgoing_end > outgoing_start,
            results: self.paths.len(),
            max_results: self.limits.max_results,
        });
        match action {
            EdgeDecision::SkipCycle => Ok(()),
            EdgeDecision::DepthLimit => {
                self.truncation = Some(PathBound::Depth);
                Ok(())
            }
            EdgeDecision::SkipDepth => Ok(()),
            EdgeDecision::NodeLimit => {
                self.truncation = Some(PathBound::Nodes);
                Ok(())
            }
            EdgeDecision::ResultLimit => {
                self.truncation = Some(PathBound::Results);
                Ok(())
            }
            EdgeDecision::RecordPath => {
                if self.paths.len() >= self.limits.max_results {
                    self.truncation = Some(PathBound::Results);
                    return Ok(());
                }
                if self.mark_node(next_index)? {
                    self.truncation = Some(PathBound::Nodes);
                    return Ok(());
                }
                self.record_path(next_node, edge)
            }
            EdgeDecision::Descend => {
                if self.mark_node(next_index)? {
                    self.truncation = Some(PathBound::Nodes);
                    return Ok(());
                }
                self.push_frame(next_index, next_node, edge)
            }
        }
    }

    fn consume_node(&mut self, node_index: usize) -> Result<(), PathError> {
        let Some(visited) = self.visited_nodes.get_mut(node_index) else {
            return Err(PathError::TraversalInvariant);
        };
        if !*visited {
            let next_visits = self
                .node_visits
                .checked_add(1)
                .ok_or(PathError::Allocation)?;
            if next_visits > self.limits.max_nodes {
                return Err(PathError::TraversalInvariant);
            }
            self.node_visits = next_visits;
            *visited = true;
        }
        Ok(())
    }

    fn record_unresolved(
        &mut self,
        source: &'a ResourceKey,
        edge_index: usize,
        edge: &'a ReferenceOutcome<'a>,
        reason: UnresolvedReason,
    ) -> Result<(), PathError> {
        let Some(seen) = self.unresolved_seen.get_mut(edge_index) else {
            return Err(PathError::TraversalInvariant);
        };
        if *seen {
            return Ok(());
        }
        if self.unresolved.len() >= self.limits.max_visits {
            self.truncation = Some(PathBound::Visits);
            return Ok(());
        }
        self.unresolved
            .try_reserve(1)
            .map_err(|_| PathError::Allocation)?;
        let mut prefix_nodes = reserve_vec(self.node_path.len())?;
        prefix_nodes.extend_from_slice(&self.node_path);
        let mut prefix_edges = reserve_vec(self.edge_path.len())?;
        prefix_edges.extend_from_slice(&self.edge_path);
        *seen = true;
        self.unresolved.push(UnresolvedStep {
            source,
            edge,
            reason,
            known_prefix: Path {
                nodes: prefix_nodes,
                edges: prefix_edges,
            },
        });
        Ok(())
    }

    fn mark_node(&mut self, node_index: usize) -> Result<bool, PathError> {
        let Some(visited) = self.visited_nodes.get(node_index).copied() else {
            return Err(PathError::TraversalInvariant);
        };
        if visited {
            return Ok(false);
        }
        if decision::nodes_exhausted(self.node_visits, self.limits.max_nodes) {
            return Ok(true);
        }
        self.consume_node(node_index)?;
        Ok(false)
    }

    fn record_path(
        &mut self,
        target: &'a ResourceKey,
        edge: &'a ReferenceOutcome<'a>,
    ) -> Result<(), PathError> {
        let source = self.node_path.last().ok_or(PathError::TraversalInvariant)?;
        if !route_step_matches(source, target, edge) {
            return Err(PathError::TraversalInvariant);
        }
        self.paths
            .try_reserve(1)
            .map_err(|_| PathError::Allocation)?;
        let mut nodes = reserve_vec(
            self.node_path
                .len()
                .checked_add(1)
                .ok_or(PathError::Allocation)?,
        )?;
        nodes.extend_from_slice(&self.node_path);
        nodes.push(target);
        let mut edges = reserve_vec(
            self.edge_path
                .len()
                .checked_add(1)
                .ok_or(PathError::Allocation)?,
        )?;
        edges.extend_from_slice(&self.edge_path);
        edges.push(edge);
        self.paths.push(Path { nodes, edges });
        Ok(())
    }

    fn push_frame(
        &mut self,
        node_index: usize,
        node: &'a ResourceKey,
        edge: &'a ReferenceOutcome<'a>,
    ) -> Result<(), PathError> {
        let source = self.node_path.last().ok_or(PathError::TraversalInvariant)?;
        if !route_step_matches(source, node, edge) {
            return Err(PathError::TraversalInvariant);
        }
        self.frames
            .try_reserve(1)
            .map_err(|_| PathError::Allocation)?;
        self.node_path
            .try_reserve(1)
            .map_err(|_| PathError::Allocation)?;
        self.edge_path
            .try_reserve(1)
            .map_err(|_| PathError::Allocation)?;
        let (start, end) = outgoing_edge_range(self.graph.edges(), node);
        self.consume_node(node_index)?;
        self.frames.push(SearchFrame {
            node_index,
            next_edge_index: start,
            end_edge_index: end,
        });
        self.node_path.push(node);
        self.edge_path.push(edge);
        Ok(())
    }

    fn pop_frame(&mut self) -> Result<(), PathError> {
        self.frames.pop().ok_or(PathError::TraversalInvariant)?;
        self.node_path.pop().ok_or(PathError::TraversalInvariant)?;
        if !self.node_path.is_empty() {
            self.edge_path.pop().ok_or(PathError::TraversalInvariant)?;
        }
        Ok(())
    }

    fn finish(&mut self, bound: Option<PathBound>) -> PathSearch<'a> {
        let classification = classify_search(
            self.paths.len(),
            self.unresolved.len(),
            self.graph.coverage() == SnapshotCoverage::Complete && self.unresolved.is_empty(),
        );
        match bound {
            Some(bound) => truncated(
                self.graph,
                bound,
                std::mem::take(&mut self.paths),
                std::mem::take(&mut self.unresolved),
            ),
            None if classification == SearchDecision::NoKnownPath => PathSearch::NoKnownPath {
                coverage: self.graph.coverage(),
            },
            None if classification == SearchDecision::Unknown && self.paths.is_empty() => {
                PathSearch::Unknown {
                    coverage: self.graph.coverage(),
                    unresolved: std::mem::take(&mut self.unresolved),
                }
            }
            None if classification == SearchDecision::Paths => PathSearch::Paths {
                coverage: self.graph.coverage(),
                paths: std::mem::take(&mut self.paths),
                unresolved: std::mem::take(&mut self.unresolved),
            },
            None => PathSearch::Unknown {
                coverage: self.graph.coverage(),
                unresolved: std::mem::take(&mut self.unresolved),
            },
        }
    }
}

enum Advance {
    Continue,
    Finished,
    Truncated(PathBound),
}

fn zero_length_result<'a>(
    graph: &CanonicalGraph<'a>,
    nodes: &[&'a ResourceKey],
    source_index: usize,
    limits: PathLimits,
) -> Result<PathSearch<'a>, PathError> {
    if limits.max_nodes == 0 {
        return Ok(truncated(graph, PathBound::Nodes, Vec::new(), Vec::new()));
    }
    if limits.max_results == 0 {
        return Ok(truncated(graph, PathBound::Results, Vec::new(), Vec::new()));
    }
    let source = *nodes
        .get(source_index)
        .ok_or(PathError::TraversalInvariant)?;
    let mut path_nodes = reserve_vec(1)?;
    path_nodes.push(source);
    let mut paths = reserve_vec(1)?;
    paths.push(Path {
        nodes: path_nodes,
        edges: Vec::new(),
    });
    Ok(PathSearch::Paths {
        coverage: graph.coverage(),
        paths,
        unresolved: Vec::new(),
    })
}

fn truncated<'a>(
    graph: &CanonicalGraph<'a>,
    bound: PathBound,
    paths: Vec<Path<'a>>,
    unresolved: Vec<UnresolvedStep<'a>>,
) -> PathSearch<'a> {
    PathSearch::Truncated {
        coverage: graph.coverage(),
        bound,
        paths,
        unresolved,
    }
}

fn reserve_vec<T>(capacity: usize) -> Result<Vec<T>, PathError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| PathError::Allocation)?;
    Ok(output)
}

fn find_node(nodes: &[&ResourceKey], selected: &ResourceKey) -> Option<usize> {
    nodes
        .binary_search_by(|node| resource_order(node, selected))
        .ok()
}

fn find_endpoint(
    nodes: &[&ResourceKey],
    endpoint: crate::snapshot::s05::Endpoint<'_>,
) -> Option<usize> {
    nodes
        .binary_search_by(|node| {
            (
                node.account.as_str(),
                node.region.as_str(),
                node.kind.as_str(),
                node.id.as_str(),
            )
                .cmp(&(
                    endpoint.account(),
                    endpoint.region(),
                    endpoint.kind(),
                    endpoint.id(),
                ))
        })
        .ok()
}

fn resource_order(left: &ResourceKey, right: &ResourceKey) -> std::cmp::Ordering {
    (
        left.account.as_str(),
        left.region.as_str(),
        left.kind.as_str(),
        left.id.as_str(),
    )
        .cmp(&(
            right.account.as_str(),
            right.region.as_str(),
            right.kind.as_str(),
            right.id.as_str(),
        ))
}

fn route_identity_from_parts<'a>(
    identity: (&'a str, &'a str, &'a str, &'a str),
) -> RouteIdentity<'a> {
    RouteIdentity {
        account: identity.0.as_bytes(),
        region: identity.1.as_bytes(),
        service: identity.2.as_bytes(),
        resource_id: identity.3.as_bytes(),
    }
}

fn route_step_matches(
    source: &ResourceKey,
    target: &ResourceKey,
    edge: &ReferenceOutcome<'_>,
) -> bool {
    let Resolution::Resolved(endpoint) = edge.claimed_resolution() else {
        return false;
    };
    let route_edge = RouteEdge {
        source: route_identity_from_parts(endpoint_identity(edge.from())),
        target: route_identity_from_parts(endpoint_identity(*endpoint)),
        relation: edge.relation(),
        provenance: edge.provenance().as_str(),
        evidence: edge.evidence_keys(),
        verified: edge.resolution() == ResolutionStatus::VerifiedResolved,
    };
    validate_route_edge(
        route_edge,
        route_identity_from_parts(resource_identity(source)),
        route_identity_from_parts(resource_identity(target)),
    )
    .is_ok()
}
fn endpoint_identity(endpoint: crate::snapshot::s05::Endpoint<'_>) -> (&str, &str, &str, &str) {
    (
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    )
}

fn resource_identity(key: &ResourceKey) -> (&str, &str, &str, &str) {
    (
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
}

fn edge_starts_at(edge: &ReferenceOutcome<'_>, node: &ResourceKey) -> bool {
    let source = edge.from();
    (
        source.account(),
        source.region(),
        source.kind(),
        source.id(),
    ) == (
        node.account.as_str(),
        node.region.as_str(),
        node.kind.as_str(),
        node.id.as_str(),
    )
}

fn outgoing_edge_range(edges: &[&ReferenceOutcome<'_>], node: &ResourceKey) -> (usize, usize) {
    let start = edges.partition_point(|edge| edge_source_order(edge, node).is_lt());
    let end = edges.partition_point(|edge| !edge_source_order(edge, node).is_gt());
    (start, end)
}

fn edge_source_order(edge: &ReferenceOutcome<'_>, node: &ResourceKey) -> std::cmp::Ordering {
    let source = edge.from();
    (
        source.account(),
        source.region(),
        source.kind(),
        source.id(),
    )
        .cmp(&(
            node.account.as_str(),
            node.region.as_str(),
            node.kind.as_str(),
            node.id.as_str(),
        ))
}

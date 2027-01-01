#[path = "global/decision.rs"]
mod decision;

#[cfg(kani)]
#[path = "global/proofs.rs"]
mod proofs;

use crate::maps::graph::{CanonicalGraph, SnapshotCoverage};
use crate::snapshot::s05::ReferenceOutcome;
use inventory_core::inventory::{Region, ResourceKey};

pub use decision::EdgeTopology;

#[derive(Clone, Copy, Debug)]
pub struct GlobalView<'graph, 'data> {
    graph: &'graph CanonicalGraph<'data>,
}

#[derive(Clone, Copy, Debug)]
pub struct GlobalNode<'data> {
    resource: &'data ResourceKey,
}

record! {
    #[derive(Clone, Copy, Debug)]
    pub struct GlobalEdge<'data> {
        relationship: &'data ReferenceOutcome<'data> => value,
        topology: EdgeTopology => value,
    }
}

#[must_use]
pub fn project_global<'graph, 'data>(
    graph: &'graph CanonicalGraph<'data>,
) -> GlobalView<'graph, 'data> {
    GlobalView { graph }
}

impl<'graph, 'data> GlobalView<'graph, 'data> {
    #[must_use]
    pub fn coverage(&self) -> SnapshotCoverage {
        self.graph.coverage()
    }

    pub fn nodes(
        &self,
    ) -> impl DoubleEndedIterator<Item = GlobalNode<'data>> + ExactSizeIterator + '_ {
        self.graph
            .nodes()
            .iter()
            .copied()
            .map(|resource| GlobalNode { resource })
    }

    pub fn edges(
        &self,
    ) -> impl DoubleEndedIterator<Item = GlobalEdge<'data>> + ExactSizeIterator + '_ {
        self.graph.edges().iter().copied().map(GlobalEdge::new)
    }
}

impl<'data> GlobalNode<'data> {
    #[must_use]
    pub fn resource(&self) -> &'data ResourceKey {
        self.resource
    }

    #[must_use]
    pub fn region(&self) -> &'data Region {
        &self.resource.region
    }
}

impl<'data> GlobalEdge<'data> {
    fn new(relationship: &'data ReferenceOutcome<'data>) -> Self {
        Self {
            relationship,
            topology: edge_topology(relationship),
        }
    }

    #[must_use]
    pub fn resolution_status(&self) -> crate::snapshot::s05::ResolutionStatus {
        self.relationship.resolution()
    }
}

#[must_use]
pub fn edge_topology(edge: &ReferenceOutcome<'_>) -> EdgeTopology {
    match (edge.claimed_resolution(), edge.resolution()) {
        (
            crate::snapshot::s05::Resolution::Resolved(target),
            crate::snapshot::s05::ResolutionStatus::VerifiedResolved,
        ) => decision::topology_for_edge_status(
            true,
            false,
            false,
            edge.from().region(),
            target.region(),
        ),
        (crate::snapshot::s05::Resolution::Resolved(_), _) => decision::topology_for_edge_status(
            false,
            false,
            false,
            edge.from().region(),
            edge.from().region(),
        ),
        (crate::snapshot::s05::Resolution::Ambiguous(_), _) => decision::topology_for_edge_status(
            false,
            true,
            false,
            edge.from().region(),
            edge.from().region(),
        ),
        (crate::snapshot::s05::Resolution::Unresolved, _) => decision::topology_for_edge_status(
            false,
            false,
            true,
            edge.from().region(),
            edge.from().region(),
        ),
    }
}

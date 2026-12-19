#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "layout/decision.rs"]
mod decision;

use super::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use crate::snapshot::s05::{ReferenceOutcome, Resolution, ResolutionStatus};
pub use decision::{MAX_LAYOUT_COLUMNS, MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Position<'a> {
    node: &'a inventory_core::inventory::ResourceKey,
    x: usize,
    y: usize,
}

impl<'a> Position<'a> {
    pub fn node(&self) -> &'a inventory_core::inventory::ResourceKey {
        self.node
    }

    pub fn x(&self) -> usize {
        self.x
    }

    pub fn y(&self) -> usize {
        self.y
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Layout<'a> {
    positions: Vec<Position<'a>>,
    routes: Vec<Route<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Route<'a> {
    edge: &'a ReferenceOutcome<'a>,
    source_index: usize,
    target_index: Option<usize>,
}

impl<'a> Route<'a> {
    pub fn edge(&self) -> &'a ReferenceOutcome<'a> {
        self.edge
    }

    pub fn source_index(&self) -> usize {
        self.source_index
    }

    pub fn target_index(&self) -> Option<usize> {
        self.target_index
    }
}

impl<'a> Layout<'a> {
    pub fn positions(&self) -> &[Position<'a>] {
        &self.positions
    }

    pub fn routes(&self) -> &[Route<'a>] {
        &self.routes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
pub enum LayoutError {
    #[cfg_attr(
        not(inventory_verus),
        error("layout has {actual} nodes; limit is {limit}")
    )]
    NodeLimitExceeded { actual: usize, limit: usize },
    #[cfg_attr(
        not(inventory_verus),
        error("layout has {actual} edges; limit is {limit}")
    )]
    EdgeLimitExceeded { actual: usize, limit: usize },
    #[cfg_attr(
        not(inventory_verus),
        error("layout input is not a valid canonical graph")
    )]
    GraphRejected,
    #[cfg_attr(
        not(inventory_verus),
        error("layout cannot represent snapshot coverage {0:?}")
    )]
    CoverageUnavailable(SnapshotCoverage),
    #[cfg_attr(not(inventory_verus), error("layout allocation failed"))]
    Allocation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.0@ == key.account.as_str().spec_bytes()
        && identity.1@ == key.region.as_str().spec_bytes()
        && identity.2@ == key.kind.as_str().spec_bytes()
        && identity.3@ == key.id.as_str().spec_bytes(),
))]
fn layout_node_identity(
    key: &inventory_core::inventory::ResourceKey,
) -> super::graph::decision::ResourceIdentity<'_> {
    super::graph::decision::identity_from_parts(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
}

#[cfg_attr(flux, flux::sig(fn(node_count: usize, edge_count: usize) -> bool[node_count <= MAX_LAYOUT_NODES && edge_count <= MAX_LAYOUT_EDGES]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (node_count <= MAX_LAYOUT_NODES && edge_count <= MAX_LAYOUT_EDGES),
))]
fn bounds_admitted(node_count: usize, edge_count: usize) -> bool {
    decision::bounds_admitted(node_count, edge_count)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(()) => node_count <= MAX_LAYOUT_NODES && edge_count <= MAX_LAYOUT_EDGES,
        Err(LayoutError::NodeLimitExceeded { actual, limit }) =>
            node_count > MAX_LAYOUT_NODES && actual == node_count && limit == MAX_LAYOUT_NODES,
        Err(LayoutError::EdgeLimitExceeded { actual, limit }) =>
            node_count <= MAX_LAYOUT_NODES && edge_count > MAX_LAYOUT_EDGES
                && actual == edge_count && limit == MAX_LAYOUT_EDGES,
        Err(LayoutError::Allocation)
        | Err(LayoutError::GraphRejected)
        | Err(LayoutError::CoverageUnavailable(_)) => false,
    },
))]
fn check_limits(node_count: usize, edge_count: usize) -> Result<(), LayoutError> {
    if !bounds_admitted(node_count, edge_count) {
        return if node_count > MAX_LAYOUT_NODES {
            Err(LayoutError::NodeLimitExceeded {
                actual: node_count,
                limit: MAX_LAYOUT_NODES,
            })
        } else {
            Err(LayoutError::EdgeLimitExceeded {
                actual: edge_count,
                limit: MAX_LAYOUT_EDGES,
            })
        };
    }
    Ok(())
}

#[cfg(inventory_verus)]
macro_rules! layout_items {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! layout_items {
    ($($item:item)*) => { $($item)* };
}

macro_rules! layout_core {
    ([$($loop_spec:tt)*], [$($edge_loop_spec:tt)*]) => {
        layout_items! {
            #[cfg_attr(inventory_verus, verus_verify)]
            #[cfg_attr(inventory_verus, verus_spec(result => requires
                super::graph::decision::identity_proofs::ordered_rows_admitted(
                    graph.nodes()@,
                    layout_node_identity,
                ),
                ensures match result {
                    Ok(layout) => layout.positions@.len() == graph.nodes()@.len()
                        && layout.routes@.len() == graph.edges()@.len()
                        && forall|i: int| #![trigger layout.routes@[i], graph.edges()@[i]]
                            0 <= i < layout.routes@.len()
                                ==> layout.routes@[i].edge == graph.edges()[i]
                                    && layout.routes@[i].source_index < graph.nodes().len()
                                    && super::graph::decision::identity_view(layout_node_identity(
                                        graph.nodes()[layout.routes@[i].source_index as int]
                                    )) == super::graph::decision::identity_view(
                                        super::graph::endpoint_identity(graph.edges()[i].from())
                                    )
                                && match layout.routes@[i].target_index {
                                    Some(target_index) => match graph.edges()[i].claimed_resolution() {
                                        Resolution::Resolved(target) => target_index < graph.nodes().len()
                                            && graph.edges()[i].resolution()
                                                == crate::snapshot::s05::ResolutionStatus::VerifiedResolved
                                            && super::graph::decision::identity_view(layout_node_identity(
                                                graph.nodes()[target_index as int]
                                            )) == super::graph::decision::identity_view(
                                                super::graph::endpoint_identity(*target)
                                            ),
                                        Resolution::Ambiguous(_) | Resolution::Unresolved => false,
                                    },
                                    None => graph.edges()[i].resolution()
                                        != crate::snapshot::s05::ResolutionStatus::VerifiedResolved,
                                }
                        && forall|i: int| #![trigger layout.positions@[i], graph.nodes()@[i]]
                            0 <= i < layout.positions@.len()
                                ==> super::graph::decision::identity_view(layout_node_identity(layout.positions@[i].node))
                                    == super::graph::decision::identity_view(layout_node_identity(graph.nodes()[i]))
                                    && layout.positions@[i].x == i % MAX_LAYOUT_COLUMNS as int
                                    && layout.positions@[i].y == i / MAX_LAYOUT_COLUMNS as int
                                    && (i == 0 || super::graph::decision::identity_less(
                                        super::graph::decision::identity_view(layout_node_identity(layout.positions@[i - 1].node)),
                                        super::graph::decision::identity_view(layout_node_identity(layout.positions@[i].node)),
                                    )),
                    Err(LayoutError::NodeLimitExceeded { actual, limit }) =>
                        graph.nodes().len() > MAX_LAYOUT_NODES
                            && actual == graph.nodes().len() && limit == MAX_LAYOUT_NODES,
                    Err(LayoutError::EdgeLimitExceeded { actual, limit }) =>
                        graph.nodes().len() <= MAX_LAYOUT_NODES
                            && graph.edges().len() > MAX_LAYOUT_EDGES
                            && actual == graph.edges().len() && limit == MAX_LAYOUT_EDGES,
                    Err(LayoutError::Allocation) =>
                        graph.nodes().len() <= MAX_LAYOUT_NODES
                            && graph.edges().len() <= MAX_LAYOUT_EDGES,
                    Err(LayoutError::GraphRejected)
                    | Err(LayoutError::CoverageUnavailable(_)) => false,
                },
            ))]
            fn layout_canonical<'a>(graph: &CanonicalGraph<'a>) -> Result<Layout<'a>, LayoutError> {
                check_limits(graph.nodes().len(), graph.edges().len())?;
                let nodes = graph.nodes();
                let mut positions = Vec::new();
                positions
                    .try_reserve_exact(nodes.len())
                    .map_err(|_| LayoutError::Allocation)?;
                let mut routes = Vec::new();
                routes
                    .try_reserve_exact(graph.edges().len())
                    .map_err(|_| LayoutError::Allocation)?;

                let mut index = 0usize;
                while index < nodes.len()
                    $($loop_spec)*
                {
                    let Some(&node) = nodes.get(index) else {
                        return Err(LayoutError::Allocation);
                    };
                    let (x, y) = decision::point_for_index(index);
                    positions.push(Position { node, x, y });
                    let Some(next_index) = index.checked_add(1) else {
                        return Err(LayoutError::Allocation);
                    };
                    index = next_index;
                }

                let mut edge_index = 0usize;
                while edge_index < graph.edges().len()
                    $($edge_loop_spec)*
                {
                    let Some(&edge) = graph.edges().get(edge_index) else {
                        return Err(LayoutError::Allocation);
                    };
                    let claimed_target = match edge.claimed_resolution() {
                        Resolution::Resolved(target) => Some(super::graph::endpoint_identity(*target)),
                        Resolution::Ambiguous(_) | Resolution::Unresolved => None,
                    };
                    let Some((source_index, target_index)) =
                        super::graph::decision::route_indices(
                            nodes,
                            super::graph::endpoint_identity(edge.from()),
                            claimed_target,
                            edge.resolution() == ResolutionStatus::VerifiedResolved,
                            layout_node_identity,
                        )
                    else {
                        return Err(LayoutError::GraphRejected);
                    };
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(routes@.len() == edge_index);
                        assert(routes@.len() < graph.edges()@.len());
                        assert(graph.edges()[routes@.len() as int] == edge);
                        assert(forall|i: int| #![trigger routes@[i], graph.edges()@[i]]
                            0 <= i < routes@.len()
                                ==> routes@[i].edge == graph.edges()[i]
                                    && routes@[i].source_index < positions@.len()
                                    && super::graph::decision::identity_view(layout_node_identity(
                                        positions@[routes@[i].source_index as int].node
                                    )) == super::graph::decision::identity_view(
                                        super::graph::endpoint_identity(graph.edges()[i].from())
                                    )
                                    && match routes@[i].target_index {
                                        Some(target_index) => match graph.edges()[i].claimed_resolution() {
                                            Resolution::Resolved(target) => target_index < positions@.len()
                                                && graph.edges()[i].resolution() == ResolutionStatus::VerifiedResolved
                                                && super::graph::decision::identity_view(layout_node_identity(
                                                    positions@[target_index as int].node
                                                )) == super::graph::decision::identity_view(
                                                    super::graph::endpoint_identity(*target)
                                                ),
                                            Resolution::Ambiguous(_) | Resolution::Unresolved => false,
                                        },
                                        None => graph.edges()[i].resolution() != ResolutionStatus::VerifiedResolved,
                                    });
                        assert(source_index < positions@.len());
                        assert(super::graph::decision::identity_view(layout_node_identity(
                            positions@[source_index as int].node
                        )) == super::graph::decision::identity_view(
                            super::graph::endpoint_identity(edge.from())
                        ));
                        match target_index {
                            Some(index) => {
                                if let Some(target) = claimed_target {
                                    assert(index < positions@.len());
                                    assert(super::graph::decision::identity_view(layout_node_identity(
                                        positions@[index as int].node
                                    )) == super::graph::decision::identity_view(target));
                                }
                            }
                            None => {
                                assert(edge.resolution() != ResolutionStatus::VerifiedResolved);
                            }
                        }
                    }
                    routes.push(Route { edge, source_index, target_index });
                    let Some(next_edge_index) = edge_index.checked_add(1) else {
                        return Err(LayoutError::Allocation);
                    };
                    edge_index = next_edge_index;
                }

                Ok(Layout { positions, routes })
            }
        }
    };
}

#[cfg(inventory_verus)]
layout_core! {
    [
        invariant
            index <= nodes@.len(),
            super::graph::decision::identity_proofs::ordered_rows_admitted(
                graph.nodes()@,
                layout_node_identity,
            ),
            positions@.len() == index,
            forall|i: int| #![trigger positions@[i], nodes@[i]]
                0 <= i < index
                    ==> positions@[i].node == nodes@[i]
                        && positions@[i].x == i % MAX_LAYOUT_COLUMNS as int
                        && positions@[i].y == i / MAX_LAYOUT_COLUMNS as int,
        decreases nodes@.len() - index,
    ],
    [
            invariant edge_index <= graph.edges()@.len(),
            positions@.len() == graph.nodes()@.len(),
            forall|i: int| #![trigger positions@[i], graph.nodes()@[i]]
                0 <= i < positions@.len() ==> positions@[i].node == graph.nodes()[i],
            super::graph::decision::identity_proofs::ordered_rows_admitted(
                graph.nodes()@,
                layout_node_identity,
            ),
            routes@.len() == edge_index,
            forall|i: int| #![trigger routes@[i], graph.edges()@[i]] 0 <= i < edge_index
                ==> routes@[i].edge == graph.edges()[i]
                    && routes@[i].source_index < positions@.len()
                    && super::graph::decision::identity_view(layout_node_identity(
                        positions@[routes@[i].source_index as int].node
                    )) == super::graph::decision::identity_view(
                        super::graph::endpoint_identity(graph.edges()[i].from())
                    )
                    && match routes@[i].target_index {
                        Some(target_index) => match graph.edges()[i].claimed_resolution() {
                            Resolution::Resolved(target) => target_index < positions@.len()
                                && graph.edges()[i].resolution() == ResolutionStatus::VerifiedResolved
                                && super::graph::decision::identity_view(layout_node_identity(
                                    positions@[target_index as int].node
                                )) == super::graph::decision::identity_view(
                                    super::graph::endpoint_identity(*target)
                                ),
                            Resolution::Ambiguous(_) | Resolution::Unresolved => false,
                        },
                        None => graph.edges()[i].resolution() != ResolutionStatus::VerifiedResolved,
                    },
        decreases graph.edges()@.len() - edge_index,
    ]
}

#[cfg(not(inventory_verus))]
layout_core! { [], [] }

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(layout) => input.coverage == SnapshotCoverage::Complete
            && input.nodes.len() <= MAX_LAYOUT_NODES
            && input.edges.len() <= MAX_LAYOUT_EDGES
            && layout.positions@.len() == input.nodes@.len()
            && forall|i: int| #![trigger layout.positions@[i]]
                0 <= i < layout.positions@.len()
                    ==> layout.positions@[i].x == i % MAX_LAYOUT_COLUMNS as int
                        && layout.positions@[i].y == i / MAX_LAYOUT_COLUMNS as int
                        && exists|j: int| #![trigger input.nodes@[j]]
                            0 <= j < input.nodes@.len()
                                && super::graph::decision::identity_view(layout_node_identity(layout.positions@[i].node))
                                    == super::graph::decision::identity_view(layout_node_identity(&input.nodes@[j]))
            && forall|i: int, j: int|
                #![trigger layout.positions@[i], layout.positions@[j]]
                0 <= i < j < layout.positions@.len()
                    ==> super::graph::decision::identity_less(
                        super::graph::decision::identity_view(layout_node_identity(layout.positions@[i].node)),
                        super::graph::decision::identity_view(layout_node_identity(layout.positions@[j].node)),
                    )
            && forall|j: int| #![trigger input.nodes@[j]]
                0 <= j < input.nodes@.len()
                    ==> exists|i: int| #![trigger layout.positions@[i]]
                        0 <= i < layout.positions@.len()
                            && super::graph::decision::identity_view(layout_node_identity(layout.positions@[i].node))
                                == super::graph::decision::identity_view(layout_node_identity(&input.nodes@[j])),
        Err(LayoutError::NodeLimitExceeded { actual, limit }) =>
            input.nodes.len() > MAX_LAYOUT_NODES
                && actual == input.nodes.len() && limit == MAX_LAYOUT_NODES,
        Err(LayoutError::EdgeLimitExceeded { actual, limit }) =>
            input.nodes.len() <= MAX_LAYOUT_NODES
                && input.edges.len() > MAX_LAYOUT_EDGES
                && actual == input.edges.len() && limit == MAX_LAYOUT_EDGES,
        Err(LayoutError::CoverageUnavailable(coverage)) =>
            input.nodes.len() <= MAX_LAYOUT_NODES
                && input.edges.len() <= MAX_LAYOUT_EDGES
                && input.coverage != SnapshotCoverage::Complete
                && coverage == input.coverage,
        Err(LayoutError::GraphRejected) | Err(LayoutError::Allocation) =>
            input.coverage == SnapshotCoverage::Complete
                && input.nodes.len() <= MAX_LAYOUT_NODES
                && input.edges.len() <= MAX_LAYOUT_EDGES,
    },
))]
pub fn layout<'a>(input: &SnapshotEvidence<'a>) -> Result<Layout<'a>, LayoutError> {
    check_limits(input.nodes.len(), input.edges.len())?;
    if input.coverage != SnapshotCoverage::Complete {
        return Err(LayoutError::CoverageUnavailable(input.coverage));
    }
    let graph = CanonicalGraph::from_snapshot(input).map_err(|error| match error {
        GraphError::NodeLimitExceeded { actual, limit } => {
            LayoutError::NodeLimitExceeded { actual, limit }
        }
        GraphError::EdgeLimitExceeded { actual, limit } => {
            LayoutError::EdgeLimitExceeded { actual, limit }
        }
        GraphError::CoverageUnavailable(coverage) => LayoutError::CoverageUnavailable(coverage),
        GraphError::Allocation => LayoutError::Allocation,
        _ => LayoutError::GraphRejected,
    })?;
    layout_canonical(&graph)
}

pub fn layout_graph<'a>(graph: &CanonicalGraph<'a>) -> Result<Layout<'a>, LayoutError> {
    check_limits(graph.nodes().len(), graph.edges().len())?;
    if graph.coverage() != SnapshotCoverage::Complete {
        return Err(LayoutError::CoverageUnavailable(graph.coverage()));
    }
    layout_canonical(graph)
}

pub fn layout_published<'a>(
    publication: &GraphPublication<'a>,
) -> Result<Option<Layout<'a>>, LayoutError> {
    publication.get().map(layout_graph).transpose()
}

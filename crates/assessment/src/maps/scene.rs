use super::aggregation::{
    AggregateError, AggregateProjectionNode, AggregateProjectionRoute, AggregatedView,
    AggregationProjection, AggregationPublication,
};
use super::financial::{FinancialPublication, FinancialView};
use super::graph::{CanonicalGraph, GraphPublication};
use super::layout::{Layout, LayoutError, Position, Route, layout_graph};
use crate::snapshot::s05::ReferenceOutcome;
use inventory_core::inventory::ResourceKey;

pub struct SceneNode<'s, 'g> {
    position: &'s Position<'g>,
}

impl<'s, 'g> SceneNode<'s, 'g> {
    pub fn identity(&self) -> &'g ResourceKey {
        self.position.node()
    }

    pub fn x(&self) -> usize {
        self.position.x()
    }

    pub fn y(&self) -> usize {
        self.position.y()
    }
}

#[derive(Clone, Copy)]
pub struct SceneRoute<'s, 'g> {
    edge: &'g ReferenceOutcome<'g>,
    source: Option<&'s Position<'g>>,
    destination: Option<&'s Position<'g>>,
}

impl<'s, 'g> SceneRoute<'s, 'g> {
    pub fn edge(&self) -> &'g ReferenceOutcome<'g> {
        self.edge
    }

    pub fn source(&self) -> Option<&'s Position<'g>> {
        self.source
    }

    pub fn destination(&self) -> Option<&'s Position<'g>> {
        self.destination
    }

    pub fn resolution(&self) -> crate::snapshot::s05::ResolutionStatus {
        self.edge.resolution()
    }
}

pub struct ExportScene<'g> {
    layout: Layout<'g>,
    financial: Option<&'g FinancialView<'g>>,
}

pub struct AggregationScene<'v, 'a, 'g> {
    projection: AggregationProjection<'v, 'a, 'g>,
}

impl<'a, 'g> AggregatedView<'a, 'g> {
    pub fn prepare_scene(&self) -> Result<AggregationScene<'_, 'a, 'g>, AggregateError> {
        Ok(AggregationScene {
            projection: self.project()?,
        })
    }
}

impl<'a, 'g> AggregationPublication<'a, 'g> {
    pub fn prepare_scene<'v>(
        &'v self,
    ) -> Result<Option<AggregationScene<'v, 'a, 'g>>, AggregateError> {
        match self.project()? {
            Some(projection) => Ok(Some(AggregationScene { projection })),
            None => Ok(None),
        }
    }
}

impl<'v, 'a, 'g> AggregationScene<'v, 'a, 'g> {
    pub fn nodes(&self) -> &[AggregateProjectionNode<'v, 'a, 'g>] {
        self.projection.nodes()
    }

    pub fn routes(&self) -> &[AggregateProjectionRoute<'a>] {
        self.projection.routes()
    }

    pub fn coverage(&self) -> super::graph::SnapshotCoverage {
        self.projection.coverage()
    }

    pub fn unresolved_edges(&self) -> usize {
        self.projection.unresolved_edges()
    }
}

pub fn prepare_aggregated_scene<'v, 'a, 'g>(
    view: &'v AggregatedView<'a, 'g>,
) -> Result<AggregationScene<'v, 'a, 'g>, AggregateError> {
    view.prepare_scene()
}

pub fn prepare_published_aggregated_scene<'v, 'a, 'g>(
    publication: &'v AggregationPublication<'a, 'g>,
) -> Result<Option<AggregationScene<'v, 'a, 'g>>, AggregateError> {
    publication.prepare_scene()
}

impl<'g> ExportScene<'g> {
    pub fn layout(&self) -> &Layout<'g> {
        &self.layout
    }

    pub fn financial(&self) -> Option<&FinancialView<'g>> {
        self.financial
    }

    pub fn nodes(&self) -> impl Iterator<Item = SceneNode<'_, 'g>> + '_ {
        self.layout
            .positions()
            .iter()
            .map(|position| SceneNode { position })
    }

    pub fn routes(&self) -> impl Iterator<Item = SceneRoute<'_, 'g>> + '_ {
        self.layout
            .routes()
            .iter()
            .map(|route: &Route<'g>| SceneRoute {
                edge: route.edge(),
                source: self.layout.positions().get(route.source_index()),
                destination: route
                    .target_index()
                    .and_then(|index| self.layout.positions().get(index)),
            })
    }
}

pub fn prepare_scene<'g>(graph: &CanonicalGraph<'g>) -> Result<ExportScene<'g>, LayoutError> {
    let layout = layout_graph(graph)?;
    Ok(ExportScene {
        layout,
        financial: None,
    })
}

/// Attach the actual financial projection to the same laid-out scene consumed
/// by the Mermaid exporter. The graph's coverage, nodes, edges, verification
/// proof metadata, and evidence must exactly match the projection binding.
/// Borrows shorten to the scene lifetime; no view or layout is cloned and
/// graph-only scenes are unchanged.
pub fn prepare_financial_scene<'scene, 'data>(
    view: &'scene FinancialView<'data>,
    graph: &CanonicalGraph<'data>,
) -> Result<ExportScene<'scene>, LayoutError>
where
    'data: 'scene,
{
    if !view.is_bound_to_graph(graph) {
        return Err(LayoutError::GraphRejected);
    }
    let layout = layout_graph(graph)?;
    Ok(ExportScene {
        layout,
        financial: Some(view),
    })
}

pub fn prepare_published_financial_scene<'scene, 'data>(
    publication: &'scene FinancialPublication<'data>,
    graph: &CanonicalGraph<'data>,
) -> Result<Option<ExportScene<'scene>>, LayoutError>
where
    'data: 'scene,
{
    publication
        .get()
        .map(|view| prepare_financial_scene(view, graph))
        .transpose()
}

pub fn prepare_published_scene<'g>(
    publication: &GraphPublication<'g>,
) -> Result<Option<ExportScene<'g>>, LayoutError> {
    publication.get().map(prepare_scene).transpose()
}

mod decision;
use super::budget::{BudgetInput, BudgetLimits, BudgetResource, estimate_budget};
use super::graph::{CanonicalGraph, SnapshotCoverage, decision as graph_decision};
use crate::snapshot::s05::{ReferenceOutcome, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const AGGREGATION_MEMBER_THRESHOLD: usize = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AggregationPolicy {
    pub member_threshold: usize,
    pub budget_limits: BudgetLimits,
}

impl Default for AggregationPolicy {
    fn default() -> Self {
        Self {
            member_threshold: AGGREGATION_MEMBER_THRESHOLD,
            budget_limits: BudgetLimits {
                max_nodes: super::layout::MAX_LAYOUT_NODES,
                max_edges: super::layout::MAX_LAYOUT_EDGES,
                max_labels: usize::MAX,
                max_output_items: usize::MAX,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AggregationBudget {
    pub nodes: usize,
    pub edges: usize,
    pub labels: usize,
    pub output_items: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AggregationSummary {
    pub unresolved_edges: usize,
    pub incomplete_coverage: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AggregateNode<'a, 'g> {
    members: &'g [&'a ResourceKey],
    summary: AggregationSummary,
}

impl<'a, 'g> AggregateNode<'a, 'g> {
    pub fn members(&self) -> &'g [&'a ResourceKey] {
        self.members
    }

    pub fn count(&self) -> usize {
        self.members.len()
    }

    pub fn summary(&self) -> AggregationSummary {
        self.summary
    }
}

#[derive(Debug, PartialEq)]
pub enum AggregatedItem<'a, 'g> {
    Individual(&'a ResourceKey),
    Aggregate(AggregateNode<'a, 'g>),
}

#[derive(Debug, PartialEq)]
pub struct AggregatedView<'a, 'g> {
    source_graph: &'g CanonicalGraph<'a>,
    members: &'g [&'a ResourceKey],
    items: Vec<AggregatedItem<'a, 'g>>,
    budget: AggregationBudget,
    coverage: SnapshotCoverage,
    unresolved_edges: usize,
}

impl<'a, 'g> AggregatedView<'a, 'g> {
    pub fn source_graph(&self) -> &'g CanonicalGraph<'a> {
        self.source_graph
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        self.source_graph.edges()
    }

    pub fn items(&self) -> &[AggregatedItem<'a, 'g>] {
        &self.items
    }

    pub fn budget(&self) -> AggregationBudget {
        self.budget
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    pub fn unresolved_edges(&self) -> usize {
        self.unresolved_edges
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn members(&self) -> &[&'a ResourceKey] {
        self.members
    }

    pub fn project(&self) -> Result<AggregationProjection<'_, 'a, 'g>, AggregateError> {
        AggregationProjection::new(self)
    }

    pub fn publish(
        &self,
        publication: &mut AggregationPublication<'a, 'g>,
    ) -> Result<(), AggregateError> {
        publication.publish(self)
    }
}

#[derive(Debug)]
pub struct AggregateProjectionNode<'v, 'a, 'g> {
    item: &'v AggregatedItem<'a, 'g>,
    x: usize,
    y: usize,
}

impl<'v, 'a, 'g> AggregateProjectionNode<'v, 'a, 'g> {
    pub fn item(&self) -> &'v AggregatedItem<'a, 'g> {
        self.item
    }

    pub fn x(&self) -> usize {
        self.x
    }

    pub fn y(&self) -> usize {
        self.y
    }
}

#[derive(Debug)]
pub struct AggregateProjectionRoute<'a> {
    edge: &'a ReferenceOutcome<'a>,
    source_index: usize,
    destination_index: Option<usize>,
}

impl<'a> AggregateProjectionRoute<'a> {
    pub fn edge(&self) -> &'a ReferenceOutcome<'a> {
        self.edge
    }

    pub fn source_index(&self) -> usize {
        self.source_index
    }

    pub fn destination_index(&self) -> Option<usize> {
        self.destination_index
    }
}

#[derive(Debug, Default)]
pub struct AggregationPublication<'a, 'g> {
    view: Option<AggregatedView<'a, 'g>>,
}

impl<'a, 'g> AggregationPublication<'a, 'g> {
    pub fn replace(
        &mut self,
        graph: &'g CanonicalGraph<'a>,
        policy: &AggregationPolicy,
    ) -> Result<(), AggregateError> {
        self.view = None;
        let replacement = aggregate_view(graph, policy)?;
        self.publish(&replacement)
    }

    pub fn publish(&mut self, view: &AggregatedView<'a, 'g>) -> Result<(), AggregateError> {
        self.view = None;
        let mut items = reserve(view.items().len())?;
        items.extend(view.items().iter().map(clone_item));
        self.view = Some(AggregatedView {
            source_graph: view.source_graph,
            members: view.members,
            items,
            budget: view.budget,
            coverage: view.coverage,
            unresolved_edges: view.unresolved_edges,
        });
        Ok(())
    }

    pub fn get(&self) -> Option<&AggregatedView<'a, 'g>> {
        self.view.as_ref()
    }

    pub fn project(&self) -> Result<Option<AggregationProjection<'_, 'a, 'g>>, AggregateError> {
        self.get().map(AggregatedView::project).transpose()
    }
}

fn clone_item<'a, 'g>(item: &AggregatedItem<'a, 'g>) -> AggregatedItem<'a, 'g> {
    match item {
        AggregatedItem::Individual(key) => AggregatedItem::Individual(key),
        AggregatedItem::Aggregate(group) => AggregatedItem::Aggregate(AggregateNode {
            members: group.members,
            summary: group.summary,
        }),
    }
}

#[derive(Debug)]
pub struct AggregationProjection<'v, 'a, 'g> {
    nodes: Vec<AggregateProjectionNode<'v, 'a, 'g>>,
    routes: Vec<AggregateProjectionRoute<'a>>,
    coverage: SnapshotCoverage,
    unresolved_edges: usize,
}

impl<'v, 'a, 'g> AggregationProjection<'v, 'a, 'g> {
    pub fn nodes(&self) -> &[AggregateProjectionNode<'v, 'a, 'g>] {
        &self.nodes
    }

    pub fn routes(&self) -> &[AggregateProjectionRoute<'a>] {
        &self.routes
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    pub fn unresolved_edges(&self) -> usize {
        self.unresolved_edges
    }
}
impl<'v, 'a, 'g> AggregationProjection<'v, 'a, 'g> {
    fn new(view: &'v AggregatedView<'a, 'g>) -> Result<Self, AggregateError> {
        let mut nodes = reserve(view.items().len())?;
        for (index, item) in view.items().iter().enumerate() {
            let Some(x) = index.checked_rem(super::layout::MAX_LAYOUT_COLUMNS) else {
                return Err(AggregateError::Allocation);
            };
            let Some(y) = index.checked_div(super::layout::MAX_LAYOUT_COLUMNS) else {
                return Err(AggregateError::Allocation);
            };
            nodes.push(AggregateProjectionNode { item, x, y });
        }
        let mut routes = reserve(view.edges().len())?;
        for edge in view.edges() {
            let from = edge.from();
            let source_index = projection_index(view.items(), endpoint_identity(from))
                .ok_or(AggregateError::GraphRejected)?;
            let destination_index = match edge.claimed_resolution() {
                crate::snapshot::s05::Resolution::Resolved(target)
                    if edge.resolution() == ResolutionStatus::VerifiedResolved =>
                {
                    Some(
                        projection_index(view.items(), endpoint_identity(*target))
                            .ok_or(AggregateError::GraphRejected)?,
                    )
                }
                _ => None,
            };
            routes.push(AggregateProjectionRoute {
                edge,
                source_index,
                destination_index,
            });
        }
        Ok(Self {
            nodes,
            routes,
            coverage: view.coverage(),
            unresolved_edges: view.unresolved_edges(),
        })
    }
}

fn endpoint_identity(
    endpoint: crate::snapshot::s05::Endpoint<'_>,
) -> graph_decision::ResourceIdentity<'_> {
    graph_decision::identity_from_parts(
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    )
}

fn projection_index<'a, 'g>(
    items: &[AggregatedItem<'a, 'g>],
    identity: graph_decision::ResourceIdentity<'_>,
) -> Option<usize> {
    items.iter().position(|item| match item {
        AggregatedItem::Individual(key) => node_identity(key) == identity,
        AggregatedItem::Aggregate(group) => group
            .members()
            .binary_search_by(|key| node_identity(key).cmp(&identity))
            .is_ok(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AggregateError {
    #[error("aggregation policy threshold must be nonzero")]
    ZeroThreshold,
    #[error("canonical graph identities are not strictly ordered")]
    GraphRejected,
    #[error("aggregation budget rejected: {0:?}")]
    Budget(BudgetResource),
    #[error("aggregation allocation failed")]
    Allocation,
}

fn node_identity(key: &ResourceKey) -> graph_decision::ResourceIdentity<'_> {
    (
        key.account.as_str().as_bytes(),
        key.region.as_str().as_bytes(),
        key.kind.as_str().as_bytes(),
        key.id.as_str().as_bytes(),
    )
}

fn scope_equal(left: &ResourceKey, right: &ResourceKey) -> bool {
    left.account == right.account && left.region == right.region && left.kind == right.kind
}

fn scope_end(nodes: &[&ResourceKey], start: usize) -> usize {
    let Some(first) = nodes.get(start) else {
        return start;
    };
    let Some(mut end) = start.checked_add(1) else {
        return start;
    };
    while let Some(candidate) = nodes.get(end) {
        if !scope_equal(first, candidate) {
            break;
        }
        let Some(next) = end.checked_add(1) else {
            break;
        };
        end = next;
    }
    end
}

fn reserve<T>(capacity: usize) -> Result<Vec<T>, AggregateError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(capacity)
        .map_err(|_| AggregateError::Allocation)?;
    Ok(values)
}

fn map_budget_error(error: super::budget::BudgetError) -> AggregateError {
    match error {
        super::budget::BudgetError::LimitExceeded { resource, .. } => {
            AggregateError::Budget(resource)
        }
        super::budget::BudgetError::ArithmeticOverflow => {
            AggregateError::Budget(BudgetResource::OutputItems)
        }
    }
}

pub fn aggregate_view<'a, 'g>(
    view: &'g CanonicalGraph<'a>,
    policy: &AggregationPolicy,
) -> Result<AggregatedView<'a, 'g>, AggregateError> {
    if policy.member_threshold == 0 {
        return Err(AggregateError::ZeroThreshold);
    }
    let (output_nodes, budget) = validate_budget(view, policy)?;
    let nodes = view.nodes();
    let mut items = reserve(output_nodes)?;
    let mut cursor = 0usize;
    while cursor < nodes.len() {
        let end = scope_end(nodes, cursor);
        let member_count = end
            .checked_sub(cursor)
            .ok_or(AggregateError::GraphRejected)?;
        let unresolved_sources =
            if decision::threshold_admitted(member_count, policy.member_threshold) {
                unresolved_for_scope(view.edges(), nodes, cursor, end)
                    .ok_or(AggregateError::GraphRejected)?
            } else {
                0
            };
        let incomplete_coverage = view.coverage() != SnapshotCoverage::Complete;
        let Some(step) = decision::production_projection_step(
            cursor,
            end,
            policy.member_threshold,
            unresolved_sources,
            incomplete_coverage,
        ) else {
            return Err(AggregateError::GraphRejected);
        };
        let Some(members) = nodes.get(step.source_start..step.source_end) else {
            return Err(AggregateError::GraphRejected);
        };
        let Some(source_len) = step.source_end.checked_sub(step.source_start) else {
            return Err(AggregateError::GraphRejected);
        };
        if !decision::production_partition_conserves_members(step, policy.member_threshold)
            || members.len() != source_len
        {
            return Err(AggregateError::GraphRejected);
        }
        if step.aggregate {
            if members.len() < policy.member_threshold {
                return Err(AggregateError::GraphRejected);
            }
            items.push(AggregatedItem::Aggregate(AggregateNode {
                members,
                summary: AggregationSummary {
                    unresolved_edges: step.unresolved_summary,
                    incomplete_coverage: step.incomplete_coverage,
                },
            }));
        } else {
            for member in members {
                items.push(AggregatedItem::Individual(member));
            }
        }
        cursor = step.next_cursor;
    }
    let unresolved_edges = count_unresolved(view.edges());
    let projected_members = items.iter().try_fold(0usize, |total, item| {
        let count = match item {
            AggregatedItem::Individual(_) => 1,
            AggregatedItem::Aggregate(group) => group.count(),
        };
        total.checked_add(count)
    });
    if projected_members != Some(nodes.len()) {
        return Err(AggregateError::GraphRejected);
    }
    Ok(AggregatedView {
        source_graph: view,
        members: view.nodes(),
        items,
        budget,
        coverage: view.coverage(),
        unresolved_edges,
    })
}

fn validate_budget(
    view: &CanonicalGraph<'_>,
    policy: &AggregationPolicy,
) -> Result<(usize, AggregationBudget), AggregateError> {
    let nodes = view.nodes();
    let mut cursor = 0usize;
    let mut output_nodes = 0usize;
    while cursor < nodes.len() {
        let end = scope_end(nodes, cursor);
        let Some(step) =
            decision::production_projection_step(cursor, end, policy.member_threshold, 0, false)
        else {
            return Err(AggregateError::GraphRejected);
        };
        output_nodes = output_nodes
            .checked_add(1)
            .ok_or(AggregateError::Budget(BudgetResource::Nodes))?;
        cursor = step.next_cursor;
    }
    let estimate = estimate_budget(
        BudgetInput {
            nodes: output_nodes,
            edges: view.edges().len(),
            labels: total_label_bytes(nodes)?,
        },
        policy.budget_limits,
    )
    .map_err(map_budget_error)?;
    Ok((
        output_nodes,
        AggregationBudget {
            nodes: estimate.nodes,
            edges: estimate.edges,
            labels: estimate.labels,
            output_items: estimate.output_items,
        },
    ))
}

fn total_label_bytes(nodes: &[&ResourceKey]) -> Result<usize, AggregateError> {
    nodes.iter().try_fold(0usize, |total, node| {
        total
            .checked_add(node.account.as_str().len())
            .and_then(|sum| sum.checked_add(node.region.as_str().len()))
            .and_then(|sum| sum.checked_add(node.kind.as_str().len()))
            .and_then(|sum| sum.checked_add(node.id.as_str().len()))
            .ok_or(AggregateError::Budget(BudgetResource::Labels))
    })
}

fn count_unresolved(edges: &[&ReferenceOutcome<'_>]) -> usize {
    edges
        .iter()
        .filter(|edge| edge.resolution() != ResolutionStatus::VerifiedResolved)
        .count()
}

fn unresolved_for_scope(
    edges: &[&ReferenceOutcome<'_>],
    nodes: &[&ResourceKey],
    start: usize,
    end: usize,
) -> Option<usize> {
    let members = nodes.get(start..end)?;
    Some(unresolved_for_group(edges, members))
}

fn unresolved_for_group(edges: &[&ReferenceOutcome<'_>], members: &[&ResourceKey]) -> usize {
    edges
        .iter()
        .filter(|edge| {
            edge.resolution() != ResolutionStatus::VerifiedResolved
                && endpoint_in_group(edge.from(), members)
        })
        .count()
}

fn endpoint_in_group(
    endpoint: crate::snapshot::s05::Endpoint<'_>,
    members: &[&ResourceKey],
) -> bool {
    members
        .binary_search_by(|member| {
            (
                member.account.as_str().as_bytes(),
                member.region.as_str().as_bytes(),
                member.kind.as_str().as_bytes(),
                member.id.as_str().as_bytes(),
            )
                .cmp(&(
                    endpoint.account().as_bytes(),
                    endpoint.region().as_bytes(),
                    endpoint.kind().as_bytes(),
                    endpoint.id().as_bytes(),
                ))
        })
        .is_ok()
}

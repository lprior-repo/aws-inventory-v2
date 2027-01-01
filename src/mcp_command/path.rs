use inventory_core::inventory::ResourceKey;
use inventory_read::model::{GraphEdge, GraphNode};
use std::collections::BTreeSet;

pub(super) const MAX_PATH_DEPTH: usize = 3;
pub(super) const FRONTIER_BATCH: usize = inventory_read::model::FRONTIER_BATCH;
pub(super) const MAX_FRONTIER_EDGES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PathStep {
    pub(super) key: ResourceKey,
    pub(super) parent: Option<(usize, usize)>,
    pub(super) depth: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct FrontierExpansion {
    pub(super) following: Vec<usize>,
    pub(super) incomplete: bool,
}

impl FrontierExpansion {
    pub(super) fn new() -> Self {
        Self::default()
    }
}

pub(super) struct BatchPages<'a> {
    pub(super) nodes: &'a [GraphNode],
    pub(super) outgoing: &'a [(Vec<GraphEdge>, bool)],
    pub(super) incoming: &'a [(Vec<GraphEdge>, bool)],
}

pub(super) struct PathSearch {
    steps: Vec<PathStep>,
    edges: Vec<GraphEdge>,
    visited: BTreeSet<ResourceKey>,
    frontier: Vec<usize>,
    target: ResourceKey,
    max_rows: usize,
    incomplete: bool,
}

impl PathSearch {
    pub(super) fn new(
        from_key: ResourceKey,
        target: ResourceKey,
        max_rows: usize,
    ) -> Result<Self, String> {
        let mut steps = Vec::new();
        steps
            .try_reserve_exact(max_rows.saturating_add(1).min(64))
            .map_err(|error| error.to_string())?;
        steps.push(PathStep {
            key: from_key.clone(),
            parent: None,
            depth: 0,
        });
        let mut visited = BTreeSet::new();
        visited.insert(from_key);
        Ok(Self {
            steps,
            edges: Vec::new(),
            visited,
            frontier: vec![0_usize],
            target,
            max_rows,
            incomplete: false,
        })
    }

    pub(super) fn is_incomplete(&self) -> bool {
        self.incomplete
    }

    pub(super) fn take_frontier(&mut self) -> Option<Vec<usize>> {
        if self.frontier.is_empty() {
            return None;
        }
        let depth = self
            .frontier
            .first()
            .and_then(|index| self.steps.get(*index))
            .map_or(0, |step| step.depth);
        if depth >= MAX_PATH_DEPTH {
            self.incomplete = true;
            self.frontier.clear();
            return None;
        }
        Some(std::mem::take(&mut self.frontier))
    }

    pub(super) fn batch_nodes(&self, batch: &[usize]) -> Result<Vec<GraphNode>, String> {
        batch
            .iter()
            .map(|index| {
                self.steps
                    .get(*index)
                    .map(|step| GraphNode::from(&step.key))
                    .ok_or_else(|| "path frontier step is missing".to_owned())
            })
            .collect()
    }

    pub(super) fn expand_slot(
        &mut self,
        step_index: usize,
        slot: usize,
        pages: &BatchPages<'_>,
        expansion: &mut FrontierExpansion,
    ) -> Result<Option<usize>, String> {
        self.steps
            .get(step_index)
            .ok_or_else(|| "path step is missing".to_owned())?;
        let outgoing_rows = pages
            .outgoing
            .get(slot)
            .ok_or_else(|| "outgoing path page is missing".to_owned())?;
        let incoming_rows = pages
            .incoming
            .get(slot)
            .ok_or_else(|| "incoming path page is missing".to_owned())?;
        expansion.incomplete |= outgoing_rows.1 || incoming_rows.1;
        let Some(current_node) = pages.nodes.get(slot) else {
            return Err("path batch node is missing".to_owned());
        };
        for edge in outgoing_rows.0.iter().chain(&incoming_rows.0) {
            let Some(next_node) = neighbor(edge, current_node) else {
                continue;
            };
            let neighbor_key = next_node
                .resource_key()
                .map_err(|error| error.to_string())?;
            if self.visited.contains(&neighbor_key) {
                continue;
            }
            if self.steps.len() >= self.max_rows.saturating_add(1)
                || self.edges.len() >= self.max_rows
            {
                expansion.incomplete = true;
                break;
            }
            let edge_index = match self.edges.iter().position(|present| present == edge) {
                Some(existing) => existing,
                None => {
                    self.edges.push(edge.clone());
                    self.edges.len().saturating_sub(1)
                }
            };
            self.visited.insert(neighbor_key.clone());
            let parent = self
                .steps
                .get(step_index)
                .ok_or_else(|| "path parent step is missing".to_owned())?;
            let child_depth = parent.depth.saturating_add(1);
            let next_index = self.steps.len();
            self.steps.push(PathStep {
                key: neighbor_key.clone(),
                parent: Some((step_index, edge_index)),
                depth: child_depth,
            });
            if neighbor_key == self.target {
                return Ok(Some(next_index));
            }
            if child_depth < MAX_PATH_DEPTH {
                expansion.following.push(next_index);
            } else {
                expansion.incomplete = true;
            }
        }
        Ok(None)
    }

    pub(super) fn advance_frontier(&mut self, expansion: FrontierExpansion) {
        self.incomplete |= expansion.incomplete;
        self.frontier = expansion.following;
    }

    pub(super) fn step_key(&self, index: usize) -> Result<ResourceKey, String> {
        self.steps
            .get(index)
            .map(|step| step.key.clone())
            .ok_or_else(|| "path result node is missing".to_owned())
    }

    pub(super) fn steps(&self) -> &[PathStep] {
        &self.steps
    }

    pub(super) fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }

    pub(super) fn exhausted_status(&self) -> &'static str {
        if self.incomplete {
            "incomplete"
        } else {
            "not_found"
        }
    }
}

pub(super) fn neighbor<'a>(edge: &'a GraphEdge, current: &GraphNode) -> Option<&'a GraphNode> {
    if &edge.from == current {
        Some(&edge.to)
    } else if &edge.to == current {
        Some(&edge.from)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;

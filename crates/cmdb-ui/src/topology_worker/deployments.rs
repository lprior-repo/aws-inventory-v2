use crate::dag::estate::layout::MAX_ESTATE_NODES;
use crate::data::{Edge, Estate, Graph, Row};
use inventory_read::model::{GraphEdge, GraphNode};
use inventory_relationships::traversal::{Goal, Limits, Search, Trace};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const INVALID: &str = "Trace unavailable · refresh the deployment snapshot and relationships";
const MAX_EDGES: usize = 20_000;

pub(crate) struct Deployments {
    pub(super) rows: Arc<Vec<Row>>,
    edges: Vec<Edge>,
}

pub(crate) struct DeploymentTrace<'a> {
    snapshot: &'a Deployments,
    root: usize,
    trace: Trace,
}

impl Deployments {
    pub(super) fn capture(estate: &Estate) -> Option<Arc<Self>> {
        if estate.nodes.is_empty()
            || estate.nodes.len() > MAX_ESTATE_NODES
            || estate.edges.len() > MAX_EDGES
            || estate.edges_truncated
        {
            return None;
        }
        Some(Arc::new(Self {
            rows: Arc::clone(&estate.nodes),
            edges: estate.edges.clone(),
        }))
    }

    pub(crate) async fn trace(
        &self,
        from: &GraphNode,
        to: Option<&GraphNode>,
        limits: Limits,
    ) -> Result<DeploymentTrace<'_>, String> {
        self.trace_with_goal(from, to, limits, Goal::Incoming).await
    }

    pub(crate) async fn trace_bidirectional(
        &self,
        from: &GraphNode,
        to: Option<&GraphNode>,
        limits: Limits,
    ) -> Result<DeploymentTrace<'_>, String> {
        self.trace_with_goal(from, to, limits, Goal::Both).await
    }

    async fn trace_with_goal(
        &self,
        from: &GraphNode,
        to: Option<&GraphNode>,
        limits: Limits,
        impact_goal: Goal,
    ) -> Result<DeploymentTrace<'_>, String> {
        let mut keys = HashMap::with_capacity(self.rows.len());
        let mut root = None;
        let mut target = None;
        for (index, row) in self.rows.iter().enumerate() {
            if index.is_multiple_of(512) {
                tokio::task::yield_now().await;
            }
            if row.key.is_empty() || keys.insert(row.key.as_str(), index).is_some() {
                return Err(INVALID.into());
            }
            if row.matches_node(from) && root.replace(index).is_some() {
                return Err(INVALID.into());
            }
            if to.is_some_and(|node| row.matches_node(node)) && target.replace(index).is_some() {
                return Err(INVALID.into());
            }
        }
        let missing = if to.is_some() {
            "Path unavailable · select both endpoints in the current deployed estate"
        } else {
            "Trace unavailable · select a resource in the current deployed estate"
        };
        let resolved_root = root.ok_or(missing)?;
        let goal = if to.is_some() {
            Goal::Directed(target.ok_or(missing)?)
        } else {
            impact_goal
        };
        let mut search = Search::new(goal);
        for (index, edge) in self.edges.iter().enumerate() {
            if index.is_multiple_of(512) {
                tokio::task::yield_now().await;
            }
            let (Some(&source), Some(&destination)) =
                (keys.get(edge.from.as_str()), keys.get(edge.to.as_str()))
            else {
                continue;
            };
            search.insert(source, destination, index, &edge.label);
        }
        tokio::task::yield_now().await;
        let trace = search.trace(resolved_root, limits);
        tokio::task::yield_now().await;
        Ok(DeploymentTrace {
            snapshot: self,
            root: resolved_root,
            trace,
        })
    }
}

impl DeploymentTrace<'_> {
    pub(crate) fn limited(&self) -> bool {
        self.trace.limited
    }

    pub(crate) fn graph(&self) -> Result<Graph, String> {
        let mut graph = Graph {
            nodes: vec![self.snapshot.rows.get(self.root).ok_or(INVALID)?.clone()],
            truncated: self.limited(),
            ..Graph::default()
        };
        graph.tag_root = graph.nodes.first().map(|row| row.key.as_str().into());
        let mut visited = HashSet::from([self.root]);
        for step in &self.trace.steps {
            let next = if visited.contains(&step.from) {
                step.to
            } else {
                step.from
            };
            visited.insert(next);
            graph
                .nodes
                .push(self.snapshot.rows.get(next).ok_or(INVALID)?.clone());
            graph
                .edges
                .push(self.snapshot.edges.get(step.edge).ok_or(INVALID)?.clone());
        }
        Ok(graph)
    }

    pub(crate) fn witnesses(&self) -> Result<Vec<(usize, GraphEdge)>, String> {
        let node = |index: usize| -> Result<GraphNode, String> {
            let row = self.snapshot.rows.get(index).ok_or(INVALID)?;
            Ok(GraphNode {
                account: row.account.clone(),
                region: row.region.clone(),
                kind: row.kind.clone(),
                id: row.id.clone(),
            })
        };
        self.trace
            .steps
            .iter()
            .map(|step| {
                let edge = self.snapshot.edges.get(step.edge).ok_or(INVALID)?;
                Ok((
                    step.depth,
                    GraphEdge {
                        from: node(step.from)?,
                        to: node(step.to)?,
                        relation: edge.label.clone(),
                        provenance: edge.provenance.clone(),
                    },
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;

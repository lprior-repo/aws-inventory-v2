mod path;

use std::collections::HashSet;
use std::hash::Hash;

use crate::cypher::Direction;
use crate::falkor::{FalkorDb, ReadSession};
use crate::{
    EdgeRow, GraphError, GraphLimits, GraphNeighborhood, MAX_DEPTH, NodeKey, PathResult,
    Truncation, cypher, response,
};

pub(crate) async fn read<const COMPLETE: bool>(
    graph: &FalkorDb,
    root: &NodeKey,
    limits: &GraphLimits,
    direction: Direction,
) -> Result<GraphNeighborhood, GraphError> {
    let mut session = graph.read_session().await?;
    read_in_session::<COMPLETE>(&mut session, root, limits, direction).await
}

pub(crate) async fn read_in_session<const COMPLETE: bool>(
    session: &mut ReadSession<'_>,
    root: &NodeKey,
    limits: &GraphLimits,
    direction: Direction,
) -> Result<GraphNeighborhood, GraphError> {
    let mut state = Traversal::new(root, limits)?;
    for depth in 0..=MAX_DEPTH {
        expand(session, &mut state, direction, depth).await?;
    }
    if COMPLETE && state.truncation != Truncation::Budget {
        complete(session, &mut state).await?;
    }
    Ok(GraphNeighborhood {
        edges: state.edges,
        truncation: state.truncation,
    })
}

async fn expand(
    graph: &mut ReadSession<'_>,
    state: &mut Traversal,
    direction: Direction,
    depth: u8,
) -> Result<(), GraphError> {
    if state.frontier.is_empty()
        || state.truncation != Truncation::Complete
        || depth > state.limits.depth()
    {
        return Ok(());
    }
    let rows = load_layer(graph, state, direction, depth).await?;
    if depth == state.limits.depth() {
        if rows.iter().any(|edge| {
            !state.visited_members.contains(&edge.from) || !state.visited_members.contains(&edge.to)
        }) {
            state.truncation = Truncation::Depth;
        }
        return Ok(());
    }
    state.add_layer(rows)
}

async fn load_layer(
    graph: &mut ReadSession<'_>,
    state: &Traversal,
    direction: Direction,
    depth: u8,
) -> Result<Vec<EdgeRow>, GraphError> {
    let remaining = state
        .limits
        .edges()
        .checked_sub(state.edges.len())
        .ok_or(GraphError::Limits)?;
    let fetch = if depth == state.limits.depth() {
        1
    } else {
        remaining.saturating_add(1)
    };
    let excluded = if depth == state.limits.depth() {
        &state.visited
    } else {
        &state.expanded
    };
    let query = cypher::layer(&state.frontier, excluded, fetch, direction)?;
    let value = graph.request(&query).await?;
    response::edges(&value, fetch)
}

async fn complete(graph: &mut ReadSession<'_>, state: &mut Traversal) -> Result<(), GraphError> {
    let fetch = state.limits.edges().saturating_add(1);
    let query = cypher::induced(&state.visited, fetch)?;
    let value = graph.request(&query).await?;
    let edges = response::edges(&value, fetch)?;
    if edges.iter().any(|edge| {
        !state.visited_members.contains(&edge.from) || !state.visited_members.contains(&edge.to)
    }) {
        return Err(GraphError::Response);
    }
    for edge in edges {
        if state.edge_members.contains(&edge) {
            continue;
        }
        if state.edges.len() == state.limits.edges() {
            state.truncation = Truncation::Budget;
            break;
        }
        state.edge_members.insert(edge.clone());
        state.edges.push(edge);
    }
    Ok(())
}

pub(crate) fn shortest(
    neighborhood: &GraphNeighborhood,
    from: &NodeKey,
    to: &NodeKey,
    limits: impl std::borrow::Borrow<GraphLimits>,
) -> Result<PathResult, GraphError> {
    match path::shortest(&neighborhood.edges, from, to, limits)? {
        Some(edges) => Ok(PathResult::Path(edges)),
        None if neighborhood.truncation == Truncation::Budget => Err(GraphError::Truncated),
        None => Ok(PathResult::NotFound),
    }
}

struct Traversal {
    frontier: Vec<NodeKey>,
    expanded: Vec<NodeKey>,
    visited: Vec<NodeKey>,
    edges: Vec<EdgeRow>,
    frontier_members: HashSet<NodeKey>,
    next_frontier_members: HashSet<NodeKey>,
    visited_members: HashSet<NodeKey>,
    edge_members: HashSet<EdgeRow>,
    limits: GraphLimits,
    truncation: Truncation,
}

impl Traversal {
    fn new(
        root: &NodeKey,
        bounds: impl std::borrow::Borrow<GraphLimits>,
    ) -> Result<Self, GraphError> {
        let limits = bounds.borrow();
        let mut frontier = buffer(limits.nodes())?;
        let mut visited = buffer(limits.nodes())?;
        let mut frontier_members = membership(limits.nodes())?;
        let mut visited_members = membership(limits.nodes())?;
        frontier.push(root.clone());
        visited.push(root.clone());
        frontier_members.insert(root.clone());
        visited_members.insert(root.clone());
        Ok(Self {
            frontier,
            visited,
            expanded: buffer(limits.nodes())?,
            edges: buffer(limits.edges())?,
            frontier_members,
            next_frontier_members: membership(limits.nodes())?,
            visited_members,
            edge_members: membership(limits.edges())?,
            limits: *limits,
            truncation: Truncation::Complete,
        })
    }

    fn add_layer(&mut self, rows: Vec<EdgeRow>) -> Result<(), GraphError> {
        let next_frontier = buffer(self.limits.nodes())?;
        let current = std::mem::replace(&mut self.frontier, next_frontier);
        let next_members = std::mem::take(&mut self.next_frontier_members);
        let current_members = std::mem::replace(&mut self.frontier_members, next_members);
        self.expanded.extend(current.iter().cloned());
        let result = rows.into_iter().try_for_each(|edge| {
            if self.truncation == Truncation::Complete {
                self.add_edge(edge, &current_members)?;
            }
            Ok(())
        });
        self.next_frontier_members = current_members;
        self.next_frontier_members.clear();
        result
    }

    fn add_edge(&mut self, edge: EdgeRow, current: &HashSet<NodeKey>) -> Result<(), GraphError> {
        if !current.contains(&edge.from) && !current.contains(&edge.to) {
            return Err(GraphError::Response);
        }
        if self.edge_members.contains(&edge) {
            return Ok(());
        }
        let unseen = usize::from(!self.visited_members.contains(&edge.from)).saturating_add(
            usize::from(edge.from != edge.to && !self.visited_members.contains(&edge.to)),
        );
        if self.edges.len() == self.limits.edges()
            || self.visited.len().saturating_add(unseen) > self.limits.nodes()
        {
            self.truncation = Truncation::Budget;
            return Ok(());
        }
        self.admit(&edge.from);
        self.admit(&edge.to);
        self.edge_members.insert(edge.clone());
        self.edges.push(edge);
        Ok(())
    }

    fn admit(&mut self, key: &NodeKey) {
        if self.visited_members.insert(key.clone()) {
            self.visited.push(key.clone());
            self.frontier.push(key.clone());
            self.frontier_members.insert(key.clone());
        }
    }
}

fn membership<T: Eq + Hash>(capacity: usize) -> Result<HashSet<T>, GraphError> {
    let mut members = HashSet::new();
    members
        .try_reserve(capacity)
        .map_err(|_| GraphError::Allocation)?;
    Ok(members)
}

pub(crate) fn buffer<T>(capacity: usize) -> Result<Vec<T>, GraphError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(capacity)
        .map_err(|_| GraphError::Allocation)?;
    Ok(values)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod view_tests;
